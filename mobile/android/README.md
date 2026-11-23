# Android 原生宿主与 VPN 模块

独立 Gradle 多模块工程（`:vpn` + `:app`），使用项目 wrapper；SDK 36、最低 Android 13（API 33）、`arm64-v8a`。

- **`:vpn`**（Android Library）：提供 `com.ybakiame.lanpath.VpnController`、`ProxyVpnService`、`LibboxPlatform`、`LibboxLogs`、`VpnNotification` 和 `MobileFiles`。
- **`:app`**（Android Application，`com.ybakiame.lanpath`）：极薄 Kotlin 宿主（`MainActivity` + `LanpathBridge`），托管 `NshView`，负责系统 VPN 授权、Android 13+ 通知权限、SAF 备份文件选取，并打包 `:vpn`、`lanpathcore.aar` 与 Rust `libnsh.so`。

构建完整可安装 APK：

```bash
devenv shell -- lanpath-build-android-apk
```

输出路径：`mobile/android/app/build/outputs/apk/debug/app-debug.apk`。

> 注：构建通过仅代表编译与打包及 Linux headless UI 测试通过；真机 VPN 授权、通知、后台保活与网络连通仍需在 Android 13+ 实体设备验证。
