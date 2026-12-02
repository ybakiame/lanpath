mod traffic;
use traffic::handle_traffic;

use chrono::Timelike;
use lanpath_panel_db::entities::{
    agent_log, client, client_online_session, node, node_binding, node_user_usage_record,
    protocol_config, traffic_record,
};
use lanpath_panel_proto::{
    AgentMessage, CoreStatusReport, Heartbeat, HostMetrics, HubMessage, OnlineUsersReport,
    TrafficReport, hub_agent_server::HubAgent,
};
// RegisterRequest 仅被 cfg(test) 的 test_handle_register 使用。
#[cfg(test)]
use lanpath_panel_proto::RegisterRequest;
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, Set};
use std::sync::Arc;
use std::{collections::HashSet, net::IpAddr, pin::Pin};
use tokio::sync::mpsc;
use tokio_stream::{Stream, StreamExt};
use tonic::{Request, Response, Status, Streaming};
use uuid::Uuid;

use crate::state::AppState;

mod logs;
mod online;
use online::handle_online_users;
mod register;
use logs::handle_logs;

use register::handle_register;

/// Use the address appended by a trusted reverse proxy. Earlier entries
/// can come from the caller, so only the last hop is eligible.
fn agent_peer_ip<T>(request: &Request<T>, trusted: Option<&HashSet<IpAddr>>) -> Option<IpAddr> {
    let peer = request.remote_addr()?.ip();
    if !trusted.is_some_and(|ips| ips.contains(&peer)) {
        return Some(peer);
    }
    let forwarded = request
        .metadata()
        .get_all("x-forwarded-for")
        .iter()
        .last()
        .and_then(|value| value.to_str().ok())
        .and_then(|chain| chain.rsplit(',').next())
        .and_then(|ip| ip.trim().parse::<IpAddr>().ok())
        .filter(|ip| !ip.is_loopback() && !ip.is_unspecified());
    forwarded.or(Some(peer))
}

#[cfg(test)]
#[test]
fn agent_peer_uses_only_address_appended_by_trusted_proxy() {
    use tonic::transport::server::TcpConnectInfo;

    let mut request = Request::new(());
    let peer = "127.0.0.1:8080".parse::<std::net::SocketAddr>().unwrap();
    request.extensions_mut().insert(TcpConnectInfo {
        local_addr: None,
        remote_addr: Some(peer),
    });
    request.metadata_mut().append(
        "x-forwarded-for",
        "192.0.2.10, 198.51.100.20".parse().unwrap(),
    );
    assert_eq!(agent_peer_ip(&request, None), Some(peer.ip()));
    let trusted = HashSet::from([peer.ip()]);
    assert_eq!(
        agent_peer_ip(&request, Some(&trusted)),
        Some("198.51.100.20".parse().unwrap())
    );
    request
        .metadata_mut()
        .append("x-forwarded-for", "invalid".parse().unwrap());
    assert_eq!(agent_peer_ip(&request, Some(&trusted)), Some(peer.ip()));
}

/// gRPC service implementation for Hub-Agent communication.
pub struct HubAgentService {
    state: Arc<AppState>,
}

impl HubAgentService {
    pub fn new(state: Arc<AppState>) -> Self {
        Self { state }
    }

    #[cfg(test)]
    // 返回 Box<Status> 而非 Status：test helper 是 inherent fn（不同于 trait impl
    // 方法），clippy result_large_err 会检查其签名；Box 经 From<T> for Box<T>
    // 对内部 map_err(Status)? 保持透明。
    pub async fn test_handle_register(
        &self,
        req: RegisterRequest,
        hub_tx: mpsc::Sender<HubMessage>,
        remote_addr: Option<String>,
    ) -> Result<Uuid, Box<Status>> {
        handle_register(&self.state, req, &hub_tx, remote_addr).await
    }

    #[cfg(test)]
    pub async fn test_handle_traffic(
        &self,
        agent_id: Uuid,
        traffic: TrafficReport,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        handle_traffic(&self.state, agent_id, traffic).await
    }

    #[cfg(test)]
    pub async fn test_handle_online_users(
        &self,
        agent_id: Uuid,
        report: OnlineUsersReport,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        handle_online_users(&self.state, agent_id, report).await
    }
}

#[tonic::async_trait]
impl HubAgent for HubAgentService {
    type StreamStream = Pin<Box<dyn Stream<Item = Result<HubMessage, Status>> + Send + 'static>>;

    async fn stream(
        &self,
        request: Request<Streaming<AgentMessage>>,
    ) -> Result<Response<Self::StreamStream>, Status> {
        let remote_addr = agent_peer_ip(&request, self.state.config.trusted_proxy_ips.as_ref())
            .map(|ip| ip.to_string());
        let mut inbound = request.into_inner();
        let state = self.state.clone();

        // (tx, rx) for sending messages from Hub to Agent
        let (tx, mut rx) = mpsc::channel::<HubMessage>(128);
        let (_registered_tx, _registered_rx) = tokio::sync::oneshot::channel::<Uuid>();

        // Spawn a task to handle inbound messages from this Agent
        let _inbound_handle = tokio::spawn(async move {
            let mut registered_id: Option<Uuid> = None;

            while let Some(msg_result) = inbound.next().await {
                match msg_result {
                    Ok(msg) => {
                        if let Err(e) = handle_agent_message(
                            &state,
                            msg,
                            &mut registered_id,
                            &tx,
                            remote_addr.clone(),
                        )
                        .await
                        {
                            tracing::warn!("error handling agent message: {}", e);
                        }
                    }
                    Err(e) => {
                        tracing::warn!("agent stream error: {}", e);
                        break;
                    }
                }
            }

            // Cleanup on disconnect
            if let Some(id) = registered_id {
                state.unregister_agent(id).await;
                if let Err(e) = update_node_offline(&state.db, id).await {
                    tracing::warn!("failed to mark node offline: {}", e);
                }
                if let Err(e) = clear_node_online_sessions(&state.db, id).await {
                    tracing::warn!("failed to clear online sessions: {}", e);
                }
            }
        });

        // The outbound stream sends messages from rx (Hub -> Agent)
        let outbound_stream = async_stream::try_stream! {
            while let Some(msg) = rx.recv().await {
                yield msg;
            }
        };

        Ok(Response::new(
            Box::pin(outbound_stream) as Self::StreamStream
        ))
    }
}

async fn handle_agent_message(
    state: &AppState,
    msg: AgentMessage,
    registered_id: &mut Option<Uuid>,
    hub_tx: &mpsc::Sender<HubMessage>,
    remote_addr: Option<String>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    use lanpath_panel_proto::agent_message::Payload;

    match msg.payload {
        Some(Payload::Register(req)) => {
            let agent_id = handle_register(state, req, hub_tx, remote_addr)
                .await
                .map_err(|e| *e)?;
            *registered_id = Some(agent_id);
        }
        Some(Payload::Heartbeat(hb)) => {
            if let Some(id) = registered_id {
                handle_heartbeat(state, *id, hb).await?;
            }
        }
        Some(Payload::Traffic(traffic)) => {
            if let Some(id) = registered_id {
                handle_traffic(state, *id, traffic).await?;
            }
        }
        Some(Payload::Metrics(metrics)) => {
            if let Some(id) = registered_id {
                handle_metrics(state, *id, metrics).await?;
            }
        }
        Some(Payload::Logs(logs)) => {
            if let Some(id) = registered_id {
                handle_logs(state, *id, logs).await?;
            }
        }
        Some(Payload::OnlineUsers(report)) => {
            if let Some(id) = registered_id {
                handle_online_users(state, *id, report).await?;
            }
        }
        Some(Payload::CoreStatus(status)) => {
            if let Some(id) = registered_id {
                handle_core_status(state, *id, status).await?;
            }
        }
        Some(Payload::CertStatus(report)) => {
            crate::routes::certificates::apply_cert_status(state, report).await?;
        }
        Some(Payload::CoreBinaries(list)) => {
            if let Some(id) = registered_id {
                let waiter = state.binary_waiters.write().await.remove(id);
                if let Some(tx) = waiter {
                    let _ = tx.send(list);
                }
            }
        }
        None => {}
    }

    Ok(())
}

async fn handle_heartbeat(
    state: &AppState,
    agent_id: Uuid,
    hb: Heartbeat,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing::debug!("heartbeat from {} at {}", agent_id, hb.timestamp);

    let node = node::Entity::find_by_id(agent_id).one(&state.db).await?;
    if let Some(node) = node {
        let mut active: node::ActiveModel = node.into();
        active.last_seen_at = Set(Some(chrono::Utc::now().into()));
        active.update(&state.db).await?;
    }

    Ok(())
}

/// Resolve every reported user identifier (client UUID or email) with at
/// most one email lookup query instead of one query per user.
async fn resolve_client_ids(
    db: &sea_orm::DatabaseConnection,
    raws: &[String],
) -> std::collections::HashMap<String, Uuid> {
    let mut resolved = std::collections::HashMap::with_capacity(raws.len());
    let mut emails: Vec<String> = Vec::new();
    for raw in raws {
        if let Ok(id) = Uuid::parse_str(raw) {
            resolved.insert(raw.clone(), id);
        } else {
            emails.push(raw.clone());
        }
    }
    if !emails.is_empty() {
        match client::Entity::find()
            .filter(client::Column::Email.is_in(emails))
            .all(db)
            .await
        {
            Ok(clients) => {
                for c in clients {
                    if let Some(email) = c.email {
                        resolved.insert(email, c.id);
                    }
                }
            }
            Err(e) => tracing::warn!("failed to batch-resolve client emails: {}", e),
        }
    }
    resolved
}

async fn handle_metrics(
    state: &AppState,
    agent_id: Uuid,
    metrics: HostMetrics,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    use lanpath_panel_db::entities::host_metric;

    let active = host_metric::ActiveModel {
        id: Set(Uuid::new_v4()),
        node_id: Set(agent_id),
        timestamp: Set(chrono::DateTime::from_timestamp(metrics.timestamp, 0)
            .unwrap_or_else(chrono::Utc::now)
            .into()),
        cpu_percent: Set(metrics.cpu_percent),
        mem_used: Set(metrics.mem_used as i64),
        mem_total: Set(metrics.mem_total as i64),
        disk_used: Set(metrics.disk_used as i64),
        disk_total: Set(metrics.disk_total as i64),
        net_rx: Set(metrics.net.iter().map(|n| n.rx_bytes as i64).sum()),
        net_tx: Set(metrics.net.iter().map(|n| n.tx_bytes as i64).sum()),
        load_avg1: Set(metrics.load_avg_1),
        load_avg5: Set(metrics.load_avg_5),
        load_avg15: Set(metrics.load_avg_15),
    };
    active.insert(&state.db).await?;

    Ok(())
}

async fn handle_core_status(
    state: &AppState,
    agent_id: Uuid,
    status: CoreStatusReport,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing::debug!("agent {} core status: {:?}", agent_id, status);

    let message = if status.running {
        format!(
            "core {} v{} running, uptime {}s",
            status.core_type, status.version, status.uptime_sec
        )
    } else if status.last_error.is_empty() {
        format!(
            "core {} v{} not running (no error captured)",
            status.core_type, status.version
        )
    } else {
        format!(
            "core {} v{} stopped, last error: {}",
            status.core_type, status.version, status.last_error
        )
    };

    let active = agent_log::ActiveModel {
        id: Set(Uuid::new_v4()),
        node_id: Set(agent_id),
        level: Set(if status.running {
            "info".to_string()
        } else if status.last_error.is_empty() {
            "warning".to_string()
        } else {
            "error".to_string()
        }),
        target: Set(format!("core-{}", status.core_type)),
        message: Set(lanpath_panel_common::logging::sanitize_log_text(&message)),
        fields: Set(Some(serde_json::json!({
            "core_type": status.core_type,
            "version": status.version,
            "running": status.running,
            "uptime_sec": status.uptime_sec,
            "active_inbounds": status.active_inbounds,
            "last_error": status.last_error,
        }))),
        created_at: Set(chrono::Utc::now().into()),
    };
    if let Err(e) = active.insert(&state.db).await {
        tracing::warn!("failed to insert core status log: {}", e);
    }

    Ok(())
}

async fn update_node_offline(
    db: &sea_orm::DatabaseConnection,
    agent_id: Uuid,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let node = node::Entity::find_by_id(agent_id).one(db).await?;
    if let Some(node) = node {
        let mut active: node::ActiveModel = node.into();
        active.status = Set("offline".to_string());
        active.updated_at = Set(chrono::Utc::now().into());
        active.update(db).await?;
    }
    Ok(())
}

/// Delete all online sessions of a node whose agent disconnected.
async fn clear_node_online_sessions(
    db: &sea_orm::DatabaseConnection,
    agent_id: Uuid,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let res = client_online_session::Entity::delete_many()
        .filter(client_online_session::Column::NodeId.eq(agent_id))
        .exec(db)
        .await?;
    if res.rows_affected > 0 {
        tracing::debug!(
            "cleared {} online sessions for node {}",
            res.rows_affected,
            agent_id
        );
    }
    Ok(())
}
