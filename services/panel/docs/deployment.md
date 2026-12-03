# Lanpath Panel 部署指南

本文档描述如何在生产环境中部署 Lanpath Panel 的各个组件。

---

## 目录

1. [部署要求](#部署要求)
3. [CLI 生命周期管理](#cli-生命周期管理)
4. [节点一键安装（推荐）](#节点一键安装推荐)
5. [手动部署](#手动部署)
6. [高可用部署](#高可用部署)
7. [安全配置](#安全配置)
8. [监控与日志](#监控与日志)
9. [备份与恢复](#备份与恢复)
10. [升级指南](#升级指南)
11. [故障排查](#故障排查)
12. [CI/CD 产物说明](#cicd-产物说明)

---

## 现有安装切换

从原 ProxyPanel 切换时，先备份 Hub 数据库和当前配置。首个 Lanpath Panel 候选版本为 `v0.5.0-rc.6`，在发布仓库出现对应制品后，用固定标签操作。新安装使用 `/etc/lanpath-panel`、`/opt/lanpath-panel` 和 `/var/lib/lanpath-panel`。现有主机应先完成路径迁移，再安装采用新路径的制品。路径迁移应覆盖 systemd 单元、数据库连接路径、证书配置与本机运维任务。

现有主机的迁移由随集成工作提供的本地脚本执行。安装新宿主时，候选版本请显式指定版本，以便下载相应的 Lanpath Panel 制品。

## 部署要求

### Hub 服务器

| 资源 | 最低配置 | 推荐配置 |
|------|----------|----------|
| CPU | 2 核 | 4 核 |
| 内存 | 2 GB | 4 GB |
| 磁盘 | 20 GB SSD | 50 GB SSD |
| 网络 | 100 Mbps | 1 Gbps |
| 操作系统 | Ubuntu 22.04 LTS | Ubuntu 22.04/24.04 LTS |

### Agent 服务器（节点）

| 资源 | 最低配置 | 推荐配置 |
|------|----------|----------|
| CPU | 1 核 | 2 核 |
| 内存 | 512 MB | 1 GB |
| 磁盘 | 10 GB | 20 GB |
| 网络 | 100 Mbps | 500 Mbps |

### 依赖服务

| 服务 | 版本 | 说明 |
|------|------|------|
| PostgreSQL | 15+ | 数据持久化 |
| Redis | 7+ | 可选，用于缓存和会话 |
| Nginx / Caddy | 最新 | 反向代理和 TLS |

---

## 反向代理

#### Nginx 配置示例

```nginx
# /etc/nginx/sites-available/proxypanel
server {
    listen 443 ssl http2;
    server_name panel.example.com;

    ssl_certificate /path/to/cert.pem;
    ssl_certificate_key /path/to/key.pem;

    # Agent gRPC 长连接
    location /proxypanel.HubAgent/ {
        grpc_pass grpc://127.0.0.1:50052;
        grpc_set_header Host $host;
        grpc_read_timeout 1h;
        grpc_send_timeout 1h;
    }

    # Web 前端和 API
    location / {
        proxy_pass http://127.0.0.1:8081;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }
}
```

#### Caddy 配置示例

生产环境可直接参考 `deploy/Caddyfile.example`。模板使用独立 `grpc.example.com` 承载 gRPC，面板域名分离公开订阅/安装脚本与管理 UI/API/metrics，并为管理入口增加 Basic Auth。使用 `caddy hash-password` 交互生成哈希并替换模板占位符，不要把密码或真实哈希提交到仓库。

推荐将 gRPC 子域名设为 **DNS only（灰云）**，避免 Cloudflare 的 HTML 挑战或 WAF 403 中断长连接；网页和订阅仍可保持代理。`public_grpc_url` 应指向 `https://grpc.example.com:443`，已有节点需要同步更新 `PROXYPANEL_HUB_URL` 并重启 Agent。配置后可用以下命令检查：

```bash
curl -i -X POST 'https://grpc.example.com/proxypanel.HubAgent/Stream' \
  -H 'content-type: application/grpc' -H 'te: trailers' --data-binary ''
```

使用反向代理承载 gRPC 时，在 Hub 的 `trusted_proxy_ips` 中填写与 Hub 直接相连的代理地址（同机 Caddy 通常是 `127.0.0.1,::1`）。Hub 在 Agent 注册认证成功后读取代理追加的 `X-Forwarded-For` 最后一项，用它更新节点 IP。手动设置的节点域名仍独立于 IP。

响应头应为 `content-type: application/grpc`，不应是 `text/html` 或 Cloudflare 403 页面。标准版 Caddy 没有内置 `rate_limit` 指令；限流应在网关、CDN 或配套的访问控制层实现。

---

## Hub 同机 Agent 的 AnyTLS 证书

托管证书由绑定节点的 Agent 签发和续期，并写入其数据目录下的 `certs/`。Hub 同机 Agent 也可以使用此模式。签发使用 HTTP-01，证书域名须指向该节点，外网须能访问 TCP 80，且 Agent 必须能绑定本机 TCP 80。若 Caddy 已占用该端口，Agent 的托管签发会发生监听冲突。

如果这台机器由 Caddy 管理证书，请在 AnyTLS 的节点绑定中选择证书文件方式，点击「填入同机 Caddy 证书路径」可预填 `/etc/lanpath-panel/agent-tls/fullchain.pem` 和 `/etc/lanpath-panel/agent-tls/privkey.pem`。可按部署情况编辑两条绝对路径，路径以运行 sing-box 的机器为准。用部署侧的续期同步任务将匹配的证书和私钥发布到专用目录，每次续期先校验新文件再替换。给 Agent 服务账户所需的目录遍历和文件读取权限即可，保留 Caddy 存储目录的原有权限。

以默认 systemd 服务账户检查两条实际配置路径：

```bash
sudo -u proxypanel test -r /etc/lanpath-panel/agent-tls/fullchain.pem
sudo -u proxypanel test -r /etc/lanpath-panel/agent-tls/privkey.pem
```

保存并推送绑定后，确认 sing-box 已监听该绑定的 TCP 端口，再用匹配证书的域名作为 SNI 验证客户端连接。AnyTLS 的连接应直达该端口或经四层 TCP 转发，Caddy 的 HTTP 反向代理用于面板和 gRPC 等 HTTP 流量。

## CLI 生命周期管理

已安装 RC 时，面板和 CLI 会检测后续 RC 及稳定版。稳定版安装只检测稳定版。

`lanpath-panel` CLI 提供统一的组件安装、升级、回滚、卸载和运维能力。所有涉及系统变更的操作（install / upgrade / rollback / uninstall / restart）需要 root 权限执行。

### 子命令参考表

| 子命令 | 语法 | 说明 |
|--------|------|------|
| `check-update` | `lanpath-panel check-update [hub\|agent\|cli] [--repo owner/repo] [--json]` | 只读：对比当前版本与最新稳定 Release，无需 root |
| `install hub` | `lanpath-panel install hub [--version latest\|vX.Y.Z] [--repo owner/repo]` | 下载并安装 Hub（含 CLI 二进制与 web/dist），自动生成 `hub.toml` 模板（jwt_secret 随机填充）和 `hub.env`，写入 systemd unit |
| `install agent` | `lanpath-panel install agent --hub-url <url> --token <t> [--agent-id <uuid>] [--name <n>] [--version ...] [--repo ...]` | 下载并安装 Agent，写入 `agent.env` 与 systemd unit，自动 enable --now 并检查运行状态 |
| `upgrade` | `lanpath-panel upgrade <agent\|hub\|cli> [--version ...] [--repo ...] [--status-file <path>]` | 下载目标版本 → SHA256 校验 → 备份现二进制 → 替换 → 有服务则重启；启动失败时**尝试**回滚备份（尽力恢复，不保证必然成功）并报告结果；`--status-file` 原子写入 JSON 状态供面板轮询 |
| `rollback` | `lanpath-panel rollback <agent\|hub>` | 从 `/opt/lanpath-panel/backup/` 恢复最近一份备份并重启服务（备份仅保留最新一份） |
| `uninstall` | `lanpath-panel uninstall <agent\|hub> [--purge]` | stop / disable / 删 unit / 删二进制与对应 env；`--purge` 额外删数据目录 |
| `status` | `lanpath-panel status` | 只读：各组件 installed / 版本 / systemd active / enabled / env 文件存在性 |
| `logs` | `lanpath-panel logs <agent\|hub> [--lines N] [--follow]` | 调用 journalctl 查看日志，默认 50 行 |
| `restart` | `lanpath-panel restart <agent\|hub>` | 重启对应 systemd 服务 |

### 安装 Hub

```bash
sudo lanpath-panel install hub
```

执行内容：
1. 从 GitHub Release 下载 `lanpath-panel-hub-linux-{arch}.tar.gz`（含 `lanpath-panel-hub`、`lanpath-panel` CLI 与 `web/dist`）
2. 二进制安装到 `/usr/local/bin/`，`web/dist` 安装到 `/opt/lanpath-panel/web/dist/`
3. 若 `/etc/lanpath-panel/hub.toml` 不存在，自动生成模板（`jwt_secret` 随机生成，`database_url` 留占位）
4. 写入 `/etc/lanpath-panel/hub.env`（权限 0600，属主 proxypanel）与 systemd unit

**注意：安装完成后不会自动启动 Hub**，因为数据库尚未配置。请按提示执行：

```bash
# 1. 编辑配置文件，填入正确的数据库连接
sudo nano /etc/lanpath-panel/hub.toml

# 2. 初始化数据库
sudo lanpath-panel init-db --database-url "postgres://proxypanel:PASSWORD@localhost/proxypanel"

# 3. 创建管理员
sudo lanpath-panel create-user \
  --database-url "postgres://proxypanel:PASSWORD@localhost/proxypanel" \
  --username admin --password "STRONG_PASSWORD"

# 4. 启动服务
sudo systemctl enable --now lanpath-panel-hub
```

### 安装 Agent

```bash
sudo lanpath-panel install agent \
  --hub-url "https://grpc.example.com:443" \
  --token "your-agent-token" \
  --name "tokyo-01"
```

执行内容：
1. 下载 `lanpath-panel-agent-linux-{arch}.tar.gz` 并校验 SHA256
2. 安装二进制到 `/usr/local/bin/lanpath-panel-agent`
3. 写入 `/etc/lanpath-panel/agent.env`（含 `HUB_URL`、`TOKEN`、`AGENT_ID`、`NAME`、`RUST_LOG`）
4. 创建 systemd unit 并 `enable --now`
5. 检查 `is-active`，失败时打印 journalctl 尾部并非零退出

### 升级流程

```bash
# 升级到最新版本
sudo lanpath-panel upgrade hub
sudo lanpath-panel upgrade agent
sudo lanpath-panel upgrade cli

# 升级到指定版本
sudo lanpath-panel upgrade hub --version v0.3.4
```

升级内部流程：
1. 读取当前已安装版本（`<bin> --version`）
2. 下载目标版本的 tar.gz 与 SHA256SUMS，校验哈希
3. 备份现有二进制（Hub 同时备份 `web/dist`）到 `/opt/lanpath-panel/backup/`；**备份仅保留最新一份**，旧备份会被清理
4. 替换二进制
5. 若对应服务已 enable，执行 `systemctl restart`
6. 检查 `is-active`：失败则尝试从备份恢复旧版并重启、报告结果。这是尽力恢复——若恢复本身也失败（如备份损坏），需要人工介入：`sudo lanpath-panel rollback <component>` 或从 Release 重装的旧版本

> 升级前请自行备份数据库与 `/etc/lanpath-panel/` 配置；CLI 只保护二进制与 `web/dist`。

> CLI 自升级（`upgrade cli`）不涉及服务操作，因为 Linux 允许替换运行中二进制。

### 回滚流程

```bash
sudo lanpath-panel rollback hub
sudo lanpath-panel rollback agent
```

从 `/opt/lanpath-panel/backup/` 下查找该组件最新的 `.bak` 备份，恢复并重启服务。无备份时报错退出。

### 卸载

```bash
# 卸载 Agent（保留数据）
sudo lanpath-panel uninstall agent

# 彻底卸载 Hub 并删除所有数据
sudo lanpath-panel uninstall hub --purge
```

卸载行为：
- stop / disable / 删除 systemd unit
- 删除对应二进制与对应 env 文件
- `--purge` 额外删除组件数据目录（Agent: `/var/lib/lanpath-panel/agent`；Hub: 提示数据库不在本机删除范围）
- 共享目录（`/etc/lanpath-panel`、`/opt/lanpath-panel`、`/var/lib/lanpath-panel`）仅在为空时删除

### 状态查看

```bash
lanpath-panel status
```

输出示例：

```text
组件         已安装      版本              Active     Enabled    Env 文件
------------------------------------------------------------------------
hub          是          0.3.3             是         是         是
agent        是          0.3.3             是         是         是
cli          是          0.3.3             -          -          -
```

### 日志查看

```bash
# 查看 Hub 最近 100 行
sudo lanpath-panel logs hub --lines 100

# 实时跟踪 Agent 日志
sudo lanpath-panel logs agent --follow
```

### 路径约定

| 路径 | 说明 |
|------|------|
| `/usr/local/bin/{lanpath-panel,lanpath-panel-hub,lanpath-panel-agent}` | 二进制文件 |
| `/etc/lanpath-panel/{hub.toml,hub.env,agent.env}` | 配置文件（env 文件权限 0600，属主 proxypanel） |
| `/var/lib/lanpath-panel/{,agent}` | 数据目录 |
| `/opt/lanpath-panel/{bin,web/dist,backup}` | 工作目录与备份 |
| `/opt/lanpath-panel/backup/<binary>.<ver>.bak` | 升级前自动备份 |
| `/etc/systemd/system/lanpath-panel-{hub,agent}.service` | systemd 服务单元 |

---

## 节点一键安装（推荐）

Hub 提供公开端点 `/install.sh` 与 `/install-hub.sh` 伺服 bootstrap 脚本。当前接入流程为“在 Hub 预生成节点 → 在面板生成安装指令 → 到目标 Agent 服务器执行”；自动注册已移除，旧 `auto_register_agents` 配置可删除且不会恢复旧行为。脚本自动检测架构、下载 CLI、校验 SHA256，再委托 `lanpath-panel install` 完成安装；下载仅允许 HTTPS，并带连接超时与有限重试。

### 前置配置

在 Hub 配置中设置以下配置项（环境变量或配置文件）：

| 配置项 | 环境变量 | 说明 |
|--------|----------|------|
| `public_http_url` | `PROXYPANEL_PUBLIC_HTTP_URL` | Hub 对外 HTTP 地址，用于生成安装脚本 URL |
| `public_grpc_url` | `PROXYPANEL_PUBLIC_GRPC_URL` | Hub 对外 gRPC 地址，用于 Agent 连接 |
| `release_repo` | `PROXYPANEL_RELEASE_REPO` | GitHub 仓库地址，默认 `ybakiame/lanpath` |

### 面板生成安装指令

1. 在 Web 前端 **节点管理** 页面，点击目标节点的「安装指令」按钮
2. 系统调用 `POST /api/v1/nodes/{id}/install-command`，自动：
   - 轮换该节点的 token（旧 token 立即失效）
   - 生成包含 `--hub-url`、`--token`、`--agent-id`、`--name`、`--version` 的 `curl \| bash` 命令
3. 复制弹窗中的命令，在目标 Agent 服务器上以 root 执行；不要在 Hub 上重复执行节点安装命令

每次生成指令都会轮换长期 Token。对已经接入的节点，旧 Token 会失效并导致断连；命令中的 Token 也会进入 shell 历史，请勿粘贴到日志、工单或公开聊天中。执行前可使用 `history -d` 清理对应历史项，或由管理员通过安全的带外方式传递命令。

### 手动执行一键安装 Agent

若已知预生成节点的 token，也可直接在目标 Agent 服务器上执行。非本机 Hub 必须使用 HTTPS；`http://127.0.0.1` 与 `http://localhost` 仅用于本机开发：

```bash
curl -fsSL https://panel.example.com/install.sh | bash -s -- \
  --hub-url "https://grpc.example.com:443" \
  --token "your-agent-token" \
  --agent-id "<预生成节点 UUID>" \
  --name "tokyo-01" \
  --version "v0.5.0-rc.3"
```

### 一键安装 Hub

```bash
curl -fsSL https://raw.githubusercontent.com/ybakiame/lanpath/main/services/panel/scripts/install-hub.sh | bash -s --
```

### install-agent.sh 参数表

| 参数 | 必需 | 说明 |
|------|------|------|
| `--hub-url <url>` | ✅ | Hub gRPC 地址（`--uninstall` 时除外） |
| `--token <token>` | ✅ | 节点 token |
| `--agent-id <uuid>` | ❌ | 节点 UUID（面板生成时会自动填入） |
| `--name <name>` | ❌ | 节点显示名，默认取 `hostname` |
| `--version <ver>` | ❌ | 版本，默认 `latest` |
| `--repo <owner/repo>` | ❌ | GitHub 仓库，默认 `ybakiame/lanpath` |
| `--uninstall` | ❌ | 卸载服务（保留数据） |
| `--purge` | ❌ | 配合 `--uninstall` 删除数据与配置 |
| `-h, --help` | ❌ | 显示帮助 |

### systemd 管理命令

安装完成后，组件以 systemd 服务运行：

```bash
# 查看状态
sudo systemctl status lanpath-panel-agent
sudo systemctl status lanpath-panel-hub

# 查看实时日志
sudo journalctl -u lanpath-panel-agent -f
sudo journalctl -u lanpath-panel-hub -f

# 重启服务
sudo systemctl restart lanpath-panel-agent
sudo systemctl restart lanpath-panel-hub

# 停止服务
sudo systemctl stop lanpath-panel-agent
sudo systemctl stop lanpath-panel-hub
```

### 升级 Agent

推荐直接使用 CLI：

```bash
sudo lanpath-panel upgrade agent
```

重装节点时才重复执行 bootstrap 脚本。它会重写 env 并安装指定版本，不等价于日常二进制升级；所需新 Token 应通过面板重新生成安装指令获得：

```bash
curl -fsSL https://panel.example.com/install.sh | bash -s -- \
  --hub-url "https://grpc.example.com:443" \
  --token "your-new-token"
```

### 卸载 Agent

```bash
# 仅卸载服务，保留数据
sudo lanpath-panel uninstall agent

# 彻底卸载并删除所有数据
sudo lanpath-panel uninstall agent --purge
```

---

## 手动部署

### 1. 准备部署产物

从项目 Release 获取与服务器架构匹配的 Hub 发布包，并校验随附的 `SHA256SUMS`。
服务端发布包由既有 GNU/Linux runner 构建，保持部署兼容性；本地源码构建与验证使用
项目 Nix 环境，流程见 [开发指南](development.md)。

```bash
# 示例为 x86_64；aarch64 服务器使用对应架构发布包
# 包含 lanpath-panel-hub、lanpath-panel 与 dist/ 前端文件
sha256sum -c SHA256SUMS --ignore-missing
tar -xzf lanpath-panel-hub-linux-x86_64.tar.gz
```

### 2. 部署 Hub

```bash
# 在 Hub 服务器上
sudo mkdir -p /opt/lanpath-panel/{bin,config,web/dist}
sudo cp lanpath-panel-hub /opt/lanpath-panel/bin/
sudo cp lanpath-panel /opt/lanpath-panel/bin/

# 创建配置文件
sudo tee /opt/lanpath-panel/config/hub.toml << 'EOF'
listen = "127.0.0.1:8081"
grpc_listen = "127.0.0.1:50052"
database_url = "postgres://proxypanel:PASSWORD@localhost/proxypanel"
static_dir = "/opt/lanpath-panel/web/dist"
EOF

# 复制前端文件
sudo cp -r dist/* /opt/lanpath-panel/web/dist/
```

### 3. 创建 systemd 服务

#### Hub 服务

```bash
sudo tee /etc/systemd/system/proxypanel-hub.service << 'EOF'
[Unit]
Description=Lanpath Panel Hub
After=network.target postgresql.service

[Service]
Type=simple
User=proxypanel
Group=proxypanel
WorkingDirectory=/opt/lanpath-panel
ExecStart=/opt/lanpath-panel/bin/lanpath-panel-hub --config /opt/lanpath-panel/config/hub.toml
Restart=always
RestartSec=5
Environment="RUST_LOG=lanpath_panel_hub=info"

[Install]
WantedBy=multi-user.target
EOF
```

#### Agent 服务

```bash
sudo tee /etc/systemd/system/proxypanel-agent.service << 'EOF'
[Unit]
Description=Lanpath Panel Agent
After=network.target

[Service]
Type=simple
User=proxypanel
Group=proxypanel
WorkingDirectory=/opt/lanpath-panel
EnvironmentFile=-/etc/lanpath-panel/agent.env
ExecStart=/usr/local/bin/lanpath-panel-agent \
  --hub-url ${PROXYPANEL_HUB_URL} \
  --data-dir /var/lib/lanpath-panel/agent \
  --bin-dir /opt/lanpath-panel/bin
UMask=0077
Restart=on-failure
RestartSec=10

[Install]
WantedBy=multi-user.target
EOF
```

### 4. 启动服务

```bash
# 创建用户
sudo useradd -r -s /bin/false proxypanel
sudo chown -R proxypanel:proxypanel /opt/lanpath-panel

# 创建 Agent 数据目录
sudo mkdir -p /var/lib/lanpath-panel
sudo chmod 700 /var/lib/lanpath-panel

# 重载 systemd
sudo systemctl daemon-reload

# 启动 Hub
sudo systemctl enable --now proxypanel-hub

# 启动 Agent（在节点服务器上）
sudo systemctl enable --now proxypanel-agent

# 查看状态
sudo systemctl status proxypanel-hub
sudo journalctl -u proxypanel-hub -f
```

---

## 高可用部署

### 架构图

```
                    ┌─────────────┐
                    │   Caddy /   │
                    │   Nginx     │
                    │  (Load Bal) │
                    └──────┬──────┘
                           │
           ┌───────────────┼───────────────┐
           ▼               ▼               ▼
    ┌────────────┐  ┌────────────┐  ┌────────────┐
    │ Hub Instance│  │ Hub Instance│  │ Hub Instance│
    │     #1     │  │     #2     │  │     #3     │
    └──────┬─────┘  └──────┬─────┘  └──────┬─────┘
           │               │               │
           └───────────────┼───────────────┘
                           ▼
                    ┌─────────────┐
                    │ PostgreSQL  │
                    │  (Primary)  │
                    └─────────────┘
                           │
                    ┌──────┴──────┐
                    ▼             ▼
            ┌─────────────┐ ┌─────────────┐
            │  PostgreSQL │ │  PostgreSQL │
            │  (Replica)  │ │  (Replica)  │
            └─────────────┘ └─────────────┘
```

### 注意事项

1. **gRPC 连接**: Agent 与 Hub 建立长连接，负载均衡器需支持 TCP/HTTP2 会话保持
2. **状态同步**: Hub 实例间的 Agent 连接表不共享，推送配置时仅连接到特定 Hub 的 Agent 可接收
3. **数据库**: 使用 PostgreSQL 主从 + 连接池（PgBouncer）
4. **建议**: 当前版本建议单 Hub 实例部署，多实例架构将在后续版本完善

---

## 安全配置

### 1. 数据库安全

```sql
-- 创建专用数据库用户
CREATE USER proxypanel_app WITH PASSWORD 'strong_password';
GRANT CONNECT ON DATABASE proxypanel TO proxypanel_app;
GRANT USAGE ON SCHEMA public TO proxypanel_app;
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO proxypanel_app;
GRANT USAGE ON ALL SEQUENCES IN SCHEMA public TO proxypanel_app;
```

### 2. 防火墙规则

```bash
# Hub 服务器（HTTP 与 gRPC 均经本机 Nginx/Caddy）
sudo ufw default deny incoming
sudo ufw allow 22/tcp      # SSH，按实际管理端口调整
sudo ufw allow 443/tcp     # HTTPS 与 gRPC
sudo ufw enable

# 若绕过反代、使用原生 gRPC TLS，仅允许节点网段访问 50052：
# sudo ufw allow from AGENT_IP_RANGE to any port 50052 proto tcp

# Agent 服务器：Agent 主动连接 Hub，不需要开放 50052 入站
sudo ufw default deny incoming
sudo ufw allow 22/tcp      # SSH，按实际管理端口调整
# 按节点入站绑定另行放行代理协议端口
sudo ufw enable
```

### 3. TLS 配置

#### HTTP API TLS

Lanpath Panel Hub 的 HTTP API 默认不启用 TLS。推荐使用反向代理（Nginx/Caddy）提供 TLS 终止：

```bash
# Caddy（自动证书）
caddy reverse-proxy --from panel.example.com --to 127.0.0.1:8081

# Certbot + Nginx
sudo certbot --nginx -d panel.example.com -d grpc.example.com
```

#### gRPC TLS

Hub 支持原生 gRPC TLS，通过启动参数配置：

```bash
lanpath-panel-hub \
  --grpc-tls-cert /path/to/server.crt \
  --grpc-tls-key /path/to/server.key
```

Agent 连接 TLS Hub：

```bash
lanpath-panel-agent \
  --hub-url https://panel.example.com:50052 \
  --tls-ca /path/to/ca.crt \
  --tls-domain panel.example.com
```

或通过环境变量：

```bash
PROXYPANEL_GRPC_TLS_CERT=/path/to/server.crt
PROXYPANEL_GRPC_TLS_KEY=/path/to/server.key
```

### 4. Agent Token 轮换

```bash
# 生成新 Token
cargo run --bin lanpath-panel -- agent-token --node-name "tokyo-01"

# 在 Hub 数据库中更新 Token（通过 API 或直接 SQL）
# 重启 Agent 使用新 Token
sudo systemctl restart proxypanel-agent
```

---

## 监控与日志

### 使用 Prometheus + Grafana

Hub 内置 Prometheus metrics 端点，无需额外配置：

```bash
# 抓取配置
scrape_configs:
  - job_name: 'proxypanel-hub'
    static_configs:
      - targets: ['localhost:8081']
    metrics_path: '/metrics'
```

访问 `http://localhost:8081/metrics` 查看所有可用指标。

### 关键指标

| 指标 | 类型 | 说明 |
|------|------|------|
| `proxypanel_http_requests_total` | Counter | HTTP 请求总数（按 method, path, status） |
| `proxypanel_agent_connections_total` | Counter | Agent 连接事件总数 |
| `proxypanel_grpc_messages_total` | Counter | gRPC 消息总数（按 type） |
| `proxypanel_active_agents` | Gauge | 当前活跃 Agent 数量 |
| `proxypanel_active_clients` | Gauge | 当前活跃客户端数量 |
| `proxypanel_active_nodes` | Gauge | 当前活跃节点数量 |

### 日志收集

```bash
# 使用 journald 收集
sudo journalctl -u proxypanel-hub -u proxypanel-agent --since "1 hour ago"

# 或使用 Vector / Fluentd 转发到 Loki / ELK
```

### 告警规则示例

```yaml
# Prometheus rules
groups:
  - name: proxypanel
    rules:
      - alert: AgentDisconnected
        expr: proxypanel_agents_connected < expected_agents
        for: 5m
        annotations:
          summary: "Agent 断开连接"

      - alert: HighTrafficUsage
        expr: rate(proxypanel_traffic_bytes_total[1h]) > threshold
        for: 10m
        annotations:
          summary: "流量使用异常"
```

---

## 备份与恢复

### 数据库备份

```bash
# 自动备份脚本
#!/bin/bash
BACKUP_DIR="/backup/proxypanel"
DATE=$(date +%Y%m%d_%H%M%S)
mkdir -p "$BACKUP_DIR"

pg_dump -h localhost -U proxypanel proxypanel | gzip > "$BACKUP_DIR/proxypanel_$DATE.sql.gz"

# 保留最近 7 天
find "$BACKUP_DIR" -name "proxypanel_*.sql.gz" -mtime +7 -delete
```

### 配置文件备份

```bash
tar czf /backup/proxypanel/config_$(date +%Y%m%d).tar.gz /opt/lanpath-panel/config/
```

### 恢复

```bash
# 恢复数据库
gunzip < proxypanel_20240115_120000.sql.gz | psql -h localhost -U proxypanel proxypanel

# 恢复配置
tar xzf config_20240115.tar.gz -C /
```

---

## 升级指南

### 手动升级

推荐使用 CLI 升级：

```bash
sudo lanpath-panel upgrade hub
sudo lanpath-panel upgrade agent
sudo lanpath-panel upgrade cli
```

CLI 会自动处理下载、校验、备份、替换、重启与失败时的恢复尝试（尽力回滚，不保证必然成功；备份仅保留最新一份）。备份文件保存在 `/opt/lanpath-panel/backup/`。

如需手动升级：

```bash
# 1. 下载新版本
# 从 GitHub Release 下载对应 tar.gz

# 2. 备份旧版本
sudo cp /usr/local/bin/lanpath-panel-hub /opt/lanpath-panel/backup/lanpath-panel-hub.$(date +%Y%m%d%H%M%S).bak

# 3. 替换二进制
sudo tar -xzf lanpath-panel-hub-linux-x86_64.tar.gz -C /usr/local/bin/

# 4. 运行数据库迁移（Hub 升级时）
sudo lanpath-panel init-db --database-url "..."

# 5. 重启服务
sudo systemctl restart lanpath-panel-hub
sudo systemctl restart lanpath-panel-agent

# 6. 验证
sudo systemctl status lanpath-panel-hub
```

### 面板更新中心（可选）

Web 面板 `/system` 页与 `GET/POST /api/v1/system/update*` 接口提供 Hub 自更新
检测与触发。要点：

- **检测始终可用**：无论是否授权，面板都显示当前版本、最新稳定 Release 与
  `manual_command`（等价手动命令），可直接复制到 Hub 服务器以 root 执行。
- **面板触发默认关闭**：`maintenance_enabled=false`（环境变量
  `PROXYPANEL_MAINTENANCE_ENABLED`）。未启用时 POST 返回 `403 maintenance_disabled`。
- **执行者是 CLI，不是 Hub**：Hub 以 `proxypanel` 用户运行，面板触发时通过受限
  sudo 规则以 root 启动 transient unit `lanpath-panel-hub-update` 执行
  `lanpath-panel upgrade hub --version <tag> --repo <repo> --status-file <path>`。
  独立 unit 保证 Hub 服务停止/重启不会杀死进行中的更新；`--collect` 在 unit
  退出后回收。升级进度经状态文件（默认 `data/hub-update.json`）轮询，`running`
  超过 30 分钟标记 `stale`，需人工核验。

授权安装（**可选的管理员动作**，一键安装脚本不会自动安装）：

```bash
# 1. 受限 sudo 规则（/etc/sudoers.d 权限 0440，内容见 deploy/lanpath-panel-maintenance.sudoers）
sudo install -o root -g root -m 0440 deploy/lanpath-panel-maintenance.sudoers \
  /etc/sudoers.d/lanpath-panel-maintenance
sudo visudo -cf /etc/sudoers.d/lanpath-panel-maintenance

# 2. systemd drop-in（仅放宽 NoNewPrivileges，见 deploy/lanpath-panel-hub-maintenance.conf）
sudo install -o root -g root -m 0644 deploy/lanpath-panel-hub-maintenance.conf \
  /etc/systemd/system/lanpath-panel-hub.service.d/10-maintenance.conf
sudo systemctl daemon-reload
sudo systemctl restart lanpath-panel-hub

# 3. 开启维护开关（/etc/lanpath-panel/hub.env 或 hub.toml）
PROXYPANEL_MAINTENANCE_ENABLED=true
```

安全说明：

- **NoNewPrivileges 放宽风险**：基础 unit 的 `NoNewPrivileges=true` 会阻止 Hub
  进程 sudo 提权；drop-in 将其设为 `false` 后，拿到 Hub API（`system:write` scope）
  即可触发 Hub 自身的 root 升级。这是有意的权限边界收缩，只在受信管理网络中启用。
- **只允许固定参数形状**：sudoers 条目逐参数匹配，unit 名
  （`lanpath-panel-hub-update`）、CLI 路径与 `--status-file` 路径不可变，仅
  `--version` / `--repo` 的值可变（`*` 通配）；多余参数或其他子命令会被 sudo 拒绝。
  Hub 配置中的 `maintenance_cli_path` / `maintenance_status_file` 等必须与 sudoers
  一致，否则触发时 sudo 拒绝执行（状态文件会记录失败）。
- **边界真实存在**：面板触发不能替代 root——未安装上述授权时面板只能给手动
  命令。
- **本功能只管 Hub**：Agent 组件的升级仍需在各节点本地以 root 执行
  `sudo lanpath-panel upgrade agent`，可以在节点维护中查看在线 Agent 版本、检测更新并复制升级命令。节点维护也支持下发 sing-box 停止命令，或应用当前配置并启动或重启；执行结果以节点上报的核心状态为准。Agent 服务自身使用本机 systemd 控制。

---

## CI/CD 产物说明

项目通过 GitHub Actions 自动化构建与发布：

### CI Workflow (`.github/workflows/panel-ci.yaml`)

| Job | 触发条件 | 说明 |
|-----|----------|------|
| `rust` | push 到 `main`/`master`、任意 PR 中相关 Rust 路径变更 | 在项目 Nix 中执行 `cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` |
| `web` | 同上，相关 Web 路径变更 | 在项目 Nix 中执行 `bun run --filter lanpath-panel-web verify`（构建 + Linter + 格式检查） |

### Release Workflow (`.github/workflows/panel-release.yaml`)

| Job | 触发条件 | 说明 |
|-----|----------|------|
| `web` | push `panel/v*` 标签、手动触发 | 构建前端产物并上传 artifact |
| `build` | `web` 完成后 | 在 `ubuntu-22.04` (x86_64) 与 `ubuntu-24.04-arm` (aarch64) 上交叉编译 Release 二进制 |
| `release` | `build` 完成后 | 收集 tar.gz、生成 `SHA256SUMS`、创建 GitHub Release（自动识别 prerelease） |


### 产物命名

| 产物 | 文件名 |
|------|--------|
| CLI 二进制包 (x86_64) | `lanpath-panel-cli-linux-x86_64.tar.gz`（根层级单个文件 `lanpath-panel`） |
| CLI 二进制包 (aarch64) | `lanpath-panel-cli-linux-aarch64.tar.gz` |
| Hub 二进制包 (x86_64) | `lanpath-panel-hub-linux-x86_64.tar.gz`（含 `lanpath-panel-hub`、`lanpath-panel`、前端 `dist/**`） |
| Hub 二进制包 (aarch64) | `lanpath-panel-hub-linux-aarch64.tar.gz` |
| Agent 二进制包 | `lanpath-panel-agent-linux-{x86_64,aarch64}.tar.gz`（根层级单个文件 `lanpath-panel-agent`） |
| 校验文件 | `SHA256SUMS` |

---

## 故障排查

### Hub 无法启动

```bash
# 检查数据库连接
lanpath-panel diagnose --database-url "..."

# 检查端口占用
sudo ss -tlnp | grep -E '8080|8081|50052'

# 查看详细日志
sudo lanpath-panel logs hub --lines 100
# 或
sudo journalctl -u lanpath-panel-hub -n 100 --no-pager
```

### Agent 无法连接 Hub

```bash
# 测试网络连通性
curl -v http://HUB_IP:50052

# 检查 Token
cat /etc/lanpath-panel/agent.env

# 查看 Agent 日志
sudo lanpath-panel logs agent --lines 50 --follow

# 在 Hub 侧检查 Agent 是否被接受
sudo lanpath-panel logs hub --lines 50 | grep -i agent
```

### 数据库连接问题

```bash
# 测试 PostgreSQL
psql -h localhost -U proxypanel -d proxypanel -c "SELECT 1"

# 检查连接数
psql -c "SELECT count(*) FROM pg_stat_activity;"

# 重启 PostgreSQL
sudo systemctl restart postgresql
```

### 性能问题

```bash
# 检查 Hub CPU / 内存
top -p $(pgrep lanpath-panel-hub)

# 检查数据库慢查询
psql -c "SELECT query, calls, mean_time FROM pg_stat_statements ORDER BY mean_time DESC LIMIT 10;"

# 检查 gRPC 连接数
sudo ss -tn | grep 50052 | wc -l
```

---

## 参考

- [systemd 服务文档](https://www.freedesktop.org/software/systemd/man/systemd.service.html)
- [PostgreSQL 高可用](https://www.postgresql.org/docs/current/high-availability.html)
- [Caddy 文档](https://caddyserver.com/docs/)
- [Nginx gRPC 代理](https://www.nginx.com/blog/nginx-1-13-10-grpc/)
