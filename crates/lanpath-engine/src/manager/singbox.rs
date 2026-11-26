//! sing-box process manager.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use lanpath_common::{CoreType, LanpathError, LanpathResult, LifecycleGuard, ProcessStopKind};
use serde_json::Value;
use tokio::process::Command;
use tokio::sync::RwLock;

use super::path::absolutize;
use super::{CoreManager, first_output_line, record_exit, spawn_output_reader};
use crate::lifecycle;

/// sing-box process manager.
///
/// 子进程为 std Child（tokio 无 `Child::from_std`，详见 lifecycle::CoreSpawn）；
/// kill/try_wait/id 均为同步 API。
pub struct SingBoxProcessManager {
    binary: PathBuf,
    config_dir: PathBuf,
    process: RwLock<Option<std::process::Child>>,
    // 父子绑定句柄（ADR-0012 D1）：声明顺序在 process 之后——manager drop 时
    // 先释放 Child（detach），再由 guard 关闭 Job 句柄杀死残留子进程。
    guard: RwLock<Option<LifecycleGuard>>,
    start_time: RwLock<Option<Instant>>,
    last_error: Arc<RwLock<String>>,
}

impl SingBoxProcessManager {
    pub fn new(binary: impl AsRef<Path>, config_dir: impl AsRef<Path>) -> LanpathResult<Self> {
        Ok(Self {
            binary: absolutize(binary.as_ref()),
            config_dir: absolutize(config_dir.as_ref()),
            process: RwLock::new(None),
            guard: RwLock::new(None),
            start_time: RwLock::new(None),
            last_error: Arc::new(RwLock::new(String::new())),
        })
    }

    fn runtime_dir(&self) -> PathBuf {
        self.config_dir.join("runtime").join("sing-box")
    }

    fn config_path(&self) -> PathBuf {
        self.runtime_dir().join("config.json")
    }

    fn pid_path(&self) -> PathBuf {
        self.runtime_dir().join("sing-box.pid")
    }

    /// Stop the owned child or recover its exact recorded identity.
    ///
    /// The receipt describes the actual stop operation, not an exit code or a
    /// prior liveness probe. Cleanup failures retain ownership and return errors.
    pub async fn stop_process(&self) -> LanpathResult<ProcessStopKind> {
        let mut proc = self.process.write().await;
        let kind = if let Some(child) = proc.as_mut() {
            #[cfg(windows)]
            let kind = {
                use std::os::windows::io::AsHandle;
                lanpath_common::WindowsProcess::duplicate(child.as_handle())?
                    .terminate_and_wait(10_000)?
            };
            #[cfg(not(windows))]
            let kind = match child.try_wait()? {
                Some(_) => ProcessStopKind::AlreadyStopped,
                None => {
                    child.kill()?;
                    ProcessStopKind::Forced
                }
            };
            child.wait()?;
            lifecycle::remove_pid_file(&self.pid_path()).map_err(LanpathError::Core)?;
            *proc = None;
            tracing::info!(?kind, "sing-box stopped");
            kind
        } else {
            lifecycle::reap_stale(&self.pid_path()).map_err(LanpathError::Core)?
        };
        *self.start_time.write().await = None;
        *self.guard.write().await = None;
        Ok(kind)
    }
}

#[async_trait::async_trait]
impl CoreManager for SingBoxProcessManager {
    fn core_type(&self) -> CoreType {
        CoreType::SingBox
    }

    async fn start(&self, config: &Value) -> LanpathResult<()> {
        if !tokio::fs::try_exists(&self.binary).await.unwrap_or(false) {
            let msg = format!("sing-box binary not found at {}", self.binary.display());
            *self.last_error.write().await = msg.clone();
            return Err(LanpathError::Core(msg));
        }

        let mut proc = self.process.write().await;
        if proc.is_some() {
            return Err(LanpathError::Core("sing-box already running".into()));
        }

        let runtime_dir = self.runtime_dir();
        if let Err(e) = tokio::fs::create_dir_all(&runtime_dir).await {
            let msg = format!("failed to create sing-box runtime dir: {}", e);
            *self.last_error.write().await = msg.clone();
            return Err(LanpathError::Core(msg));
        }

        let config_path = self.config_path();
        if let Err(e) = tokio::fs::write(&config_path, serde_json::to_string_pretty(config)?).await
        {
            let msg = format!("failed to write sing-box config: {}", e);
            *self.last_error.write().await = msg.clone();
            return Err(LanpathError::Core(msg));
        }

        // ADR-0012 D2：按原始 OS 身份恢复遗留进程；平台不支持或身份未知时保留记录并拒绝启动。
        lifecycle::reap_stale(&self.pid_path()).map_err(LanpathError::Core)?;

        // ADR-0012 D1：OS 级父子绑定 spawn（父进程死亡核心即被 OS 回收）。
        let spawn = match lifecycle::spawn_core(
            "sing-box",
            &self.binary,
            [
                OsStr::new("run"),
                OsStr::new("-c"),
                config_path.as_os_str(),
                OsStr::new("-D"),
                self.config_dir.as_os_str(),
            ],
        ) {
            Ok(s) => s,
            Err(msg) => {
                *self.last_error.write().await = msg.clone();
                return Err(LanpathError::Core(msg));
            }
        };

        let mut child = spawn.child;
        let last_error = self.last_error.clone();
        *self.last_error.write().await = String::new();
        if let Some(stderr) = spawn.stderr {
            spawn_output_reader(stderr, last_error.clone(), "sing-box");
        }
        if let Some(stdout) = spawn.stdout {
            spawn_output_reader(stdout, last_error, "sing-box");
        }

        // Give the process a moment to fail on startup so we capture the error.
        tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
        match child.try_wait() {
            Ok(Some(status)) => {
                let code = status.code().unwrap_or(-1);
                record_exit(self.last_error.clone(), code).await;
                let err = self.last_error.read().await.clone();
                tracing::error!("sing-box exited immediately: {}", err);
                Err(LanpathError::Core(err))
            }
            Ok(None) => {
                if let Err(error) =
                    lifecycle::write_pid_file(&self.pid_path(), child.id(), &self.binary)
                {
                    let stopped = child.kill().and_then(|()| child.wait().map(|_| ()));
                    if let Err(stop_error) = stopped {
                        *self.guard.write().await = Some(spawn.guard);
                        *proc = Some(child);
                        return Err(LanpathError::Core(format!(
                            "identity record failed: {error}; stop unresolved: {stop_error}"
                        )));
                    }
                    return Err(LanpathError::Core(format!(
                        "identity record failed: {error}"
                    )));
                }
                *self.guard.write().await = Some(spawn.guard);
                *proc = Some(child);
                *self.start_time.write().await = Some(Instant::now());
                tracing::info!("sing-box started with config {}", config_path.display());
                Ok(())
            }
            Err(e) => {
                let msg = format!("failed to check sing-box status after start: {}", e);
                *self.last_error.write().await = msg.clone();
                Err(LanpathError::Core(msg))
            }
        }
    }

    async fn stop(&self) -> LanpathResult<()> {
        self.stop_process().await.map(|_| ())
    }

    async fn restart(&self, config: &Value) -> LanpathResult<()> {
        self.stop().await?;
        tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
        self.start(config).await
    }

    async fn is_running(&self) -> bool {
        let mut proc = self.process.write().await;
        if let Some(ref mut child) = *proc {
            match child.try_wait() {
                Ok(None) => true,
                Ok(Some(status)) => {
                    let code = status.code().unwrap_or(-1);
                    record_exit(self.last_error.clone(), code).await;
                    *proc = None;
                    *self.guard.write().await = None;
                    if let Err(error) = lifecycle::remove_pid_file(&self.pid_path()) {
                        *self.last_error.write().await = error;
                    }
                    false
                }
                Err(e) => {
                    *self.last_error.write().await =
                        format!("failed to check process status: {}", e);
                    false
                }
            }
        } else {
            false
        }
    }

    async fn reload(&self, config: &Value) -> LanpathResult<()> {
        // sing-box supports reload via SIGHUP or `sing-box reload`
        // For now we write config and use restart; can be optimized later
        let config_path = self.config_path();
        tokio::fs::write(&config_path, serde_json::to_string_pretty(config)?).await?;

        let output = lanpath_common::no_window_tokio(
            Command::new(&self.binary)
                .arg("reload")
                .arg("-c")
                .arg(&config_path),
        )
        .output()
        .await?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(LanpathError::Core(format!(
                "sing-box reload failed: {}",
                stderr
            )));
        }

        tracing::info!("sing-box config reloaded");
        Ok(())
    }

    async fn version(&self) -> LanpathResult<String> {
        let output = lanpath_common::no_window_tokio(Command::new(&self.binary).arg("version"))
            .output()
            .await?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        Ok(first_output_line(&stdout))
    }

    async fn uptime_secs(&self) -> LanpathResult<u64> {
        Ok(self
            .start_time
            .read()
            .await
            .map(|t| t.elapsed().as_secs())
            .unwrap_or(0))
    }

    async fn active_inbounds(&self) -> LanpathResult<Vec<String>> {
        // TODO: query sing-box API for active inbounds
        Ok(vec![])
    }

    async fn last_error(&self) -> LanpathResult<String> {
        Ok(self.last_error.read().await.clone())
    }

    fn reap_stale(&self) {
        if let Err(error) = lifecycle::reap_stale(&self.pid_path()) {
            tracing::error!(%error, "core recovery remains unresolved");
        }
    }
}

#[cfg(test)]
#[path = "singbox_tests.rs"]
mod tests;
