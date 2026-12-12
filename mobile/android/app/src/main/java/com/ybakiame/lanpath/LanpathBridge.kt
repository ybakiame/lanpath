package com.ybakiame.lanpath

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.OpenableColumns
import android.provider.Settings
import androidx.core.content.ContextCompat
import org.json.JSONArray
import org.json.JSONObject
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
    const val REQ_INSTALLED_APPS = 1004
    private const val PERM_GET_INSTALLED_APPS = "com.android.permission.GET_INSTALLED_APPS"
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

  fun matchRuleSet(data: ByteArray, binary: Boolean, target: String): Int =
    try {
      if (com.ybakiame.lanpath.core.matcher.Matcher.matchRuleSet(data, binary, target)) 1 else 0
    } catch (_: Exception) {
      -1
    }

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

  /** 枚举本机已安装应用（合并 `getInstalledApplications` 与桌面 Launcher Intent，兼容各厂商 ROM）。 */
  fun listInstalledApps(): String {
    val pm = appContext.packageManager
    val selfPkg = appContext.packageName
    val byPkg = LinkedHashMap<String, ApplicationInfo>()
    val installed = runCatching {
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        pm.getInstalledApplications(PackageManager.ApplicationInfoFlags.of(0L))
      } else {
        @Suppress("DEPRECATION")
        pm.getInstalledApplications(0)
      }
    }.getOrDefault(emptyList())
    for (info in installed) {
      val pkg = info.packageName ?: continue
      if (pkg != selfPkg) byPkg[pkg] = info
    }
    val launcherIntent = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
    val activities = runCatching {
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        pm.queryIntentActivities(launcherIntent, PackageManager.ResolveInfoFlags.of(0L))
      } else {
        @Suppress("DEPRECATION")
        pm.queryIntentActivities(launcherIntent, 0)
      }
    }.getOrDefault(emptyList())
    for (ri in activities) {
      val info = ri.activityInfo?.applicationInfo ?: continue
      val pkg = info.packageName ?: continue
      if (pkg != selfPkg) byPkg.putIfAbsent(pkg, info)
    }

    data class Row(val pkg: String, val label: String, val isSystem: Boolean)
    val rows = ArrayList<Row>(byPkg.size)
    for ((pkg, info) in byPkg) {
      val isSystem = (info.flags and ApplicationInfo.FLAG_SYSTEM) != 0 &&
        (info.flags and ApplicationInfo.FLAG_UPDATED_SYSTEM_APP) == 0
      val label = runCatching { pm.getApplicationLabel(info)?.toString()?.trim() }.getOrNull()
        .orEmpty()
        .ifEmpty { pkg }
      rows.add(Row(pkg, label, isSystem))
    }
    rows.sortWith(compareBy<Row>({ it.isSystem }, { it.label.lowercase() }, { it.pkg }))
    val array = JSONArray()
    for (row in rows) {
      val item = JSONObject()
      item.put("package_name", row.pkg)
      item.put("label", row.label)
      item.put("is_system", row.isSystem)
      array.put(item)
    }
    return array.toString()
  }

  /** 请求读取应用列表权限（MIUI / HyperOS / ColorOS 等 ROM 支持动态弹窗，否则跳转系统应用权限页）。 */
  fun requestInstalledAppsPermission() {
    val activity = activityRef.get() ?: return
    val hasOemPerm = runCatching {
      appContext.packageManager.getPermissionInfo(PERM_GET_INSTALLED_APPS, 0)
      true
    }.getOrDefault(false)
    mainHandler.post {
      if (hasOemPerm &&
        ContextCompat.checkSelfPermission(appContext, PERM_GET_INSTALLED_APPS) !=
          PackageManager.PERMISSION_GRANTED
      ) {
        activity.requestPermissions(arrayOf(PERM_GET_INSTALLED_APPS), REQ_INSTALLED_APPS)
      } else {
        val intent = Intent(
          Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
          Uri.fromParts("package", appContext.packageName, null),
        )
        activity.startActivity(intent)
      }
    }
  }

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
