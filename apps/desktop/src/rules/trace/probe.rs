//! 只调用已校验的受管核心离线匹配本地规则集，不下载资源或启动代理。
use lanpath_client::{
    ClientConfig,
    core_management::CoreManagementService,
    rulesets::{RuleSetEntry, RuleSetStore},
};
use lanpath_common::CoreType;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    process::Stdio,
    time::Duration,
};
use tokio::process::Command;

pub(super) async fn lookup(
    root: &Path,
    config: &ClientConfig,
    entries: &[RuleSetEntry],
    referenced: &HashSet<String>,
    target: &str,
) -> HashMap<String, bool> {
    let mut hits = HashMap::new();
    if referenced.is_empty()
        || config.core_type != CoreType::SingBox
        || config.core_binary.as_os_str().is_empty()
    {
        return hits;
    }
    let Ok(inventory) = crate::core_inventory::CoreInventory::for_root(root) else {
        return hits;
    };
    let Ok(_mutation) = inventory.try_mutation() else {
        return hits;
    };
    let binary = &config.core_binary;
    if CoreManagementService::validate_managed_binary(root, config.core_type, binary).is_err() {
        return hits;
    }
    let deadline = tokio::time::Instant::now() + Duration::from_secs(8);
    for entry in entries.iter().filter(|e| referenced.contains(&e.tag)) {
        if tokio::time::Instant::now() >= deadline {
            break;
        }
        let format = entry.file_format();
        let file = RuleSetStore::backing_file_rel_path(&entry.id, format);
        let Ok(path) = crate::config_validator::confined(root, &file, "rule_set") else {
            continue;
        };
        if !path.is_file() {
            continue;
        }
        let mut command = Command::new(binary);
        command
            .current_dir(root)
            .args(["rule-set", "match", "-f", format.as_singbox_str()])
            .arg(path)
            .arg(target)
            .stdin(Stdio::null())
            .kill_on_drop(true);
        let Ok(Ok(output)) = tokio::time::timeout_at(
            deadline,
            lanpath_common::no_window_tokio(&mut command).output(),
        )
        .await
        else {
            continue;
        };
        if !output.status.success() {
            continue;
        }
        let matched = [&output.stdout, &output.stderr].into_iter().any(|bytes| {
            bytes
                .split(|&b| b == b'\n')
                .any(|line| line.starts_with(b"match rules."))
        });
        if matched || (output.stdout.is_empty() && output.stderr.is_empty()) {
            hits.insert(entry.tag.clone(), matched);
        }
    }
    hits
}
