//! Core process manager trait, factory and shared helpers.
//!
//! 管理器实现按核心拆分为子模块：[`singbox`]、[`mihomo`]。

mod mihomo;
mod path;
mod singbox;

pub use mihomo::*;
pub use singbox::*;

use lanpath_common::{CoreType, LanpathResult};
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::RwLock;

/// Manages the lifecycle of a proxy core.
#[async_trait::async_trait]
pub trait CoreManager: Send + Sync {
    /// Core type this manager handles.
    fn core_type(&self) -> CoreType;

    /// Start the core with the given configuration.
    async fn start(&self, config: &Value) -> LanpathResult<()>;

    /// Stop the core and finish owned-state cleanup; process managers may force termination.
    async fn stop(&self) -> LanpathResult<()>;

    /// Restart the core with a new configuration.
    async fn restart(&self, config: &Value) -> LanpathResult<()>;

    /// Check if the core is currently running.
    async fn is_running(&self) -> bool;

    /// Reload configuration without restart (if supported by core).
    async fn reload(&self, config: &Value) -> LanpathResult<()>;

    /// Get core version string.
    async fn version(&self) -> LanpathResult<String>;

    /// Uptime in seconds if the core is running.
    async fn uptime_secs(&self) -> LanpathResult<u64>;

    /// Active inbound tags (if queryable).
    async fn active_inbounds(&self) -> LanpathResult<Vec<String>>;

    /// Last recorded error message.
    async fn last_error(&self) -> LanpathResult<String>;

    /// Reap a stale core process left by a previous instance (ADR-0012 D2).
    ///
    /// 在 start 前的端口诊断之前调用，保证「孤儿进程占用端口」场景优先自愈；
    /// 非进程型管理器（如 Android 引擎桥）使用默认空实现。
    fn reap_stale(&self) {}
}

/// Factory for creating CoreManager instances.
pub struct CoreManagerFactory;

impl CoreManagerFactory {
    pub fn create(
        core_type: CoreType,
        binary_path: impl AsRef<Path>,
        config_dir: impl AsRef<Path>,
    ) -> LanpathResult<Box<dyn CoreManager>> {
        match core_type {
            CoreType::SingBox => Ok(Box::new(SingBoxProcessManager::new(
                binary_path,
                config_dir,
            )?)),
            CoreType::Mihomo => Ok(Box::new(MihomoProcessManager::new(
                binary_path,
                config_dir,
            )?)),
        }
    }
}

/// Spawn a task that reads lines from `reader`, strips ANSI escapes, emits
/// structured `tracing` events under `lanpath_core::<core>`, and keeps the
/// last non-empty line in `last_error`.
fn spawn_output_reader<R>(reader: R, last_error: Arc<RwLock<String>>, core_name: &'static str)
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let reader = BufReader::new(reader);
        let mut lines = reader.lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let cleaned = strip_ansi_csi(&line);
            let trimmed = cleaned.trim();
            if !trimmed.is_empty() {
                *last_error.write().await = trimmed.to_string();
                emit_core_line(core_name, parse_core_log_level(trimmed), trimmed);
            }
        }
    });
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CoreLogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

macro_rules! emit_with_target {
    ($target:literal, $level:expr, $line:expr) => {
        match $level {
            CoreLogLevel::Trace => tracing::trace!(target: $target, "{}", $line),
            CoreLogLevel::Debug => tracing::debug!(target: $target, "{}", $line),
            CoreLogLevel::Info => tracing::info!(target: $target, "{}", $line),
            CoreLogLevel::Warn => tracing::warn!(target: $target, "{}", $line),
            CoreLogLevel::Error => tracing::error!(target: $target, "{}", $line),
        }
    };
}

fn emit_core_line(core_name: &'static str, level: CoreLogLevel, line: &str) {
    match core_name {
        "sing-box" => emit_with_target!("lanpath_core::sing-box", level, line),
        "mihomo" => emit_with_target!("lanpath_core::mihomo", level, line),
        _ => emit_with_target!("lanpath_core", level, line),
    }
}

fn strip_ansi_csi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
            continue;
        }
        out.push(ch);
    }
    out
}

fn parse_core_log_level(line: &str) -> CoreLogLevel {
    let lower = line.to_ascii_lowercase();
    if lower.contains("level=fatal")
        || lower.contains("level=panic")
        || lower.contains("level=error")
    {
        return CoreLogLevel::Error;
    }
    if lower.contains("level=warning") || lower.contains("level=warn") {
        return CoreLogLevel::Warn;
    }
    if lower.contains("level=debug") {
        return CoreLogLevel::Debug;
    }
    if lower.contains("level=trace") {
        return CoreLogLevel::Trace;
    }
    if lower.contains("level=info") {
        return CoreLogLevel::Info;
    }
    for token in line.split(|c: char| !c.is_ascii_alphanumeric()) {
        match token {
            "FATAL" | "PANIC" | "ERROR" => return CoreLogLevel::Error,
            "WARN" | "WARNING" => return CoreLogLevel::Warn,
            "DEBUG" => return CoreLogLevel::Debug,
            "TRACE" => return CoreLogLevel::Trace,
            "INFO" => return CoreLogLevel::Info,
            _ => {}
        }
    }
    CoreLogLevel::Info
}

/// If no error has been captured yet, record the process exit reason.
/// Otherwise append the exit code to the existing captured output.
async fn record_exit(last_error: Arc<RwLock<String>>, code: i32) {
    let mut err = last_error.write().await;
    if err.is_empty() {
        *err = format!("process exited with code {}", code);
    } else {
        *err = format!("{} (exit code {})", err, code);
    }
}

/// Return the first non-empty line of multi-line output, trimmed.
fn first_output_line(output: &str) -> String {
    output
        .lines()
        .map(|l| l.trim())
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_ansi_csi_and_parse_core_log_levels() {
        let raw = "\x1b[36mINFO\x1b[0m[0000] inbound/mixed: listening";
        let clean = strip_ansi_csi(raw);
        assert_eq!(clean, "INFO[0000] inbound/mixed: listening");
        assert_eq!(parse_core_log_level(&clean), CoreLogLevel::Info);
        assert_eq!(
            parse_core_log_level("+0800 2026-11-26 ERROR router: failed"),
            CoreLogLevel::Error
        );
        assert_eq!(
            parse_core_log_level("time=\"...\" level=warning msg=\"slow\""),
            CoreLogLevel::Warn
        );
        assert_eq!(
            parse_core_log_level("+0800 DEBUG dns: lookup"),
            CoreLogLevel::Debug
        );
    }
}
