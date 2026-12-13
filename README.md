# 岚径 · Lanpath

跨平台代理客户端，提供订阅管理、核心启停、配置切片、DNS 测速、规则集与分流规则、网络诊断、日志排查与加密备份。

当前桌面版采用纯 Rust 原生框架 **NSH 0.9.0**（位于 `apps/desktop`），不依赖 WebView；共享 Rust 核心业务位于 `crates/lanpath-*`，公共图标与资源位于 `assets/`。

## 桌面端主要能力

- **概览、策略与连接**：首次准备引导、WGSL Shader 氛围主卡与原生 Plot/Canvas 流量与 7 日统计图表、订阅管理抽屉、配置预览、核心（sing-box）下载校验与启停、运行态策略组/节点测速切换、实时连接追踪与一键写入规则，以及 Windows 普通权限系统代理接管/恢复。
- **sing-box 配置切片**：按 `log` / `dns` / `route` / `outbounds` / `experimental` 分段管理，支持可视化表单与 JSON 源码双模式编辑、国内外推荐 DNS 一键添加/替换与延迟探测、地区出站分组预设与 `$nodes` 正则筛选展开。
- **规则集与分组**：受管规则集清单与社区市场、条件 HTTP 更新、按引用本地注入；支持在「规则集」与「规则」页共用抽屉管理 `@分组`，并通过 Popover 弹窗按 Tab 检索与去重选择规则集或分组。
- **规则、脚本与诊断**：支持域名/后缀/关键词/CIDR/进程/端口/`ruleset` 规则编辑与排序、本地 TypeScript 覆写编辑器、系统与上游 DNS/端口诊断及本地规则预估。
- **外观、日志与备份**：桌面与移动端可选择 Lanpath、Midnight 或 Minimal 风格，配色可随风格变化或固定为 Lanpath、Ocean、Teal，也可以自定义主色、强调色、背景色和文字色。移动端在「更多 → 外观与语言 → 自定义」中输入十六进制色值，预览后点「应用」保存。两端均支持深色、浅色和跟随系统。桌面端另支持 Windows 11 Acrylic / Mica 窗口材质与透明度调节、内存与磁盘只读日志查看，以及 age 加密备份导出与事务恢复。

桌面版使用与便携模式说明见 [桌面说明](apps/desktop/README.md)。

## Lanpath Panel 服务端

[Lanpath Panel](services/panel/README.md) 提供节点管理、订阅及流量统计，由 Hub、Agent 和 Web 管理面板组成。它在独立 Cargo workspace 中构建和版本化，使用 Linux 二进制与 systemd 部署。面板制品由独立的 `panel/v*` 标签触发，并发布到Lanpath 仓库。

## 便携模式

在程序同级存在且可写入的 `data/` 文件夹时自动启用便携模式：所有配置、订阅、规则、规则集、核心运行文件、日志与界面偏好均保存在同级 `data/` 目录中，退出后可整体移动目录，不依赖终端或快捷方式工作目录。

## 本地构建

Linux 统一通过仓库固定版本 standalone devenv（Nix）构建，环境配置见 [环境指南](devenv.md)；Windows 桌面版使用原生 Rust / MSVC / CMake 工具链。

```bash
# Linux
devenv shell -- cargo run --locked --manifest-path apps/desktop/Cargo.toml

# Windows (PowerShell)
cargo build --locked --manifest-path apps/desktop/Cargo.toml
.\apps\desktop\target\debug\lanpath.exe
```

提交检查脚本工具依赖位于仓库根目录，使用 `devenv shell -- bun install --frozen-lockfile` 安装。

## 移动端基础库

使用默认 DNS 时，移动端的域名规则按路由顺序选择本地解析、代理解析或拦截。自定义 DNS 切片按原设置生效。开启 FakeIP 时，非中国大陆域名的 A 查询可走 FakeIP，直连例外仍使用本地解析。

在「更多 → 诊断」输入域名，点击「检查本地规则」即可查看预计出口、DNS、规则冲突和重复引用。检查使用已保存的规则及本地 JSON、SRS 文件，无需启动 VPN。无法确认的匹配会单独标出。VPN 运行时还会显示同域名的活动连接。

移动端和桌面端共用 Direct、Proxy、Block 三份本地规则集。新增条件归入对应文件，原有独立规则保持原位。规则集引用及自定义出口仍单独保存。移动端点组名展开条件，点条件整行即可编辑、切换分组或删除。搜索会展开匹配项。点「排序」调整优先级，排序和开关作用于整组。首次启动或恢复备份后会补齐缺失的内置规则集和空白 Clash API 密钥，保留已设置的密钥。

从首页的订阅卡或「更多」进入订阅管理，返回时会回到原页面。点订阅卡片右上角的「…」可编辑或删除订阅。规则集支持按名称或标识搜索，远程规则集的刷新、编辑和删除也在「…」中。配置切片默认打开可视化表单，可通过右上角「…」切换到 JSON 源码。两种视图共用草稿，点底部的「保存切片」写入修改。

在「策略」页点节点名称切换节点，点延迟区域单独测速。「…」中可选择最快节点或刷新列表。点连接卡片可查看详情、添加分流规则或断开当前连接。应用分流支持按名称和包名搜索，点应用选择分流方式，选择「默认」可清除单独设置。

在「更多 → 设置」的外观卡片下方打开「网络与请求设置」，可调整 IPv6、FakeIP 和订阅请求代理。诊断页优先显示异常与未连接项，点「查看正常项」可展开其余结果。日志页支持在核心日志、应用日志和配置预览之间切换。

在「更多 → 备份」选择恢复或导出。生成密码后，点「复制密码」并妥善保存。恢复前可先解密预览，修改密码后需重新解密。

Android 应用位于 `apps/mobile`，可复用的原生库与 Go/libbox 绑定位于 [mobile/](mobile/README.md)。GitHub Actions 的 Mobile Build 提供调试 APK 和库制品，Desktop Build 单独提供 Windows 可执行文件。

```bash
devenv shell -- lanpath-build-aar
devenv shell -- lanpath-build-android-debug
```

## 文档与版本

- [桌面说明](apps/desktop/README.md) · [文档索引](docs/README.md)
- 版本规范见 [版本约定](VERSIONING.md)，使用根 `VERSION` 与 `scripts/version.py` 同步桌面应用版本，移动端使用独立的 `mobile/VERSION`。

## 许可与来源

AGPL-3.0-or-later，保留 Lanpath Panel 与 Lanpath 贡献者归属。sing-box、wintun 等第三方组件许可随分发保留。
