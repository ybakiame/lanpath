# Lanpath 移动端

- `apps/mobile/`：纯 Rust NSH Android 应用核心库（产出 `libnsh.so`），复用 `crates/lanpath-*` 共享业务与 OKLCH 主题，通过 JNI 与 Kotlin 宿主桥接。
- `mobile/lanpath-core/`：固定版本的 sing-box/libbox Go 绑定与 Android arm64 构建入口。
- `mobile/android/`：Gradle 工程，包含 `:vpn` 原生 VPN 库模块与 `:app` Android 宿主应用模块（`com.ybakiame.lanpath`），打包生成可安装 APK。

Android 界面规范与触控设计见 [循径设计系统](../apps/DESIGN.md)。

从仓库根目录执行：

```bash
# 仅构建 Go/libbox 绑定（输出 mobile/android/vpn/libs/lanpathcore.aar）
devenv shell -- lanpath-build-aar

# 构建完整 Android Debug APK（自动编译 libnsh.so 并打包 :app）
devenv shell -- lanpath-build-android-apk

# 构建 Android Release APK
devenv shell -- lanpath-build-android-apk-release
```

Go 绑定 AAR、`libnsh.so` 与 APK 产物均不提交到仓库。
