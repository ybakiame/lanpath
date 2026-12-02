# Lanpath Panel 部署文件

本目录提供 systemd 服务单元文件，用于在 Linux 服务器上长期运行 Lanpath Panel Hub 与 Agent。

## 快速部署（推荐）

### 部署 Hub

使用 bootstrap 脚本一键安装：

```bash
curl -fsSL https://raw.githubusercontent.com/ybakiame/multi-proxy-panel/main/scripts/install-hub.sh | bash -s --
```

脚本会自动完成：架构检测、CLI 下载与 SHA256 校验、委托 `lanpath-panel install hub` 完成安装。安装后请按提示编辑 `/etc/lanpath-panel/hub.toml` 配置数据库，然后执行 `lanpath-panel init-db` 与 `systemctl enable --now lanpath-panel-hub`。

### 部署 Agent

在 Web 面板「节点管理」中点击「安装指令」按钮，复制命令到节点服务器执行：

```bash
curl -fsSL https://<your-hub-domain>/install.sh | bash -s -- \
  --hub-url "https://<your-hub-domain>:443" \
  --token "your-agent-token" \
  --name "node-01"
```

安装脚本会自动完成：架构检测、CLI 下载与 SHA256 校验、委托 `lanpath-panel install agent` 完成安装并启动服务。支持 `--uninstall` / `--purge` 卸载与 `--version` 指定版本。

## 常用 CLI 运维命令

```bash
# 查看状态
sudo lanpath-panel status

# 升级
sudo lanpath-panel upgrade hub
sudo lanpath-panel upgrade agent
sudo lanpath-panel upgrade cli

# 回滚
sudo lanpath-panel rollback hub
sudo lanpath-panel rollback agent

# 日志
sudo lanpath-panel logs hub --lines 100 --follow
sudo lanpath-panel logs agent --lines 50

# 重启
sudo lanpath-panel restart hub
sudo lanpath-panel restart agent

# 卸载
sudo lanpath-panel uninstall agent --purge
sudo lanpath-panel uninstall hub --purge
```

详见 [docs/deployment.md](../docs/deployment.md)。

---

## 手动部署（备用）

若因环境限制无法使用一键安装，可按以下步骤手动部署。

### 文件说明

| 文件 | 说明 |
|------|------|
| `clash-full-template.json` | Clash Meta 完整配置订阅模板（占位符方式） |
| `lanpath-panel-hub.service` | Hub 服务单元 |
| `lanpath-panel-agent.service` | Agent 服务单元（Token 仅从 env 读取，不进入进程参数） |
| `Caddyfile.example` | HTTPS、gRPC、公开订阅与管理认证分离的 Caddy 模板 |
| `lanpath-panel-maintenance.sudoers` | （可选）面板更新中心的受限 sudo 授权样例，见下文 |
| `lanpath-panel-hub-maintenance.conf` | （可选）Hub 维护 drop-in，仅放宽 `NoNewPrivileges`，见下文 |

### 可选：启用面板更新中心（Hub 自更新）

默认部署中 Hub 面板只**检测**更新并给出手动命令。若管理员希望直接在面板 `/system`
页触发 Hub 升级，需要显式安装以下两个授权文件（安装脚本**不会**自动安装）：

```bash
# 1. 受限 sudo 规则：proxypanel 用户只能以 root 执行这一条固定形状的命令
sudo install -o root -g root -m 0440 deploy/lanpath-panel-maintenance.sudoers \
  /etc/sudoers.d/lanpath-panel-maintenance
sudo visudo -cf /etc/sudoers.d/lanpath-panel-maintenance

# 2. systemd drop-in：仅放宽 NoNewPrivileges 以便 sudo 提权（其余加固不变）
sudo install -o root -g root -m 0644 deploy/lanpath-panel-hub-maintenance.conf \
  /etc/systemd/system/lanpath-panel-hub.service.d/10-maintenance.conf
sudo systemctl daemon-reload
sudo systemctl restart lanpath-panel-hub

# 3. 在 /etc/lanpath-panel/hub.env（或 hub.toml）中开启
PROXYPANEL_MAINTENANCE_ENABLED=true
```

风险与边界说明（完整版见 [docs/deployment.md](../docs/deployment.md#面板更新中心可选)）：

- sudoers 条目只放行固定参数形状：unit 名、CLI 路径与 `--status-file` 路径不可变，
  仅 `--version` / `--repo` 值可变；Hub 配置中的 `maintenance_*` 路径必须与之一致。
- drop-in 放宽 `NoNewPrivileges` 后，拿到面板 API 的攻击者可触发 Hub 自身的 root
  升级，属于有意的权限边界收缩，请仅在受信管理网络中启用。
- 更新通过 transient unit `lanpath-panel-hub-update` 运行，Hub 服务停止不会杀死
  进行中的更新；状态写入 `/opt/lanpath-panel/data/hub-update.json` 供面板轮询。

### 前置准备

1. 创建运行用户：

   ```bash
   sudo useradd -r -s /bin/false proxypanel
   ```

2. 准备目录：

   ```bash
   sudo mkdir -p /opt/lanpath-panel/{bin,web/dist,backup}
   sudo mkdir -p /var/lib/lanpath-panel/agent
   sudo mkdir -p /etc/lanpath-panel
   sudo chown -R proxypanel:proxypanel /opt/lanpath-panel /var/lib/lanpath-panel
   ```

3. 复制二进制文件（通过 `cargo build --release --workspace` 构建或从 Release 下载）：

   ```bash
   sudo cp target/release/lanpath-panel-hub /usr/local/bin/
   sudo cp target/release/lanpath-panel-agent /usr/local/bin/
   sudo cp target/release/lanpath-panel /usr/local/bin/
   ```

4. 复制前端产物：

   ```bash
   cd apps/panel && bun install && bun run build
   sudo cp -r apps/panel/dist/* /opt/lanpath-panel/web/dist/
   ```

5. 准备配置文件：

   ```bash
   sudo cp config/hub.example.toml /etc/lanpath-panel/hub.toml
   # 编辑 /etc/lanpath-panel/hub.toml，填入数据库、JWT secret 等
   ```

## 安装服务

```bash
sudo cp deploy/lanpath-panel-hub.service /etc/systemd/system/
sudo cp deploy/lanpath-panel-agent.service /etc/systemd/system/
sudo systemctl daemon-reload
```

## 启动 Hub

```bash
# 初始化数据库（首次部署）
sudo lanpath-panel init-db --database-url "postgres://..."

# 创建首个管理员
sudo lanpath-panel create-user \
  --database-url "postgres://..." \
  --username admin \
  --password "STRONG_PASSWORD"

# 启动并启用 Hub
sudo systemctl enable --now lanpath-panel-hub
sudo lanpath-panel logs hub --follow
```

## 启动 Agent

在节点服务器上创建 `/etc/lanpath-panel/agent.env`：

```bash
PROXYPANEL_HUB_URL=https://<your-hub-domain>:443
PROXYPANEL_AGENT_TOKEN=your-agent-token
```

然后启动：

```bash
sudo systemctl enable --now lanpath-panel-agent
sudo lanpath-panel logs agent --follow
```

## 状态查看

```bash
sudo lanpath-panel status
sudo systemctl status lanpath-panel-hub
sudo systemctl status lanpath-panel-agent
sudo lanpath-panel logs hub --lines 100
```

## 自动化部署

推荐使用 Release 产物 + `lanpath-panel` CLI 完成自动化部署（无需本地构建）：

### 部署 Hub

```bash
curl -fsSL https://github.com/ybakiame/multi-proxy-panel/releases/latest/download/install-hub.sh | sudo bash -s -- --version latest
```

或先安装 CLI 再执行：

```bash
sudo lanpath-panel install hub --version latest
# 按提示编辑 /etc/lanpath-panel/hub.toml 填入 database_url
sudo lanpath-panel init-db --database-url "postgres://..."
sudo systemctl enable --now lanpath-panel-hub
```

### 部署 Agent

在面板「节点管理 → 添加节点」生成一键接入命令，或手动执行：

```bash
curl -fsSL https://<your-hub-domain>/install.sh | sudo bash -s -- \
  --hub-url "https://<your-hub-domain>:443" \
  --token "<节点 token>" \
  --name "<节点名称>"
```

日常生命周期管理（升级 / 回滚 / 卸载 / 状态 / 日志）统一使用：

```bash
sudo lanpath-panel upgrade hub --version vX.Y.Z
sudo lanpath-panel rollback hub
sudo lanpath-panel status
```

## 订阅模板

在 Web 界面「订阅模板」中新建模板，选择内置格式（base64 / clash / sing-box 等）或粘贴自定义模板内容即可；创建订阅时选用对应模板生成客户端配置。


## 完整部署指南

详见 [docs/deployment.md](../docs/deployment.md)。
