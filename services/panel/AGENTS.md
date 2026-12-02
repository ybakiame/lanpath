# AGENTS.md — Lanpath Panel 开发代理指南

本文件是 AI 编码代理的入口，只保留文档导航和必须直接遵守的项目约束。详细命令、操作步骤和架构说明以目标文档为准，不在此重复。

开发方案、设计稿、架构决策记录、测试记录、临时分析和工作日志放在 `.tmp/work/`（已忽略），不要写入 `docs/` 或应用目录。README、CHANGELOG 和发布说明仅保留面向使用者的内容。

## 文档导航

| 需求 | 目标文档 |
|------|----------|
| 文档总入口 | [文档中心](docs/README.md) |
| 环境搭建、构建、测试、调试与常见开发任务 | [开发指南](docs/development.md) |
| devenv 安装、缓存与工具链说明 | [devenv 开发环境](../../devenv.md) |
| 组件、数据流、数据库、安全模型与扩展点 | [架构文档](docs/architecture.md) |
| API 变更与请求示例 | [API 参考](docs/api_reference.md) |
| 部署、升级与运维 | [部署指南](docs/deployment.md) |
| 原子提交、Conventional Commits、PR 与发布 | [贡献指南](docs/contributing.md) |
| 面板技术与设计约定 | [面板 AGENTS.md](apps/panel/AGENTS.md) |

修改子目录前，先检查并遵循该目录下更具体的 `AGENTS.md`。

## 项目边界

- Lanpath Panel 是 Rust Workspace，采用 Hub-Agent 架构；管理面板 `apps/panel` 由根目录 Bun workspace 管理。
- 组件职责、配置与订阅流程以[架构文档](docs/architecture.md)和当前实现为准。

## 开发环境

- 本地编译、运行、测试和提交钩子统一使用仓库 devenv 环境，不依赖宿主机 Bun、Protobuf 或系统库。
- 安装、进入环境、构建和调试命令见[开发指南](docs/development.md)与 [devenv 开发环境](../../devenv.md)。
- 提交流程沿用仓库根的 Husky 钩子。Lanpath Panel 的 Rust workspace 独立验证。

## 编码硬约束

- 遵循现有命名与模块组织：crate 使用 `pp-*`，二进制使用 `lanpath-panel-*`，Rust 标识符沿用标准命名风格；匹配相邻代码的结构和惯用法。
- 统一使用 `lanpath-panel-common` 的 `PanelError` / `PanelResult<T>`。大错误 variant 必须装箱，禁止新增 `result_large_err` 豁免；自定义 tonic 错误返回也应装箱。
- 禁止裸 `unwrap()` / `expect()`，仅测试或 `main` 初始化阶段允许。
- 异步统一使用 tokio；Sea-ORM 操作必须 `.await`，gRPC stream 和共享状态沿用现有通道与 `Arc` 模式。
- schema 变更必须使用 Sea-ORM Migration；逻辑或数据迁移注册到 `crates/lanpath-panel-db/src/upgrade.rs` 的 `UPGRADE_STEPS`，按版本门控执行一次，不得每次启动重复执行。
- 主键使用应用层生成的 UUID v4；JSON、时间戳和实体布局遵循 `lanpath-panel-db` 现有实体。
- 禁止直接修改 `crates/lanpath-panel-proto/src/lib.rs`；协议变更修改 `proto/` 后重新生成，枚举转换使用显式 `match`。
- 文件规模门禁以 `scripts/check-file-size.sh` 为准；接近预警线时先按职责拆分，而不是堆叠代码。
- 面板只能使用 Base UI 版 shadcn/ui 与语义化设计 token，具体规则见[面板 AGENTS.md](apps/panel/AGENTS.md)。

## 变更与验证

每轮工作包含发现、计划、实现、验证、文档和最终复查。功能、修复、重构与文档工作流见[开发指南](docs/development.md#变更工作流workflows)。

- 验证命令不在此复制，以[开发指南](docs/development.md)和 CI 配置为准。
- Rust 变更必须通过完整 Rust 门禁；前端变更必须通过面板 `verify`，关键交互另做浏览器或手动验证。
- 行为变更应附回归测试；无法自动化时，明确记录手动验证步骤和结果。
- 必须验证用户原始场景，不能只确认导入、编译或静态检查通过。
- 需要提交时遵循[贡献指南](docs/contributing.md)：一个提交只包含一个逻辑变更单元，不提交半成品或无关文件。
- 不得提交私钥、密钥配置、个人数据、生成产物或宿主机绝对路径。

## 文档同步

- API 变更：更新 `docs/api_reference.md`。
- 架构、模块或数据库结构变更：更新 `docs/architecture.md`。
- 构建或部署流程变更：更新 `README.md`、`docs/development.md` 或 `docs/deployment.md` 中对应文档。
- 用户可见行为变更：更新 `CHANGELOG.md`。
- 修改 `AGENTS.md` 所描述的规则时，同步更新本文件及相关交叉引用。

## 完成定义

- [ ] 请求已实现，范围限于一个逻辑变更单元。
- [ ] 已遵循对应工作流，相关检查通过，原始场景验证完成。
- [ ] 行为变更有回归测试，或已记录无法自动化的原因与手动验证结果。
- [ ] 受影响文档和 CHANGELOG 已同步。
- [ ] 已复查 diff，无无关改动、临时文件或未验证断言。
- [ ] 如需提交，提交原子化且符合 Conventional Commits。

## 停止与升级

遇到以下情况停止并请求人类决策，不得静默猜测或放宽规则：

- 实现与文档冲突且权威来源不明确；通常以当前实现和可验证行为为准。
- 未经决策的架构边界、公开接口或构建/部署契约变更。
- 新增强制门禁、流程或运维职责。
- 数据迁移、数据删除或其他不可逆操作。
- 需求歧义、验收标准无法确定，或安全影响无法判断。
