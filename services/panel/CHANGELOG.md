# Changelog

本文件记录 ProxyPanel 的用户可见变更。格式参照 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，
版本号遵循 [SemVer](https://semver.org/lang/zh-CN/)；提交与发布流程见
[docs/contributing.md](docs/contributing.md)。

> 维护说明：
> - `v0.4.0`–`v0.4.5` 条目依据仓库 git 发布标签（日期 + 标签说明）整理；`v0.4.0` 之前的
>   版本历史未在仓库中保留，不做回溯重建。
> - `[Unreleased]` 记录 `v0.5.0-rc.5` 之后 mainline 的主要变更主题（逐条提交历史见
>   `git log v0.5.0-rc.5..HEAD`），发布时按下述流程整理为新版本标题。

## [Unreleased]

## [0.5.0-rc.8]

- 节点维护支持检查 Agent 更新并复制升级命令，以及下发 sing-box 启停控制。

## [0.5.0-rc.7]

- RC 安装通过面板和 CLI 检测更新时可发现后续 RC 和稳定版。

- 安装目录、配置目录和 Agent 数据目录默认使用 `lanpath-panel` 命名。

- 修复 Agent 通过受信任反向代理接入时节点地址不更新的问题。

- 修复默认 sing-box 订阅缺少节点域名解析器而无法在 sing-box 1.14 加载的问题。

- 节点绑定支持一键预填同机 Caddy 的证书链和私钥同步路径。

- 新增、修改或删除生效的节点绑定时标记配置待推送。

- 面板制品与更新源迁至 Lanpath 仓库，更新检测按 `panel/v*` 独立选择稳定版。

- 生产 CLI、systemd 单元和 Linux 制品采用 `lanpath-panel` 命名，沿用配置与数据路径。

- 服务端更名为 Lanpath Panel，Web 管理面板采用 Lanpath 品牌图标。
- Hub 与 Agent 仅管理 sing-box，保留 Clash YAML 订阅导出。

- ProxyPanel 源码纳入 Lanpath 仓库，保留独立版本和二进制发布入口。
- 部署使用 Linux 二进制与 systemd，开发数据库由单独的 PostgreSQL 实例提供。
- 移除 VLESS + XHTTP 服务端协议及订阅导出。

## [0.5.0-rc.5] - 2026-10-30

### Fixed

- 已接入节点必须显式确认后才轮换 Token，避免点击“接入指令”误断 Agent；节点 online 状态改为按最近 90 秒心跳判断。

## [0.5.0-rc.4] - 2026-10-29

### Added

- 协议表单按核心与协议提供官方配置文档链接；XHTTP 增加路径、Host、模式说明和默认值。

### Security

- 强化预生成节点安装链路：Agent Token 不再出现在 systemd 进程参数中，安装脚本与 CLI 校验必填参数并要求非本机 Hub 使用 HTTPS，下载增加协议、超时和重试约束；Hub/Caddy 模板仅监听本机并分离公开端点与管理认证。

### Changed

- 开发环境全面迁移到原生 devenv CLI：`devenv.nix` + `devenv.yaml` + `devenv.lock`，本地与 CI 统一使用 `devenv shell`，移除 flake 入口及额外 substituters，仅使用官方缓存。
- 核心版本支持按核心一键使用最新正式版或预发布版，保留历史版本选择与手动灰度推送。
- 节点操作新增“申请证书”，复用证书申请表单并固定目标节点；证书页继续负责状态、续期与删除。
- 客户端创建不再自动生成订阅；管理员在客户端详情中选择节点分组并显式启用，支持链接、二维码、格式、有效期、启停与 Token 轮换；独立订阅页收敛为订阅模板管理。
- “协议配置”统一更名为“协议模板”，明确需经节点绑定后生成实际入站。

### Removed

- 清理协议列表和前端类型中已无后端依赖的 `core_version` 残留。
- 移除 `auto_register_agents` 及 Agent 自动注册路径；所有节点必须先在 Hub 预生成，旧配置键不再生效。

### Fixed

- 节点核心目录读取失败现在返回明确错误，不再与“尚未安装核心”混淆；部署模板支持独立灰云 gRPC 子域名，避免 Cloudflare HTML 挑战中断 Agent 注册。
- 协议表单中的客户端 UUID/密码改为禁用的自动注入字段，TLS 必需协议默认且强制启用；修复 Clash XHTTP 订阅使用错误配置键并遗漏 mode/SNI 的问题。
- 修正 README 与文档中的支持协议、订阅输出、节点接入和安装示例，并精简重复的开发部署说明。

## [0.5.0-rc.3] - 2026-10-28

### Removed

- 移除 pi 编码代理配置及其当前文档引用；保留 `.agents` 项目规则与局部面板约定。

### Fixed

- 修复节点、客户端等表格操作菜单点击后不执行任何操作的问题。
- 修复 Hub Release 的前端资源目录与 CLI 安装、升级路径不一致的问题；CLI 同时兼容已发布压缩包中的旧目录，缺少前端资源时不再静默完成安装。

## [0.5.0-rc.2] - 2026-10-25

### Added

- 开发环境支持 direnv 自动加载：新增 `.envrc`（nix-direnv 3.1.0，watch flake/devenv/nix 文件）。

### Changed

- **管理面板 UI 骨架重设计**：灰白工作区 + 白色圆角卡片 + 湖水青重点卡的新视觉骨架（全量 OKLCH token、亮暗主题），分组导航 + 紧凑顶部栏 + 移动抽屉，登录页品牌区/表单区分栏，仪表盘改为真实数据的欢迎区、KPI 与局部加载/错误重试；新增 Hub/UI 双版本标识。
- **表格易用性**：全部数据表统一为共享 DataTable，提供 sticky 表头、统一密度和加载/错误/空态；节点与客户端操作收进行菜单，小屏改为关键字段卡片，宽表保留键盘可访问的内部滚动。
- **构建环境**：开发环境迁移至 devenv flake 集成——新增 `devenv.nix` 与 `nix/tools.nix`（原 `flake.nix` 工具清单与运行时库原样迁移），`flake.nix` 改用 `devenv.lib.mkShell`（devenv v2.4.0，nixpkgs 保持 nixos-unstable，新增 devenv binary cache、国内镜像全部保留）；所有 `nix develop` 调用统一带 `--no-pure-eval`（devenv 定位项目根目录所需）；不启用 devenv git hooks，husky 仍是唯一提交检查入口。详见 [Nix 开发环境](nix-flake.md)。

## [0.5.0-rc.1] - 2026-10-25

### Fixed

- **日志记录**：Hub 运行日志通过有界异步队列写入数据库；日志页可切换系统/节点日志，支持刷新、首页自动更新、完整消息展开和明确的加载失败提示。Hub 与 Agent 持久化日志增加凭据脱敏及字段长度限制。

### Changed

- **管理面板 UI**：从 HeroUI 完整迁移到 Base UI 版 shadcn/ui，组件源码纳入仓库以便定制；移动导航改用可访问的侧栏抽屉，分页补齐双语可访问名称并在调整每页条数后回到第一页。
- **开发与构建配置**：Rust/Bun workspace、依赖锁、Nix、CI 与提交钩子按服务端范围收窄。Linux CI 检查使用项目 Nix 环境，服务端发布与部署链路保持兼容。

### Added

- **CLI 检查更新**：`lanpath-panel check-update` 无需 root 对比 Hub/Agent/CLI 当前版本与最新稳定 Release，支持 `--json` 机器可读输出；`upgrade`/`rollback` 共用 `maintenance.lock` 非阻塞锁，`upgrade --status-file` 原子写入 JSON 状态，失败时尝试从最新备份恢复（备份仅保留一份）。
- **Hub 面板更新中心**：新增 `GET/POST /api/v1/system/update` 与 `GET /api/v1/system/update/status`（scope `system:read`/`system:write`）及面板 `/system` 页。默认仅检测更新并给出手动命令；管理员可选安装受限 sudoers 规则与 `NoNewPrivileges=false` drop-in 后开启面板一键升级（transient unit 执行，Hub 停止不中断更新；本版本不含 Agent 远程升级）。
- WSL `:Zone.Identifier` 清理脚本（`scripts/clear-zone-identifier.sh`）。
- 补充 GNU AGPL-3.0 `LICENSE` 文件，明确 `AGPL-3.0-or-later` 许可。

## [0.4.5] - 2026-08-25

### Changed

- 备份仅保留最新一份。

### Removed

- 清理过时脚本。

### Security

- 移除泄露密钥。

## [0.4.4] - 2026-08-24

### Fixed

- 修复节点列表慢查询。
- 调整 `agent_logs` 保留策略。
- 修复 CLI `chown` 问题。

## [0.4.3] - 2026-08-23

### Added

- 节点接入两阶段向导。
- 节点状态筛选。

### Fixed

- 保护 Agent 托管字段。

## [0.4.2] - 2026-08-23

### Fixed

- 修复 CLI 升级运行中服务失败（ETXTBSY）。

## [0.4.1] - 2026-08-23

### Fixed

- 修复 CLI 跨文件系统安装失败（EXDEV）。

## [0.4.0] - 2026-08-23

### Added

- CLI 生命周期管理。
- 一键安装指令。
- 前端引入 TanStack Query。
- CI/CD Release 流程。

[Unreleased]: https://github.com/ybakiame/multi-proxy-panel/compare/v0.5.0-rc.2...HEAD
[0.5.0-rc.2]: https://github.com/ybakiame/multi-proxy-panel/releases/tag/v0.5.0-rc.2
[0.5.0-rc.1]: https://github.com/ybakiame/multi-proxy-panel/releases/tag/v0.5.0-rc.1
[0.4.5]: https://github.com/ybakiame/multi-proxy-panel/releases/tag/v0.4.5
[0.4.4]: https://github.com/ybakiame/multi-proxy-panel/releases/tag/v0.4.4
[0.4.3]: https://github.com/ybakiame/multi-proxy-panel/releases/tag/v0.4.3
[0.4.2]: https://github.com/ybakiame/multi-proxy-panel/releases/tag/v0.4.2
[0.4.1]: https://github.com/ybakiame/multi-proxy-panel/releases/tag/v0.4.1
[0.4.0]: https://github.com/ybakiame/multi-proxy-panel/releases/tag/v0.4.0
