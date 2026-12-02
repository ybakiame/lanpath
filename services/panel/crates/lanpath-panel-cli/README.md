# Lanpath Panel CLI

管理命令行工具，用于数据库初始化、创建 API Key、创建管理员用户、生成 Token 等运维操作。

## 构建

```bash
# Debug
cargo build --bin lanpath-panel

# Release
cargo build --release --bin lanpath-panel
```

产物：`target/release/lanpath-panel`

## 常用命令

### 初始化数据库

```bash
lanpath-panel init-db --database-url "postgres://user:pass@localhost/proxypanel"
```

### 创建管理员用户

```bash
lanpath-panel create-user \
  --database-url "postgres://user:pass@localhost/proxypanel" \
  --username admin \
  --password "STRONG_PASSWORD"
```

### 创建 API Key

```bash
lanpath-panel create-api-key \
  --database-url "postgres://user:pass@localhost/proxypanel" \
  --name "cli-admin" \
  --scopes "*"
```

输出为原始 API Key，请妥善保存。

### 生成 Agent Token

```bash
lanpath-panel agent-token --node-name "tokyo-01"
```

### 预置节点

```bash
lanpath-panel provision-node \
  --database-url "postgres://user:pass@localhost/proxypanel" \
  --name "tokyo-01" \
  --hostname "tokyo-01.example.com" \
  --address "192.0.2.1"
```

输出 `node_id` 和 `token`。节点必须先在 Hub 预生成，再把面板生成的安装指令复制到目标 Agent 服务器执行；旧 `auto_register_agents` 配置已不再生效。

### 安装 Agent

```bash
sudo lanpath-panel install agent \
  --hub-url "https://panel.example.com:443" \
  --token "<预生成节点 token>" \
  --agent-id "<节点 UUID>" \
  --name "tokyo-01" \
  --version "vX.Y.Z"
```

Hub URL 必须使用 HTTPS，仅本机开发可使用 `http://127.0.0.1` 或 `http://localhost`。CLI 会拒绝空 Token、非法 UUID 和包含换行的参数。安装后 Token 由 `/etc/lanpath-panel/agent.env` 提供，不会写入 Agent 的 systemd 进程参数。

### 数据库诊断

```bash
lanpath-panel diagnose --database-url "postgres://user:pass@localhost/proxypanel"
```

### 检查更新

无需 root；省略组件时检查 Hub、Agent 和 CLI。CLI 未安装到 `/usr/local/bin` 时，仅在开发场景回退到当前编译版本。

```bash
lanpath-panel check-update
lanpath-panel check-update hub --repo ybakiame/multi-proxy-panel
lanpath-panel check-update cli --json
```

输出当前版本、更新通道的最新版本、是否有更新及 Release 页面；`--json` 输出机器可读数组。

### 升级与回滚

```bash
sudo lanpath-panel upgrade hub --version latest
sudo lanpath-panel upgrade agent --version 0.4.5 --repo ybakiame/multi-proxy-panel
sudo lanpath-panel upgrade hub --version v0.5.0-rc.1  # 显式选择 RC
sudo lanpath-panel upgrade cli --status-file /opt/lanpath-panel/upgrade-status.json
sudo lanpath-panel rollback hub
```

升级会先解析目标 Release（已安装 RC 的 `latest` 包含后续 RC 和稳定版，稳定版的 `latest` 仅选择稳定版）并完成下载、校验和解压，再备份和替换文件。相同版本会跳过，较旧目标会被拒绝（降级使用 `rollback`）。Hub 的二进制与 `web/dist` 一同备份和恢复；启动失败时会尝试从备份恢复旧版并报告结果——这是尽力恢复，不保证必然成功（备份仅保留最新一份，升级前请自行备份数据库与配置），且仅重新启动升级前处于 active 的服务。`--status-file` 原子写入 `running`、`succeeded`、`failed` 或 `rolled_back` JSON 状态。install、upgrade 和 rollback 共用 `/opt/lanpath-panel/maintenance.lock` 非阻塞锁。

Hub 自更新也可经面板 `/system` 页触发：Hub 通过受限 sudo + transient systemd unit 调用本 CLI（默认关闭，授权安装见 `deploy/lanpath-panel-maintenance.sudoers` 与根部署文档）。

## 环境变量

多数命令支持通过环境变量传入 `--database-url`：

```bash
export PROXYPANEL_DATABASE_URL="postgres://user:pass@localhost/proxypanel"
lanpath-panel init-db
```

## 测试

```bash
cargo test -p lanpath-panel-cli
```
