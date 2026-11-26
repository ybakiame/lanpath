//! 磁盘日志写入器：分别落盘本应用日志（`logs/app.log.YYYY-MM-DD`，日轮转）
//! 与运行中核心进程输出日志（`logs/core.log`，按需创建并限幅 4 MiB），均采用
//! 非阻塞写入、队列上限、真实错误上报与 WorkerGuard 退出冲刷语义。

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use tracing_appender::{
    non_blocking::{NonBlocking, NonBlockingBuilder, WorkerGuard},
    rolling::{Builder, Rotation},
};

const CORE_LOG_MAX_BYTES: u64 = 4 * 1024 * 1024;

/// 持有应用与核心两个后台写入器的刷盘守卫；退出/丢弃时冲刷并停止线程。
pub(crate) struct DiskLogGuards {
    _app: WorkerGuard,
    _core: WorkerGuard,
}

/// 本应用磁盘日志（`logs/app.log.YYYY-MM-DD`）与核心磁盘日志（`logs/core.log`）。
#[derive(Clone)]
pub(crate) struct DiskLogWriter {
    app: NonBlocking,
    core: NonBlocking,
    error: Arc<Mutex<Option<String>>>,
}

impl DiskLogWriter {
    pub(crate) fn new(root: &Path) -> Result<(Self, DiskLogGuards), String> {
        let dir = root.join("logs");
        let error = Arc::new(Mutex::new(None));
        let app = Builder::new()
            .rotation(Rotation::DAILY)
            .filename_prefix("app.log")
            .build(&dir)
            .map_err(|error| format!("无法创建应用日志：{error}"))?;
        let (app, app_guard) = NonBlockingBuilder::default()
            .buffered_lines_limit(1024)
            .finish(ReportingWriter {
                inner: app,
                error: error.clone(),
            });
        let (core, core_guard) = NonBlockingBuilder::default()
            .buffered_lines_limit(1024)
            .finish(ReportingWriter {
                inner: LazyCoreFileWriter::new(dir.join("core.log")),
                error: error.clone(),
            });
        Ok((
            Self { app, core, error },
            DiskLogGuards {
                _app: app_guard,
                _core: core_guard,
            },
        ))
    }

    pub(crate) fn record(&self, level: &str, target: &str, message: &str) {
        self.write_line(&self.app, level, target, message);
    }

    pub(crate) fn record_core(&self, level: &str, target: &str, message: &str) {
        self.write_line(&self.core, level, target, message);
    }

    fn write_line(&self, writer: &NonBlocking, level: &str, target: &str, message: &str) {
        // 入队一整条记录，而不是可能交错的多个格式片段。
        let line = format!(
            "{} {level} {target}: {message}\n",
            chrono::Local::now().to_rfc3339()
        );
        if let Err(error) = writer.clone().write_all(line.as_bytes()) {
            *self.error.lock().unwrap_or_else(|error| error.into_inner()) = Some(error.to_string());
        }
    }

    /// 写入层的真实错误：I/O 失败优先，否则报告队列丢弃的条目数。
    pub(crate) fn error(&self) -> Option<String> {
        let error = self
            .error
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone();
        let dropped =
            self.app.error_counter().dropped_lines() + self.core.error_counter().dropped_lines();
        error.or_else(|| (dropped > 0).then(|| format!("磁盘日志队列已丢弃 {dropped} 条记录")))
    }
}

struct LazyCoreFileWriter {
    path: PathBuf,
    file: Option<File>,
    bytes: u64,
}

impl LazyCoreFileWriter {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            file: None,
            bytes: 0,
        }
    }

    fn ensure_file(&mut self, incoming: usize) -> io::Result<&mut File> {
        if self.file.is_some() && self.bytes.saturating_add(incoming as u64) > CORE_LOG_MAX_BYTES {
            self.file = None;
            let file = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(&self.path)?;
            self.bytes = 0;
            self.file = Some(file);
        }
        if self.file.is_none() {
            if let Some(parent) = self.path.parent() {
                fs::create_dir_all(parent)?;
            }
            let existing = fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0);
            let truncate = existing >= CORE_LOG_MAX_BYTES;
            let file = OpenOptions::new()
                .create(true)
                .write(true)
                .append(!truncate)
                .truncate(truncate)
                .open(&self.path)?;
            self.bytes = if truncate { 0 } else { existing };
            self.file = Some(file);
        }
        self.file
            .as_mut()
            .ok_or_else(|| io::Error::other("core log handle unavailable"))
    }
}

impl Write for LazyCoreFileWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let written = self.ensure_file(buf.len())?.write(buf)?;
        self.bytes = self.bytes.saturating_add(written as u64);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        if let Some(file) = self.file.as_mut() {
            file.flush()?;
        }
        Ok(())
    }
}

struct ReportingWriter<W> {
    inner: W,
    error: Arc<Mutex<Option<String>>>,
}

impl<W: Write> Write for ReportingWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let result = self.inner.write(bytes);
        if let Err(error) = &result {
            *self.error.lock().unwrap_or_else(|error| error.into_inner()) = Some(error.to_string());
        }
        result
    }

    fn flush(&mut self) -> io::Result<()> {
        let result = self.inner.flush();
        if let Err(error) = &result {
            *self.error.lock().unwrap_or_else(|error| error.into_inner()) = Some(error.to_string());
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn records_reach_the_daily_file_and_flush_on_guard_drop() {
        let temporary = tempfile::tempdir().unwrap();
        let (writer, guard) = DiskLogWriter::new(temporary.path()).unwrap();

        writer.record("INFO", "lanpath::test", "磁盘写入验证消息");
        writer.record("ERROR", "lanpath::test", "磁盘错误验证消息");
        assert!(writer.error().is_none());
        // WorkerGuard 落盘并停止后台线程；生产路径由 LogService 持有并在退出时丢弃。
        drop(guard);

        let mut files = fs::read_dir(temporary.path().join("logs"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(files.len(), 1);
        assert!(files.remove(0).starts_with("app.log"));
        let content = fs::read_to_string(
            fs::read_dir(temporary.path().join("logs"))
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .path(),
        )
        .unwrap();
        assert!(content.contains("INFO lanpath::test: 磁盘写入验证消息"));
        assert!(content.contains("ERROR lanpath::test: 磁盘错误验证消息"));
        assert!(content.lines().count() == 2);
    }

    #[test]
    fn unwritable_logs_dir_is_a_real_error_not_a_panic() {
        let temporary = tempfile::tempdir().unwrap();
        // 一个普通文件占住 logs 目录名：构建必须以 Err 返回真实错误。
        fs::write(temporary.path().join("logs"), b"not a directory").unwrap();
        let result = DiskLogWriter::new(temporary.path());
        assert!(matches!(result, Err(message) if message.contains("无法创建应用日志")));
    }

    #[test]
    fn core_log_is_created_lazily_and_persists_records() {
        let temporary = tempfile::tempdir().unwrap();
        let (writer, guard) = DiskLogWriter::new(temporary.path()).unwrap();
        writer.record("INFO", "lanpath::app", "app-only");
        assert!(!temporary.path().join("logs/core.log").exists());

        writer.record_core("INFO", "lanpath_core::sing-box", "inbound/mixed ready");
        drop(guard);

        let core = fs::read_to_string(temporary.path().join("logs/core.log")).unwrap();
        assert!(core.contains("INFO lanpath_core::sing-box: inbound/mixed ready"));
        assert!(!core.contains("app-only"));
    }
}
