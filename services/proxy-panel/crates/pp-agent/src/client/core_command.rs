use super::*;

pub(super) async fn ensure_core_build(
    supervisor: &CoreSupervisor,
    core_type: pp_common::CoreType,
    version: &str,
    build_id: &str,
) -> anyhow::Result<()> {
    let Some(bin_dir) = supervisor.bin_dir().await else {
        return Ok(());
    };
    let marker = bin_dir.join(format!(".build_id.{}", core_type));
    let expected = format!("{}|{}", version, build_id);
    let current = tokio::fs::read_to_string(&marker).await.unwrap_or_default();
    if current.trim() == expected {
        return Ok(());
    }

    tracing::info!(
        "upgrading {:?} binary to upstream build {}",
        core_type,
        build_id
    );
    let binary = pp_core::core_binary_path(&bin_dir, core_type);
    // Move the current binary aside first: if the download fails the core
    // must be able to restart with the old build.
    let backup = bin_dir.join(format!(".backup.{}", core_type));
    let has_binary = tokio::fs::try_exists(&binary).await.unwrap_or(false);
    if has_binary {
        tokio::fs::rename(&binary, &backup).await?;
    }
    let version = if version.is_empty() {
        None
    } else {
        Some(version)
    };
    match pp_core::ensure_core_binary(&bin_dir, core_type, version).await {
        Ok(_) => {
            let _ = tokio::fs::remove_file(&backup).await;
            tokio::fs::write(&marker, &expected).await?;
            Ok(())
        }
        Err(e) => {
            if has_binary {
                let _ = tokio::fs::rename(&backup, &binary).await;
            }
            Err(anyhow::anyhow!("{}", e))
        }
    }
}

pub(super) async fn handle_core_command(
    supervisor: &CoreSupervisor,
    cmd: CoreCommand,
) -> anyhow::Result<()> {
    use pp_proto::core_command::Command;

    match cmd.command {
        Some(Command::Start(start)) => {
            let core_type = core_type_from_i32(start.core_type);
            tracing::info!("received start command for {:?}", core_type);

            let manager = if let Some(mgr) = supervisor.get(core_type).await {
                mgr
            } else {
                supervisor
                    .ensure_manager_from_discovered(core_type, None)
                    .await
                    .map_err(|e| anyhow::anyhow!("failed to prepare {:?}: {}", core_type, e))?
            };

            if manager.is_running().await {
                tracing::info!("{:?} is already running", core_type);
                return Ok(());
            }

            let empty_config = minimal_config_for_core(core_type);
            manager
                .start(&empty_config)
                .await
                .map_err(|e| anyhow::anyhow!("failed to start {:?}: {}", core_type, e))?;

            tracing::info!("{:?} started successfully", core_type);
        }
        Some(Command::Stop(stop)) => {
            let core_type = core_type_from_i32(stop.core_type);
            if let Some(manager) = supervisor.get(core_type).await {
                manager.stop().await.map_err(|e| anyhow::anyhow!("{}", e))?;
            }
        }
        Some(Command::Restart(restart)) => {
            let core_type = core_type_from_i32(restart.core_type);
            let manager = if let Some(mgr) = supervisor.get(core_type).await {
                mgr
            } else {
                supervisor
                    .ensure_manager_from_discovered(core_type, None)
                    .await
                    .map_err(|e| anyhow::anyhow!("failed to prepare {:?}: {}", core_type, e))?
            };

            let empty_config = minimal_config_for_core(core_type);
            manager
                .restart(&empty_config)
                .await
                .map_err(|e| anyhow::anyhow!("failed to restart {:?}: {}", core_type, e))?;
        }
        None => {}
    }

    Ok(())
}

/// Return a minimal valid config that allows the core process to start.
/// The real config will be provided by Hub via ConfigPush.
fn minimal_config_for_core(core_type: pp_common::CoreType) -> serde_json::Value {
    match core_type {
        pp_common::CoreType::SingBox => serde_json::json!({
            "log": { "level": "warn" },
            "inbounds": [],
            "outbounds": [{ "type": "direct", "tag": "direct" }]
        }),
        pp_common::CoreType::Mihomo => serde_json::json!({
            "log-level": "warning",
            "mode": "rule",
            "allow-lan": false,
            "listeners": [],
            "rules": ["MATCH,DIRECT"]
        }),
    }
}
