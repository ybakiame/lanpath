//! 移动端运行时流量追踪与 SQLite 统计（`<data_root>/runtime/db/stats.db`）：
//! 对齐桌面端 `CoreRuntime::start_tracker` 与 `TrafficSnapshot`，支撑概览实时速率曲线、
//! 今日代理/直连比例环形图、近 7 日柱状图与连接页活跃/已关闭明细。

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use lanpath_client::{
    ConnRecordRow, ConnectionTrackerHandle, ConnectionView, DailyTotalRow, RecordsQuery,
    StatsStore, TodaySummary, clash_get_connections, start_connection_tracker,
};
use lanpath_common::LanpathResult;
use tokio::sync::Mutex;

use crate::storage::load_config;

/// 概览速率曲线滚动窗口采样点数（约 30 个采样点）。
pub const TRAFFIC_HISTORY_LEN: usize = 30;

/// 单点流量速率采样（字节/秒）。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TrafficPoint {
    pub up_bps: f64,
    pub down_bps: f64,
}

/// App 级共享流量与统计快照（供概览可视化与连接页 KPI 复用）。
#[derive(Debug, Clone, PartialEq)]
pub struct TrafficSnapshot {
    pub up_bps: u64,
    pub down_bps: u64,
    pub active_count: usize,
    pub active_upload_total: u64,
    pub active_download_total: u64,
    pub history: Vec<TrafficPoint>,
    pub today: TodaySummary,
    pub recent_days: Vec<DailyTotalRow>,
}

impl Default for TrafficSnapshot {
    fn default() -> Self {
        Self {
            up_bps: 0,
            down_bps: 0,
            active_count: 0,
            active_upload_total: 0,
            active_download_total: 0,
            history: vec![TrafficPoint::default(); TRAFFIC_HISTORY_LEN],
            today: TodaySummary::default(),
            recent_days: Vec::new(),
        }
    }
}

/// 连接页一次拉取的活跃与历史快照。
#[derive(Debug, Clone, Default)]
pub struct ConnectionsSnapshot {
    pub active: Vec<ConnectionView>,
    pub closed: Vec<ConnectionView>,
    pub upload_total: u64,
    pub download_total: u64,
}

#[derive(Default)]
struct TelemetryHub {
    db_root: Option<PathBuf>,
    stats: Option<Arc<StatsStore>>,
    tracker: Option<ConnectionTrackerHandle>,
    tracker_endpoint: Option<(PathBuf, u16, String)>,
    last_sample: Option<(Instant, u64, u64)>,
}

static HUB: OnceLock<Mutex<TelemetryHub>> = OnceLock::new();

fn hub() -> &'static Mutex<TelemetryHub> {
    HUB.get_or_init(|| Mutex::new(TelemetryHub::default()))
}

async fn get_stats_store(root: &Path) -> LanpathResult<Arc<StatsStore>> {
    {
        let guard = hub().lock().await;
        if guard.db_root.as_deref() == Some(root)
            && let Some(store) = guard.stats.as_ref()
        {
            return Ok(Arc::clone(store));
        }
    }
    let db_dir = root.join("runtime/db");
    let opened = Arc::new(StatsStore::open(&db_dir).await?);
    let mut guard = hub().lock().await;
    guard.db_root = Some(root.to_path_buf());
    guard.stats = Some(Arc::clone(&opened));
    Ok(opened)
}

/// VPN 就绪时确保后台连接追踪器已启动，自动向 `runtime/db/stats.db` 记账。
pub async fn ensure_tracker_started(root: &Path) {
    let Ok(cfg) = load_config(root) else {
        return;
    };
    let endpoint = (
        root.to_path_buf(),
        cfg.clash_api_port,
        cfg.clash_api_secret.clone(),
    );
    {
        let guard = hub().lock().await;
        if guard.tracker.is_some() && guard.tracker_endpoint.as_ref() == Some(&endpoint) {
            return;
        }
    }
    let store = get_stats_store(root).await.ok();
    let old = {
        let mut guard = hub().lock().await;
        guard.last_sample = None;
        guard.tracker.take()
    };
    if let Some(prev) = old {
        prev.stop().await;
    }
    let handle = start_connection_tracker(cfg.clash_api_port, cfg.clash_api_secret, store);
    let mut guard = hub().lock().await;
    guard.tracker = Some(handle);
    guard.tracker_endpoint = Some(endpoint);
}

/// VPN 断开或停止时回收后台追踪任务并重置速率采样基线。
pub async fn stop_tracker() {
    let old = {
        let mut guard = hub().lock().await;
        guard.tracker_endpoint = None;
        guard.last_sample = None;
        guard.tracker.take()
    };
    if let Some(handle) = old {
        handle.stop().await;
    }
}

/// 仅从 `stats.db` 加载今日汇总与近 7 日统计（未连接 VPN 时概览仍可展示历史数据）。
pub async fn load_db_stats(root: &Path) -> (TodaySummary, Vec<DailyTotalRow>) {
    let Ok(store) = get_stats_store(root).await else {
        return (TodaySummary::default(), Vec::new());
    };
    let today_str = lanpath_client::today();
    let today = store.today_summary(&today_str).await.unwrap_or_default();
    let recent_days = store.recent_daily_totals(7).await.unwrap_or_default();
    (today, recent_days)
}

/// 采样一次实时流量速率、连接数，并按需刷新 SQLite 今日与 7 日汇总。
pub async fn poll_traffic(
    root: &Path,
    prev: &TrafficSnapshot,
    refresh_db: bool,
) -> TrafficSnapshot {
    ensure_tracker_started(root).await;
    let (active_count, up_total, down_total) = read_active_totals(root).await;

    let now = Instant::now();
    let (up_bps, down_bps) = {
        let mut guard = hub().lock().await;
        let rates = match guard.last_sample {
            Some((prev_at, prev_up, prev_down)) => {
                let dt = now.duration_since(prev_at).as_secs_f64().max(0.25);
                let du = up_total.saturating_sub(prev_up) as f64 / dt;
                let dd = down_total.saturating_sub(prev_down) as f64 / dt;
                (du.round() as u64, dd.round() as u64)
            }
            None => (0, 0),
        };
        guard.last_sample = Some((now, up_total, down_total));
        rates
    };

    let mut history = if prev.history.len() == TRAFFIC_HISTORY_LEN {
        prev.history.clone()
    } else {
        vec![TrafficPoint::default(); TRAFFIC_HISTORY_LEN]
    };
    if !history.is_empty() {
        history.remove(0);
    }
    history.push(TrafficPoint {
        up_bps: up_bps as f64,
        down_bps: down_bps as f64,
    });

    let (today, recent_days) = if refresh_db || prev.recent_days.is_empty() {
        load_db_stats(root).await
    } else {
        (prev.today.clone(), prev.recent_days.clone())
    };

    TrafficSnapshot {
        up_bps,
        down_bps,
        active_count,
        active_upload_total: up_total,
        active_download_total: down_total,
        history,
        today,
        recent_days,
    }
}

/// 读取当前活跃连接与已关闭历史连接（内存环形缓冲优先，空时补充 SQLite 历史记录）。
pub async fn connections_snapshot(root: &Path, vpn_running: bool) -> ConnectionsSnapshot {
    let (active, upload_total, download_total, mut closed) = if vpn_running {
        ensure_tracker_started(root).await;
        let (act, closed_mem) = {
            let guard = hub().lock().await;
            if let Some(handle) = guard.tracker.as_ref() {
                let act = handle.active().await;
                let mut closed = handle.closed().await;
                closed.reverse();
                (Some(act), closed)
            } else {
                (None, Vec::new())
            }
        };
        if let Some(act) = act {
            (
                act.connections,
                act.upload_total,
                act.download_total,
                closed_mem,
            )
        } else if let Ok(cfg) = load_config(root) {
            let conns = clash_get_connections(cfg.clash_api_port, &cfg.clash_api_secret)
                .await
                .unwrap_or_default();
            let up = conns.iter().map(|c| c.upload).sum();
            let down = conns.iter().map(|c| c.download).sum();
            (conns, up, down, Vec::new())
        } else {
            (Vec::new(), 0, 0, Vec::new())
        }
    } else {
        (Vec::new(), 0, 0, Vec::new())
    };

    if closed.is_empty()
        && let Ok(store) = get_stats_store(root).await
        && let Ok(records) = store
            .query_records(&RecordsQuery {
                limit: Some(200),
                ..Default::default()
            })
            .await
    {
        closed = records.into_iter().map(record_to_view).collect();
    }

    ConnectionsSnapshot {
        active,
        closed,
        upload_total,
        download_total,
    }
}

/// 清空本地 `stats.db` 流量统计与关闭连接记录。
pub async fn clear_history(root: &Path) -> LanpathResult<()> {
    let store = get_stats_store(root).await?;
    store.clear().await
}

async fn read_active_totals(root: &Path) -> (usize, u64, u64) {
    let from_tracker = {
        let guard = hub().lock().await;
        if let Some(handle) = guard.tracker.as_ref() {
            Some(handle.active().await)
        } else {
            None
        }
    };
    if let Some(act) = from_tracker {
        return (act.connections.len(), act.upload_total, act.download_total);
    }
    let Ok(cfg) = load_config(root) else {
        return (0, 0, 0);
    };
    let conns = clash_get_connections(cfg.clash_api_port, &cfg.clash_api_secret)
        .await
        .unwrap_or_default();
    let up = conns.iter().map(|c| c.upload).sum();
    let down = conns.iter().map(|c| c.download).sum();
    (conns.len(), up, down)
}

fn record_to_view(row: ConnRecordRow) -> ConnectionView {
    ConnectionView {
        id: format!("rec-{}", row.id),
        host: row.host,
        target: row.target,
        destination_ip: row.destination_ip,
        outbound: row.outbound,
        network: row.network,
        process: String::new(),
        chain: row.chain,
        rule: row.rule,
        rule_payload: row.rule_payload,
        upload: row.upload.max(0) as u64,
        download: row.download.max(0) as u64,
        start: row.started_at.max(0) as u64,
    }
}
