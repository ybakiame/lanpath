//! Traffic, metrics and log reporter to Hub.
//!
//! Collects traffic statistics from running proxy cores and sends periodic
//! reports to the Hub via the gRPC bidirectional stream.

use lanpath_panel_proto::singbox_daemon::ConnectionEvent;
use lanpath_panel_proto::{AgentMessage, InboundTraffic, TrafficReport, UserTraffic};
use std::collections::HashMap;
use std::sync::OnceLock;
use tokio::sync::mpsc;

/// Start a periodic traffic reporter task.
///
/// Fetches traffic stats from the sing-box API every `interval_secs` seconds
/// and sends a `TrafficReport` message to the Hub via the provided channel.
pub fn spawn_traffic_reporter(
    outbound: mpsc::Sender<AgentMessage>,
    interval_secs: u64,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(interval_secs));

        loop {
            ticker.tick().await;

            let report = collect_traffic_report().await;
            let msg = AgentMessage {
                payload: Some(lanpath_panel_proto::agent_message::Payload::Traffic(report)),
            };

            if outbound.send(msg).await.is_err() {
                tracing::debug!("traffic reporter: channel closed, stopping");
                break;
            }
        }
    })
}

/// Collect traffic statistics from all available cores.
async fn collect_traffic_report() -> TrafficReport {
    let mut inbounds = Vec::new();
    let mut users = Vec::new();

    // Collect from sing-box
    match collect_singbox_traffic().await {
        Ok((inbound_entries, user_entries)) => {
            inbounds.extend(inbound_entries);
            users.extend(user_entries);
        }
        Err(e) => {
            tracing::trace!("sing-box traffic collection failed: {}", e);
        }
    }

    TrafficReport {
        timestamp: chrono::Utc::now().timestamp(),
        inbounds,
        users,
    }
}

/// Collect traffic stats from sing-box.
///
/// Tries the sing-box 1.14.0+ gRPC API first and falls back to the legacy
/// HTTP API when gRPC is unavailable.
async fn collect_singbox_traffic()
-> lanpath_panel_common::PanelResult<(Vec<InboundTraffic>, Vec<UserTraffic>)> {
    match collect_singbox_traffic_grpc().await {
        Ok(report) => return Ok(report),
        Err(e) => {
            tracing::debug!(
                "sing-box gRPC traffic collection failed ({}), falling back to HTTP",
                e
            );
        }
    }
    collect_singbox_traffic_http().await
}

/// Process-local sing-box sampling state used to turn the cumulative counters
/// exposed by the gRPC API into per-period deltas.
#[derive(Default)]
struct SingboxTrafficState {
    /// Previous `(uplink_total, downlink_total)` from `SubscribeStatus`.
    prev_total: Option<(i64, i64)>,
    /// Previous connection snapshot: connection id -> (user, uplink_total, downlink_total).
    prev_conns: HashMap<String, (String, i64, i64)>,
}

static SINGBOX_TRAFFIC_STATE: OnceLock<tokio::sync::Mutex<SingboxTrafficState>> = OnceLock::new();

fn singbox_traffic_state() -> &'static tokio::sync::Mutex<SingboxTrafficState> {
    SINGBOX_TRAFFIC_STATE.get_or_init(|| tokio::sync::Mutex::new(SingboxTrafficState::default()))
}

/// Collect traffic stats from the sing-box 1.14.0+ gRPC StartedService.
///
/// Endpoint and secret conventions match `crate::core_api`:
/// `PROXYPANEL_SINGBOX_API_LISTEN` (default `http://127.0.0.1:9090`) and
/// `PROXYPANEL_SINGBOX_API_SECRET` sent as a Bearer token.
async fn collect_singbox_traffic_grpc()
-> lanpath_panel_common::PanelResult<(Vec<InboundTraffic>, Vec<UserTraffic>)> {
    use lanpath_panel_proto::singbox_daemon::{
        SubscribeConnectionsRequest, SubscribeStatusRequest,
        started_service_client::StartedServiceClient,
    };
    use tonic::metadata::MetadataValue;
    use tonic::transport::Channel;

    let endpoint = std::env::var("PROXYPANEL_SINGBOX_API_LISTEN")
        .unwrap_or_else(|_| "http://127.0.0.1:9090".to_string());
    let endpoint = if endpoint.starts_with("http://") || endpoint.starts_with("https://") {
        endpoint
    } else {
        format!("http://{}", endpoint)
    };

    let channel = Channel::from_shared(endpoint)
        .map_err(|e| {
            lanpath_panel_common::PanelError::Core(format!("invalid sing-box gRPC endpoint: {}", e))
        })?
        .connect()
        .await
        .map_err(|e| {
            lanpath_panel_common::PanelError::Core(format!("sing-box gRPC connect failed: {}", e))
        })?;

    let mut client = StartedServiceClient::new(channel);

    let secret = std::env::var("PROXYPANEL_SINGBOX_API_SECRET").unwrap_or_default();
    let auth = if secret.is_empty() {
        None
    } else {
        Some(
            MetadataValue::try_from(format!("Bearer {}", secret)).map_err(|e| {
                lanpath_panel_common::PanelError::Core(format!("invalid api secret: {}", e))
            })?,
        )
    };

    // Kernel-wide cumulative counters come from the first Status message.
    let mut status_req = tonic::Request::new(SubscribeStatusRequest { interval: 0 });
    if let Some(token) = auth.clone() {
        status_req.metadata_mut().insert("authorization", token);
    }
    let mut status_stream = client
        .subscribe_status(status_req)
        .await
        .map_err(|e| {
            lanpath_panel_common::PanelError::Core(format!("subscribe_status failed: {}", e))
        })?
        .into_inner();
    let status = status_stream
        .message()
        .await
        .map_err(|e| {
            lanpath_panel_common::PanelError::Core(format!("sing-box status stream error: {}", e))
        })?
        .ok_or_else(|| {
            lanpath_panel_common::PanelError::Core("sing-box status stream closed".into())
        })?;

    // The first ConnectionEvents message is a full snapshot of live connections.
    let mut conn_req = tonic::Request::new(SubscribeConnectionsRequest { interval: 0 });
    if let Some(token) = auth {
        conn_req.metadata_mut().insert("authorization", token);
    }
    let mut conn_stream = client
        .subscribe_connections(conn_req)
        .await
        .map_err(|e| {
            lanpath_panel_common::PanelError::Core(format!("subscribe_connections failed: {}", e))
        })?
        .into_inner();
    let first = conn_stream
        .message()
        .await
        .map_err(|e| {
            lanpath_panel_common::PanelError::Core(format!(
                "sing-box connection stream error: {}",
                e
            ))
        })?
        .ok_or_else(|| {
            lanpath_panel_common::PanelError::Core("sing-box connection stream closed".into())
        })?;

    let snapshot = connection_snapshot(&first.events);

    let mut state = singbox_traffic_state().lock().await;
    let cur_total = (status.uplink_total, status.downlink_total);
    let (upload, download) = total_delta(state.prev_total, cur_total);
    state.prev_total = Some(cur_total);
    let per_user = user_deltas(&state.prev_conns, &snapshot);
    state.prev_conns = snapshot;

    let mut inbounds = Vec::new();
    if upload > 0 || download > 0 {
        inbounds.push(InboundTraffic {
            tag: "sing-box".to_string(),
            upload_bytes: upload,
            download_bytes: download,
        });
    }

    let users = per_user
        .into_iter()
        .map(|(user, (upload_bytes, download_bytes))| UserTraffic {
            client_id: user.clone(),
            email: user,
            upload_bytes,
            download_bytes,
        })
        .collect();

    Ok((inbounds, users))
}

/// Delta between the previous and current kernel-wide totals.
///
/// The first sample counts the full cumulative value, mirroring the
/// `reset = true` first-poll semantics. Counter regressions (e.g. after a
/// core restart) are clamped to zero.
fn total_delta(prev: Option<(i64, i64)>, cur: (i64, i64)) -> (i64, i64) {
    match prev {
        Some((up, down)) => (
            cur.0.saturating_sub(up).max(0),
            cur.1.saturating_sub(down).max(0),
        ),
        None => cur,
    }
}

/// Build a `conn.id -> (user, uplink_total, downlink_total)` snapshot from connection events.
///
/// Closed connections, events without a connection payload and connections
/// without a user are skipped: none of them can be attributed to a client.
fn connection_snapshot(events: &[ConnectionEvent]) -> HashMap<String, (String, i64, i64)> {
    let mut snapshot = HashMap::with_capacity(events.len());
    for event in events {
        if event.r#type == 2 {
            // CONNECTION_EVENT_CLOSED
            continue;
        }
        let Some(conn) = &event.connection else {
            continue;
        };
        if conn.user.is_empty() {
            continue;
        }
        snapshot.insert(
            conn.id.clone(),
            // sing-box populates the cumulative per-connection counters in
            // `uplink_total`/`downlink_total`; `uplink`/`downlink` stay zero
            // in snapshot events.
            (conn.user.clone(), conn.uplink_total, conn.downlink_total),
        );
    }
    snapshot
}

/// Aggregate per-user traffic deltas between the previous and current snapshot.
///
/// New connections contribute their full cumulative counters; existing ones
/// contribute the difference (clamped to zero to guard against counter
/// regressions). Connections missing from the current snapshot are dropped:
/// the bytes they transferred since the last sample go uncounted, which is
/// acceptable for periodic sampling.
fn user_deltas(
    prev: &HashMap<String, (String, i64, i64)>,
    snapshot: &HashMap<String, (String, i64, i64)>,
) -> HashMap<String, (i64, i64)> {
    let mut per_user: HashMap<String, (i64, i64)> = HashMap::new();
    for (id, (user, up, down)) in snapshot {
        let (dup, ddown) = match prev.get(id) {
            Some((_, prev_up, prev_down)) => (
                up.saturating_sub(*prev_up).max(0),
                down.saturating_sub(*prev_down).max(0),
            ),
            None => (*up, *down),
        };
        if dup == 0 && ddown == 0 {
            continue;
        }
        let entry = per_user.entry(user.clone()).or_default();
        entry.0 += dup;
        entry.1 += ddown;
    }
    per_user
}

/// Collect traffic stats from the legacy sing-box HTTP API.
async fn collect_singbox_traffic_http()
-> lanpath_panel_common::PanelResult<(Vec<InboundTraffic>, Vec<UserTraffic>)> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .map_err(|e| lanpath_panel_common::PanelError::Core(format!("http client: {}", e)))?;

    let resp = client
        .get(format!("{}/traffic", singbox_http_api_base()))
        .send()
        .await
        .map_err(|e| {
            lanpath_panel_common::PanelError::Core(format!("sing-box traffic API: {}", e))
        })?;

    if !resp.status().is_success() {
        return Err(lanpath_panel_common::PanelError::Core(format!(
            "sing-box traffic API status {}",
            resp.status()
        )));
    }

    let body: serde_json::Value = resp.json().await.map_err(|e| {
        lanpath_panel_common::PanelError::Core(format!("sing-box traffic parse: {}", e))
    })?;

    let mut inbounds = Vec::new();
    let mut users = Vec::new();

    // Parse inbound-level traffic
    if let Some(inbounds_obj) = body.get("inbounds").and_then(|v| v.as_object()) {
        for (tag, data) in inbounds_obj {
            let upload = data.get("upload").and_then(|v| v.as_i64()).unwrap_or(0);
            let download = data.get("download").and_then(|v| v.as_i64()).unwrap_or(0);
            if upload > 0 || download > 0 {
                inbounds.push(InboundTraffic {
                    tag: tag.clone(),
                    upload_bytes: upload,
                    download_bytes: download,
                });
            }
        }
    }

    // Parse user-level traffic
    if let Some(users_arr) = body.get("users").and_then(|v| v.as_array()) {
        for user in users_arr {
            let client_id = user
                .get("uuid")
                .or_else(|| user.get("email"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let email = user
                .get("email")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let upload = user.get("upload").and_then(|v| v.as_i64()).unwrap_or(0);
            let download = user.get("download").and_then(|v| v.as_i64()).unwrap_or(0);
            if !client_id.is_empty() && (upload > 0 || download > 0) {
                users.push(UserTraffic {
                    client_id,
                    email,
                    upload_bytes: upload,
                    download_bytes: download,
                });
            }
        }
    }

    Ok((inbounds, users))
}

/// Base URL of the sing-box API listener (`PROXYPANEL_SINGBOX_API_LISTEN`,
/// default `127.0.0.1:9090`), scheme added when missing.
///
/// Must match the listen address written into the sing-box config by the Hub.
fn singbox_http_api_base() -> String {
    let listen = std::env::var("PROXYPANEL_SINGBOX_API_LISTEN")
        .unwrap_or_else(|_| "127.0.0.1:9090".to_string());
    let listen = listen
        .trim_start_matches("http://")
        .trim_start_matches("https://");
    format!("http://{}", listen)
}

#[cfg(test)]
#[path = "reporter_tests.rs"]
mod tests;
