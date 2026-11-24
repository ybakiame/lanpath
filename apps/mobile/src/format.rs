//! 移动端通用人类可读格式化工具：运行时间（天/时/分/秒）、字节流量与订阅配额。

use chrono::{DateTime, Local, Utc};
use lanpath_client::SubscriptionInfo;

/// 与桌面端对齐的人类可读运行时间格式（天 / 时 / 分 / 秒）。
pub fn format_uptime(total_secs: u64, zh: bool) -> String {
    let days = total_secs / 86_400;
    let hours = (total_secs % 86_400) / 3_600;
    let mins = (total_secs % 3_600) / 60;
    let secs = total_secs % 60;
    let mut parts = Vec::with_capacity(4);
    if days > 0 {
        parts.push(if zh {
            format!("{days} 天")
        } else {
            format!("{days}d")
        });
    }
    if hours > 0 || days > 0 {
        parts.push(if zh {
            format!("{hours} 时")
        } else {
            format!("{hours}h")
        });
    }
    if mins > 0 || hours > 0 || days > 0 {
        parts.push(if zh {
            format!("{mins} 分")
        } else {
            format!("{mins}m")
        });
    }
    parts.push(if zh {
        format!("{secs} 秒")
    } else {
        format!("{secs}s")
    });
    parts.join(" ")
}

/// 格式化字节数为 `B / KB / MB / GB / TB`。
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut idx = 0usize;
    while value >= 1024.0 && idx + 1 < UNITS.len() {
        value /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{bytes} B")
    } else if value >= 100.0 {
        format!("{value:.0} {}", UNITS[idx])
    } else if value >= 10.0 {
        format!("{value:.1} {}", UNITS[idx])
    } else {
        format!("{value:.2} {}", UNITS[idx])
    }
}

/// 格式化速率为 `B/s / KB/s / MB/s / GB/s`。
pub fn format_rate(bps: u64) -> String {
    format!("{}/s", format_bytes(bps))
}

/// 将 `subscription-userinfo` 渲染为简洁的流量与到期摘要。
pub fn format_subscription_userinfo(info: &SubscriptionInfo, zh: bool) -> Option<String> {
    let mut segments = Vec::new();
    let used = info
        .upload
        .unwrap_or(0)
        .saturating_add(info.download.unwrap_or(0));
    match info.total {
        Some(total) if total > 0 => {
            if zh {
                segments.push(format!(
                    "已用 {} / {}",
                    format_bytes(used),
                    format_bytes(total)
                ));
            } else {
                segments.push(format!("{} / {}", format_bytes(used), format_bytes(total)));
            }
        }
        _ if used > 0 => {
            if zh {
                segments.push(format!("已用 {}", format_bytes(used)));
            } else {
                segments.push(format!("Used {}", format_bytes(used)));
            }
        }
        _ => {}
    }
    if let Some(expire) = info.expire
        && expire > 0
        && let Some(dt) = DateTime::<Utc>::from_timestamp(expire as i64, 0)
    {
        let date = dt.with_timezone(&Local).format("%Y-%m-%d").to_string();
        if zh {
            segments.push(format!("到期 {date}"));
        } else {
            segments.push(format!("Exp {date}"));
        }
    }
    if segments.is_empty() {
        None
    } else {
        Some(segments.join(" · "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uptime_formats_days_hours_mins_secs() {
        assert_eq!(format_uptime(45, true), "45 秒");
        assert_eq!(format_uptime(3665, true), "1 时 1 分 5 秒");
        assert_eq!(format_uptime(90_061, false), "1d 1h 1m 1s");
    }

    #[test]
    fn bytes_format_cleanly() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1536), "1.50 KB");
        assert_eq!(format_bytes(25 * 1024 * 1024), "25.0 MB");
        assert_eq!(format_rate(2048), "2.00 KB/s");
    }
}
