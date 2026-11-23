package com.ybakiame.lanpath

import android.app.Activity
import android.content.Intent
import android.content.res.Configuration
import android.os.Bundle
import android.view.WindowInsetsController
import com.longbridge.nsh.NshView

/**
 * Lanpath Android 主宿主 Activity：托管 NSH 原生视图并桥接 VPN 与文件授权。
 */
class MainActivity : Activity() {
  private lateinit var nshView: NshView
  private lateinit var bridge: LanpathBridge

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    applyEdgeToEdge()

    bridge = LanpathBridge(this)
    bridge.attach(this)

    nshView = NshView(this)
    setContentView(nshView)
    nshView.handleNotificationIntent(intent)
    if (savedInstanceState == null) {
      nshView.handleUrlSchemeIntent(intent)
    }
    nshView.runRustApp("nsh")
  }

  override fun onConfigurationChanged(newConfig: Configuration) {
    super.onConfigurationChanged(newConfig)
    updateSystemBars()
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    if (::nshView.isInitialized) {
      nshView.handleNotificationIntent(intent)
      nshView.handleUrlSchemeIntent(intent)
    }
  }

  @Suppress("DEPRECATION")
  override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
    super.onActivityResult(requestCode, resultCode, data)
    if (::bridge.isInitialized) {
      bridge.handleActivityResult(requestCode, resultCode, data)
    }
  }

  @Suppress("DEPRECATION")
  override fun onBackPressed() {
    if (!::nshView.isInitialized || !nshView.handleBack()) {
      super.onBackPressed()
    }
  }

  override fun onDestroy() {
    if (::nshView.isInitialized) {
      nshView.destroy()
    }
    super.onDestroy()
  }

  @Suppress("DEPRECATION")
  private fun applyEdgeToEdge() {
    window.setDecorFitsSystemWindows(false)
    window.statusBarColor = 0
    window.navigationBarColor = 0
    updateSystemBars()
  }

  private fun updateSystemBars() {
    val night = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
    val dark = night == Configuration.UI_MODE_NIGHT_YES
    window.decorView
    val controller = window.insetsController ?: return
    val light = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or
      WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
    controller.setSystemBarsAppearance(if (dark) 0 else light, light)
  }
}
