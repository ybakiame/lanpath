//! 移动端运行时策略与节点业务：经本机 Clash API 实时查询策略组、热切换节点与测速。

use std::path::Path;

use lanpath_client::core_config::push_clash_mode;
use lanpath_client::{
    DelayResult, GroupView, NodeView, SubscriptionStore, clash_get_mode, clash_get_proxies,
    clash_select_proxy, clash_test_delay, clash_test_group,
};
use lanpath_common::LanpathResult;

use crate::platform::current_platform;
use crate::storage::{load_config, save_config};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveProxiesSnapshot {
    pub groups: Vec<GroupView>,
    pub nodes: Vec<NodeView>,
    pub mode: String,
}

pub fn normalize_rule_mode(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "global" => "global",
        "direct" => "direct",
        _ => "rule",
    }
}

pub async fn fetch_live_proxies(root: &Path) -> LanpathResult<LiveProxiesSnapshot> {
    let cfg = load_config(root)?;
    let mut list = clash_get_proxies(cfg.clash_api_port, &cfg.clash_api_secret).await?;
    sort_groups(&mut list.groups);
    let mode = clash_get_mode(cfg.clash_api_port, &cfg.clash_api_secret)
        .await
        .map(|m| normalize_rule_mode(&m).to_owned())
        .unwrap_or_else(|_| normalize_rule_mode(&cfg.rule_mode).to_owned());
    Ok(LiveProxiesSnapshot {
        groups: list.groups,
        nodes: list.nodes,
        mode,
    })
}

pub async fn select_proxy(root: &Path, group: &str, member: &str) -> LanpathResult<()> {
    let mut cfg = load_config(root)?;
    clash_select_proxy(cfg.clash_api_port, &cfg.clash_api_secret, group, member).await?;
    cfg.group_selections
        .insert(group.to_owned(), member.to_owned());
    save_config(&cfg)?;
    let active_name = cfg.active_subscription_id.and_then(|id| {
        SubscriptionStore::new(root.to_path_buf())
            .load()
            .ok()?
            .into_iter()
            .find(|s| s.id == id)
            .map(|s| s.name)
    });
    let _ = current_platform().update_vpn_notification(true, active_name.as_deref());
    Ok(())
}

pub async fn set_rule_mode(root: &Path, mode: &str) -> LanpathResult<String> {
    let normalized = normalize_rule_mode(mode).to_owned();
    let mut cfg = load_config(root)?;
    cfg.rule_mode.clone_from(&normalized);
    save_config(&cfg)?;
    if current_platform().vpn_status().running {
        push_clash_mode(cfg.clash_api_port, &cfg.clash_api_secret, &normalized).await?;
    }
    Ok(normalized)
}

pub async fn test_node_delay(root: &Path, name: &str) -> LanpathResult<Option<u16>> {
    let cfg = load_config(root)?;
    clash_test_delay(cfg.clash_api_port, &cfg.clash_api_secret, name, None, 5000).await
}

pub async fn test_group_delay(root: &Path, group: &str) -> LanpathResult<Vec<DelayResult>> {
    let cfg = load_config(root)?;
    clash_test_group(cfg.clash_api_port, &cfg.clash_api_secret, group).await
}

fn sort_groups(groups: &mut [GroupView]) {
    fn rank(name: &str) -> (u8, String) {
        let lower = name.to_ascii_lowercase();
        let bucket = match lower.as_str() {
            "proxy" => 0,
            "auto" => 1,
            "final" => 3,
            "global" => 4,
            _ => 2,
        };
        (bucket, lower)
    }
    groups.sort_by_key(|g| rank(&g.name));
}
