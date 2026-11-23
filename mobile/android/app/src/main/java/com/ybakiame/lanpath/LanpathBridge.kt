package com.ybakiame.lanpath

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.OpenableColumns
import androidx.core.content.ContextCompat
import java.lang.ref.WeakReference

/**
 * Rust `libnsh.so` 与 Android 原生能力（`VpnController` / `MobileFiles` / 系统授权）
 * 之间的薄桥接层。所有 Activity 弹窗均切回主线程触发，不在拒绝后循环重试。
 */
class LanpathBridge(activity: MainActivity) {
  companion object {
    const val REQ_VPN_PREPARE = 1001
    const val REQ_NOTIFICATIONS = 1002
    const val REQ_PICK_BACKUP = 1003
    private const val MAX_BACKUP_BYTES = 16 * 1024 * 1024

    init {
      System.loadLibrary("nsh")
    }

    @JvmStatic external fun nativeAttach(bridge: LanpathBridge, dataDir: String)
    @JvmStatic external fun nativeOnVpnPermissionResult(granted: Boolean)
    @JvmStatic external fun nativeOnBackupPicked(name: String?, bytes: ByteArray?, error: String?)
  }

  private data class PendingVpnStart(
    val config: String,
    val showSelection: Boolean,
    val subscriptionName: String?,
  )

  private val appContext = activity.applicationContext
  private val files = MobileFiles(appContext)
  private val mainHandler = Handler(Looper.getMainLooper())
  @Volatile private var activityRef = WeakReference(activity)
  @Volatile private var pendingStart: PendingVpnStart? = null

  fun attach(activity: MainActivity) {
    activityRef = WeakReference(activity)
    nativeAttach(this, appContext.filesDir.absolutePath)
  }

  fun isVpnRunning(): Boolean = VpnController.status().running

  fun lastVpnError(): String? = VpnController.status().lastError

  fun coreVersion(): String = runCatching { VpnController.coreVersion() }.getOrDefault("unknown")

  fun isNotificationGranted(): Boolean {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return true
    return ContextCompat.checkSelfPermission(
      appContext,
      Manifest.permission.POST_NOTIFICATIONS,
    ) == PackageManager.PERMISSION_GRANTED
  }

  /** 返回值：0 = 已直接启动，1 = 已拉起系统 VPN 授权弹窗。 */
  fun requestVpnStart(config: String, showSelection: Boolean, subscriptionName: String): Int {
    val sub = subscriptionName.ifBlank { null }
    val prepareIntent = VpnController.prepare(appContext)
    if (prepareIntent == null) {
      VpnController.start(appContext, config, showSelection, sub)
      return 0
    }
    val activity = activityRef.get() ?: error("应用窗口未就绪，无法请求 VPN 权限")
    pendingStart = PendingVpnStart(config, showSelection, sub)
    mainHandler.post {
      @Suppress("DEPRECATION")
      activity.startActivityForResult(prepareIntent, REQ_VPN_PREPARE)
    }
    return 1
  }

  fun stopVpn() {
    pendingStart = null
    VpnController.stop(appContext)
  }

  fun updateNotification(showSelection: Boolean, subscriptionName: String) {
    VpnController.updateNotification(appContext, showSelection, subscriptionName.ifBlank { null })
  }

  fun requestNotificationPermission() {
    if (isNotificationGranted()) return
    val activity = activityRef.get() ?: return
    mainHandler.post {
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        activity.requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), REQ_NOTIFICATIONS)
      }
    }
  }

  fun exportLogs(): String = files.exportLogs()

  fun exportBackup(filename: String, bytes: ByteArray): String = files.exportBackup(filename, bytes)

  fun requestPickBackup() {
    val activity = activityRef.get() ?: error("应用窗口未就绪，无法打开文件选择器")
    mainHandler.post {
      val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
        addCategory(Intent.CATEGORY_OPENABLE)
        type = "*/*"
      }
      @Suppress("DEPRECATION")
      activity.startActivityForResult(intent, REQ_PICK_BACKUP)
    }
  }

  fun handleActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
    when (requestCode) {
      REQ_VPN_PREPARE -> {
        val pending = pendingStart
        pendingStart = null
        val granted = resultCode == Activity.RESULT_OK && VpnController.prepare(appContext) == null
        if (granted && pending != null) {
          runCatching {
            VpnController.start(
              appContext,
              pending.config,
              pending.showSelection,
              pending.subscriptionName,
            )
          }
        }
        nativeOnVpnPermissionResult(granted)
      }
      REQ_PICK_BACKUP -> {
        val uri = if (resultCode == Activity.RESULT_OK) data?.data else null
        if (uri == null) {
          nativeOnBackupPicked(null, null, null)
          return
        }
        Thread { readPickedBackup(uri) }.start()
      }
    }
  }

  private fun readPickedBackup(uri: Uri) {
    try {
      val name = resolveDisplayName(uri) ?: "backup.zip.age"
      val bytes = appContext.contentResolver.openInputStream(uri)?.use { stream ->
        val buffer = java.io.ByteArrayOutputStream()
        val chunk = ByteArray(16 * 1024)
        var total = 0
        while (true) {
          val read = stream.read(chunk)
          if (read <= 0) break
          total += read
          if (total > MAX_BACKUP_BYTES) {
            error("备份文件超过 16 MiB 上限")
          }
          buffer.write(chunk, 0, read)
        }
        buffer.toByteArray()
      } ?: error("无法读取所选备份文件")
      nativeOnBackupPicked(name, bytes, null)
    } catch (e: Exception) {
      nativeOnBackupPicked(null, null, e.message ?: e.javaClass.simpleName)
    }
  }

  private fun resolveDisplayName(uri: Uri): String? {
    return runCatching {
      appContext.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
        if (cursor.moveToFirst()) cursor.getString(0) else null
      }
    }.getOrNull()
  }
}
