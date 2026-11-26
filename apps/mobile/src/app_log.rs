//! 移动端 Rust `tracing` 应用日志采集：拦截 `lanpath*` 与 `nsh*` 事件，
//! 保留有界内存环形缓冲并追加写入 `<data_root>/logs/app.log`（自动与核心 `libbox.log` 隔离）。

use std::collections::VecDeque;
use std::fmt::{self, Write as _};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, Once, OnceLock};

use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

const RING_CAPACITY: usize = 300;
const MESSAGE_MAX_BYTES: usize = 2048;
const APP_LOG_MAX_BYTES: usize = 512 * 1024;
const TAIL_LINES: usize = 120;

#[derive(Default)]
struct AppLogState {
    data_dir: Option<PathBuf>,
    ring: VecDeque<String>,
}

impl AppLogState {
    fn push_and_persist(&mut self, line: String) {
        if self.ring.len() == RING_CAPACITY {
            self.ring.pop_front();
        }
        self.ring.push_back(line.clone());

        let Some(root) = self.data_dir.as_ref() else {
            return;
        };
        let log_dir = root.join("logs");
        if fs::create_dir_all(&log_dir).is_err() {
            return;
        }
        let log_file = log_dir.join("app.log");
        let oversized = fs::metadata(&log_file)
            .map(|m| m.len() as usize > APP_LOG_MAX_BYTES)
            .unwrap_or(false);
        if oversized {
            let mut snapshot = self.ring.iter().cloned().collect::<Vec<_>>().join("\n");
            if !snapshot.is_empty() {
                snapshot.push('\n');
            }
            let _ = fs::write(&log_file, snapshot);
            return;
        }
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&log_file) {
            let _ = writeln!(file, "{line}");
        }
    }
}

static APP_LOG: OnceLock<Mutex<AppLogState>> = OnceLock::new();
static INSTALL_SUBSCRIBER: Once = Once::new();

fn state() -> &'static Mutex<AppLogState> {
    APP_LOG.get_or_init(|| Mutex::new(AppLogState::default()))
}

#[derive(Default)]
struct AppSubscriber {
    next_span_id: AtomicU64,
}

impl AppSubscriber {
    const fn new() -> Self {
        Self {
            next_span_id: AtomicU64::new(1),
        }
    }
}

impl Subscriber for AppSubscriber {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        matches_app_target(metadata.target())
    }

    fn new_span(&self, _span: &Attributes<'_>) -> Id {
        let id = self.next_span_id.fetch_add(1, Ordering::Relaxed).max(1);
        Id::from_u64(id)
    }

    fn record(&self, _span: &Id, _values: &Record<'_>) {}

    fn record_follows_from(&self, _span: &Id, _follows: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let metadata = event.metadata();
        if !matches_app_target(metadata.target()) {
            return;
        }
        let mut visitor = EventFields::default();
        event.record(&mut visitor);
        let msg = visitor.message.finish();
        if msg.is_empty() {
            return;
        }
        let line = format_log_line(metadata.level().as_str(), metadata.target(), &msg);
        if let Ok(mut guard) = state().lock() {
            guard.push_and_persist(line);
        }
    }

    fn enter(&self, _span: &Id) {}

    fn exit(&self, _span: &Id) {}
}

pub(crate) fn matches_app_target(target: &str) -> bool {
    target == "nsh"
        || target.starts_with("nsh::")
        || target == "lanpath"
        || target.starts_with("lanpath::")
        || target.starts_with("lanpath_")
}

fn format_log_line(level: &str, target: &str, message: &str) -> String {
    format!(
        "[{}] [{level}] {target}: {message}",
        chrono::Local::now().to_rfc3339()
    )
}

#[derive(Default)]
struct LimitedText {
    text: String,
    truncated: bool,
}

impl LimitedText {
    fn finish(mut self) -> String {
        if self.truncated {
            self.text.push_str(" [truncated]");
        }
        self.text
    }
}

impl fmt::Write for LimitedText {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        if self.truncated {
            return Ok(());
        }
        let remaining = MESSAGE_MAX_BYTES.saturating_sub(self.text.len());
        let end = text.floor_char_boundary(text.len().min(remaining));
        self.text.push_str(&text[..end]);
        self.truncated |= end < text.len();
        Ok(())
    }
}

#[derive(Default)]
struct EventFields {
    message: LimitedText,
}

impl EventFields {
    fn begin_field(&mut self, field: &Field) -> bool {
        if self.message.truncated {
            return false;
        }
        if !self.message.text.is_empty() {
            let _ = self.message.write_str(" ");
        }
        if field.name() != "message" {
            let _ = write!(self.message, "{}=", field.name());
        }
        !self.message.truncated
    }
}

impl Visit for EventFields {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if self.begin_field(field) {
            let _ = write!(self.message, "{value:?}");
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if self.begin_field(field) {
            let _ = self.message.write_str(value);
        }
    }
}

/// 初始化移动端应用日志采集：绑定当前数据根并幂等安装全局 `tracing` 订阅者。
pub fn init(root: &Path) {
    let switched_root = if let Ok(mut guard) = state().lock() {
        let switched = guard.data_dir.as_deref() != Some(root);
        if switched {
            guard.ring.clear();
            guard.data_dir = Some(root.to_path_buf());
        }
        let _ = fs::create_dir_all(root.join("logs"));
        switched
    } else {
        false
    };

    INSTALL_SUBSCRIBER.call_once(|| {
        let _ = tracing::subscriber::set_global_default(AppSubscriber::new());
    });

    if switched_root {
        tracing::info!(target: "lanpath::mobile", "Lanpath mobile initialized");
    }
}

/// 读取 `<data_root>/logs/app.log` 最近 120 行；磁盘暂无内容时回退同根内存环形缓冲。
pub fn read_app_log_tail(root: &Path) -> String {
    let path = root.join("logs/app.log");
    if let Ok(content) = fs::read_to_string(path) {
        let lines: Vec<&str> = content.lines().collect();
        if !lines.is_empty() {
            let start = lines.len().saturating_sub(TAIL_LINES);
            return lines[start..].join("\n");
        }
    }
    if let Ok(guard) = state().lock()
        && guard.data_dir.as_deref() == Some(root)
    {
        let start = guard.ring.len().saturating_sub(TAIL_LINES);
        return guard
            .ring
            .iter()
            .skip(start)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_filter_accepts_app_and_rejects_external_noise() {
        assert!(matches_app_target("lanpath::mobile"));
        assert!(matches_app_target("lanpath_client::sub"));
        assert!(matches_app_target("nsh::runtime"));
        assert!(!matches_app_target("reqwest::connect"));
        assert!(!matches_app_target("tokio::runtime"));
    }

    #[test]
    fn local_ring_bounds_entries_and_persists_app_log() {
        let dir = tempfile::tempdir().unwrap();
        let mut local = AppLogState {
            data_dir: Some(dir.path().to_path_buf()),
            ring: VecDeque::new(),
        };
        for i in 0..(RING_CAPACITY + 5) {
            local.push_and_persist(format_log_line(
                "INFO",
                "lanpath::test",
                &format!("evt-{i}"),
            ));
        }
        assert_eq!(local.ring.len(), RING_CAPACITY);
        assert!(local.ring.front().unwrap().contains("evt-5"));
        let disk = fs::read_to_string(dir.path().join("logs/app.log")).unwrap();
        assert!(disk.contains("evt-304"));
        assert!(!dir.path().join("logs/libbox.log").exists());
    }
}
