# mobile/core

固定 sing-box `v1.15.0-alpha.16` 与 SagerNet gomobile `v0.1.12`，导出 libbox 和离线规则集匹配器的 Android arm64 绑定。匹配器接受本地 JSON 或 SRS 数据与目标域名，不启动 VPN，也不下载规则集。使用固定的 Go 1.26.11 构建，模块版本与校验和由 go.mod 和 go.sum 记录。

从仓库根运行 `devenv shell -- lanpath-build-aar`，或在 devenv shell 内执行 `bash mobile/core/build-android.sh [OUTPUT_AAR]`。

默认输出 `mobile/android/vpn/libs/lanpathcore.aar`，Java 包前缀为 `com.ybakiame.lanpath.core`，最低 Android API 33。构建标签保留 `with_gvisor`，支持已有 mixed/gvisor 栈配置。

绑定包含 GPL-3.0 组件；分发时保留相应许可和源码可得性要求。AAR 不提交到仓库。
