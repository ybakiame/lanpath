//! sing-box 进程就绪检查与 PID 身份读回。

use std::path::Path;
use std::time::Duration;

use lanpath_common::{LanpathError, LanpathResult, ProcessIdentity};
use lanpath_engine::{CoreManager, SingBoxProcessManager};
use serde_json::Value;

use crate::config_composer::ConfigPreview;

/// 从引擎写的 pid 文件读回本次子进程的 OS 身份（字段与引擎 lifecycle 的
/// PidFile 一致）。
pub(super) fn read_pid_identity(root: &Path) -> LanpathResult<ProcessIdentity> {
    #[derive(serde::Deserialize)]
    struct PidRecord {
        identity: ProcessIdentity,
    }
    let path = root.join("runtime/sing-box/sing-box.pid");
    let bytes = std::fs::read(&path).map_err(|error| {
        LanpathError::Core(format!("无法读取进程身份记录 {}:{error}", path.display()))
    })?;
    let record: PidRecord = serde_json::from_slice(&bytes).map_err(|error| {
        LanpathError::Core(format!("进程身份记录损坏 {}:{error}", path.display()))
    })?;
    Ok(record.identity)
}

/// 把合成预览解析回配置，复用已完成合成的同一快照。
pub(super) fn parse_preview(preview: &ConfigPreview) -> LanpathResult<Value> {
    serde_json::from_str(preview.content())
        .map_err(|error| LanpathError::Core(format!("合成配置 JSON 解析失败:{error}")))
}

/// 等待 mixed 端口真实监听；核心中途退出立即报错（带核心输出尾行）。
pub(super) async fn wait_listener(
    manager: &SingBoxProcessManager,
    port: u16,
    timeout: Duration,
) -> LanpathResult<()> {
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        if tokio::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port))
            .await
            .is_ok()
        {
            return Ok(());
        }
        if !manager.is_running().await {
            let detail = manager.last_error().await.unwrap_or_default();
            return Err(LanpathError::Core(if detail.is_empty() {
                "核心在监听就绪前已退出".into()
            } else {
                format!("核心在监听就绪前已退出：{detail}")
            }));
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(LanpathError::Core(format!(
                "等待代理监听 {port} 超时（{} 秒）",
                timeout.as_secs()
            )));
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}
