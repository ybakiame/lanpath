# Lanpath Desktop

`apps/desktop` 是 Lanpath 的纯 Rust 原生桌面应用（NSH 0.9.0），程序名为 `lanpath.exe`（Linux/macOS 为 `lanpath`），应用标识为 `com.ybakiame.lanpath`。

Lanpath 帮助你将可信订阅转化为可用的本地代理：准备订阅与核心，经校验后启动，并独立查看核心运行状态与系统代理接管状态；排查问题时可结合策略、连接监控、规则、配置切片、诊断与日志快速定位。

产品与界面规范见 [循径设计系统](../DESIGN.md)。新用户默认使用 Lanpath 风格。可在外观页切换 Midnight 或 Minimal，并选择随风格配色或固定配色。展开「自定义配色」可编辑四色并预览，点击「应用自定义配色」保存。「外观配置」集中设置明暗模式、动效、语言、窗口材质与背景不透明度。明暗模式与语言默认跟随系统。

## Windows 安装与更新

在 [Releases](https://github.com/ybakiame/lanpath/releases) 下载桌面版的 `windows_x64-setup.exe` 安装包。安装包默认写入当前用户的 `%LOCALAPPDATA%\Programs\Lanpath`，并添加开始菜单入口。更新前请在概览页停止核心并退出应用，然后运行新版安装包。可通过 Windows「已安装的应用」卸载，用户数据会保留。

需要便携模式时，下载 `windows_x64-portable.zip` 并完整解压。安装包不会创建便携模式的 `data/` 目录。如果安装位置已有可写的 `data/`，程序仍会使用它。

## 运行

Linux 从仓库根进入 `devenv shell` 后运行：

```sh
cargo run --locked --manifest-path apps/desktop/Cargo.toml
```

Windows 使用原生 Rust / MSVC / CMake：

```powershell
cargo build --locked --manifest-path apps/desktop/Cargo.toml
.\apps\desktop\target\debug\lanpath.exe
```

## 便携模式与数据目录

在程序同级存在且当前进程可写入的 `data/` 文件夹时，启动即自动进入便携模式（无需额外标记文件）：

```text
Lanpath/
├── lanpath.exe
└── data/
    ├── app.toml                  # 应用设置、本地入口/Clash API 与 [ui] 外观偏好
    ├── rules.toml                # 自定义分流规则
    ├── overwrite/sing-box/       # 分段配置切片 (log/dns/route/outbounds/experimental.json)
    ├── rulesets/                 # 受管规则集清单 manifest.json 与 files/ 缓存
    ├── runtime/
    │   ├── db/                   # 运行时 SQLite 数据库（stats.db / cache.db，不纳入备份）
    │   └── <core>/               # 运行时合成配置 config.{json,yaml} 与 <core>.pid
    └── .cache/                   # 可重建缓存（订阅缓存、NSH 界面缓存等）
```

路径解析始终以程序实际所在目录为准，不受终端或快捷方式工作目录影响；退出应用后可整体移动便携目录。若 `data/` 不存在、不是普通目录或当前进程无写入权限，则自动回退到平台标准数据目录。

如需指定独立目录，可通过 `LANPATH_DATA_DIR` 环境变量覆盖（优先级最高）：

```powershell
$env:LANPATH_DATA_DIR = 'D:\LanpathData'
.\lanpath.exe
```

未启用便携模式与环境变量覆盖时，基于 `etcetera` 使用平台原生标准数据目录：Windows 为 `%APPDATA%\Lanpath`，macOS 为 `~/Library/Application Support/Lanpath`，Linux 为 `$XDG_DATA_HOME/lanpath`（默认 `~/.local/share/lanpath`）。每个数据根持有独立进程锁，同一目录不支持多开；不同目录可并行隔离使用。

## 功能概览

- **窗口与外观**：Windows 自定义标题栏与内嵌图标，默认 `1180 × 800 pt`、最小 `960 × 640 pt`；侧栏可收起与展开并保留页面草稿；采用 OKLCH 配色体系（`lanpath` 品牌默认、`ocean`、`teal` 与 4 色板自定义 `ColorPicker`）、深浅色/跟随系统、减少动效，以及 Windows 11 Acrylic / Mica / 不透明窗口材质与透明度滑块。
- **概览、策略、连接与核心**：首次准备引导与原生 Shader/Plot/Canvas 实时流量和 7 日统计可视化；概览页提供右侧订阅抽屉、配置预览抽屉与覆写脚本抽屉；支持运行态策略组/节点测速热切换与实时连接追踪（支持一键加规则）；核心页支持 sing-box 下载、版本管理与校验。
- **配置切片**：在「通用」中设置本地端口与控制 API。日志、DNS、路由、出站和实验项支持表单与 JSON 两种编辑方式。切换分类会保留草稿，圆点标出尚未保存的分类。底部的「撤销」和「保存」只作用于当前分类。
  - Clash API 密钥不能为空。首次使用或打开缺少密钥、密钥为空白的配置时，应用会自动生成并保存密钥。可在「通用」中输入自定义密钥或点击「随机生成」，保存后重启核心生效。外部面板需要同步更新密钥。
  - 在右侧抽屉编辑 DNS 服务器、DNS 规则、路由规则或出站分组，确认后回到当前分类保存。DNS 支持推荐服务器与测速，出站支持地区预设与 `$nodes` 正则筛选。
  - 在「更多」中查看文件路径、打开文档或恢复默认值。切到 JSON 模式后还可在此格式化。
- **规则集与分组**：受管规则集支持远程 URL（ETag / SHA-256 条件更新）与手动 JSON 规则集，并提供精选社区市场（含按需自选的 `geosite-private` / `geoip-private` 等，不强制内置）；支持将多个规则集聚合成应用内 `@分组`，可从「规则集」页与「规则」页随时呼出共用右侧抽屉进行管理，并在配置合成时自动展开、按引用注入本地规则集。
- **规则与诊断**：支持 `domain`、`suffix`、`keyword`、`cidr`、`process`、`port`、`ruleset` 七类匹配，提供快速表单（含 `@分组`/规则集快捷点选）、批量简写、筛选、启停与排序；诊断页支持系统 DNS、直连 TCP、已保存 DNS 上游与本地端口探测。
  - Direct（直连）、Proxy（代理）、Block（拦截）各绑定一个本地 JSON 规则集。快速添加、批量输入和连接页一键添加都会按出口归集并去重。规则集引用和自定义出口仍单独排序。清空条件会保留文件、顺序和启停状态。
  - 在「规则集」列表顶部找到 Direct、Proxy、Block，点击对应行的「编辑」管理条件，也可从「规则」页对应行编辑，例如 `domain example.com` 精确匹配，`suffix example.com` 包含子域名。规则集文件位于 `rulesets/files/lanpath-{direct,proxy,block}.json`，由应用管理，随备份保存。合成配置时按选中核心调整源格式版本。
  - 规则模式下，建议将例外域名放在「规则」，通用分流放在「配置切片 → 路由」。自定义规则优先，重复或被覆盖的规则可在诊断中核对。保留默认 DNS 切片时，应用按路由顺序为域名、后缀、关键词和 `geosite-*` 规则集生成 DNS 规则。Direct 使用 `local`，Proxy 使用 `proxy`，Block 拒绝解析。含端口、进程、IP 等额外限制的规则不会自动转换。修改「配置切片 → DNS」后，以你的 DNS 配置为准。
  - 在「诊断」输入域名并点击「检查本地规则」，可查看已保存的匹配顺序、DNS 上游、预计出口和最近一条同域名活动连接。检查会用已选择的 sing-box 离线匹配本地规则集。进程、解析后的 IP、脚本修改及未重启的设置都可能影响实际结果。
- **覆写脚本**：本地 TypeScript 编辑器，带语法高亮、行号、撤销、括号缩进与常用字段补全，新建以 `function main(config) { return config; }` 起步。
- **请求设置、日志与备份**：支持独立代理策略（直连/系统/核心/自定义代理）；内存日志与磁盘只读日志分栏查看与导出；支持 age 加密备份（自动生成/复制强密码）与导入前摘要预览、事务化重启恢复。
- **草稿与并发保护**：未保存草稿受到离页与关闭保护，备份加解密/恢复等耗时事务进行中阻止误离页。

## 运行范围说明

- 「核心运行中」仅表示核心进程正常运行，不代表目标网络必然可达；应用底栏分别显示系统代理偏好开关和实际接管状态。Windows 上开启系统代理后，每次启动核心都会接管受支持的手动代理，关闭开关后取消授权。运行期间若其他软件改用自己的代理，底栏显示「重新接管」，点击后才会再次接管。停止核心时归还原设置，保留已确认的其他软件代理。
- 订阅、配置切片、规则与覆写脚本保存后，会在下次启动或重启核心时生效；诊断中的本地规则预估仅供排查参考。
- 当前版本仅运行用户态 loopback mixed 入口与 Clash API，并通过独立普通权限守护接管/恢复 Windows 系统代理；不包含 TUN/VPN 或 MITM 功能。

## 版本与开发调试

- 产品版本统一由仓库根 `VERSION` 控制，详见 [版本约定](../../VERSIONING.md)；当前处于 `0.2.x-rc.N` 候选阶段（`0.2.1-rc.3`），不提供旧数据兼容或迁移。
- 开发者可通过 `--ui-gallery` 参数启动组件画廊：`cargo run --locked --manifest-path apps/desktop/Cargo.toml -- --ui-gallery`（普通导航不暴露该入口）。
