use super::*;

pub(super) fn collect_host_metrics() -> Option<HostMetrics> {
    use sysinfo::{MemoryRefreshKind, Networks, RefreshKind, System};

    let mut sys = System::new_with_specifics(
        RefreshKind::nothing()
            .with_cpu(sysinfo::CpuRefreshKind::everything())
            .with_memory(MemoryRefreshKind::nothing().with_ram()),
    );
    std::thread::sleep(std::time::Duration::from_millis(500));
    sys.refresh_specifics(RefreshKind::nothing().with_cpu(sysinfo::CpuRefreshKind::everything()));

    let cpu_percent = sys.global_cpu_usage();
    let mem_used = sys.used_memory();
    let mem_total = sys.total_memory();

    // Collect disk usage
    let (disk_used, disk_total) = collect_disk_usage();

    // Collect network interfaces
    let networks = Networks::new_with_refreshed_list();
    let net = networks
        .iter()
        .map(|(name, data)| lanpath_panel_proto::NetInterface {
            name: name.clone(),
            rx_bytes: data.total_received(),
            tx_bytes: data.total_transmitted(),
            rx_packets: data.total_packets_received(),
            tx_packets: data.total_packets_transmitted(),
        })
        .collect();

    // Collect load averages (Unix only)
    let (load_avg_1, load_avg_5, load_avg_15) = collect_load_average();

    Some(HostMetrics {
        timestamp: chrono::Utc::now().timestamp(),
        cpu_percent,
        mem_used,
        mem_total,
        disk_used,
        disk_total,
        net,
        load_avg_1,
        load_avg_5,
        load_avg_15,
    })
}

/// Collect disk usage for the root filesystem.
fn collect_disk_usage() -> (u64, u64) {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    match disks.iter().next() {
        Some(disk) => (
            disk.total_space() - disk.available_space(),
            disk.total_space(),
        ),
        None => (0, 0),
    }
}

/// Collect system load averages.
fn collect_load_average() -> (f32, f32, f32) {
    #[cfg(unix)]
    {
        let avg = sysinfo::System::load_average();
        (avg.one as f32, avg.five as f32, avg.fifteen as f32)
    }
    #[cfg(not(unix))]
    {
        (0.0, 0.0, 0.0)
    }
}

/// Collect currently online users from running proxy cores.
/// Returns an empty list if core APIs are unavailable.
pub(super) async fn collect_online_users() -> Vec<OnlineUser> {
    match crate::core_api::query_all_online_users().await {
        Ok(users) => users
            .into_iter()
            .map(|u| OnlineUser {
                client_id: u.client_id,
                email: u.email,
                ip_address: u.ip_address,
                inbound_tag: u.inbound_tag.unwrap_or_default(),
            })
            .collect(),
        Err(e) => {
            tracing::warn!("failed to collect online users: {}", e);
            vec![]
        }
    }
}
