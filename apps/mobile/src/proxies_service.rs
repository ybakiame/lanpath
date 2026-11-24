//! 移动端运行时策略与节点业务：经本机 Clash API 实时查询策略组、热切换节点与测速。

use std::collections::HashMap;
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

pub fn filter_and_sort_members(
    groups: &[GroupView],
    group_name: &str,
    keyword: &str,
    sort_by_delay: bool,
    delays: &HashMap<String, Option<u16>>,
) -> Vec<(String, String, bool)> {
    let kw = keyword.trim().to_ascii_lowercase();
    let mut list = groups
        .iter()
        .find(|g| g.name == group_name)
        .map(|g| {
            g.members
                .iter()
                .filter(|name| kw.is_empty() || name.to_ascii_lowercase().contains(&kw))
                .map(|name| (group_name.to_owned(), name.clone(), name == &g.now))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if sort_by_delay {
        list.sort_by_key(|(_, name, _)| match delays.get(name) {
            Some(Some(ms)) => (0u8, *ms),
            Some(None) => (2u8, u16::MAX),
            None => (1u8, u16::MAX),
        });
    }
    list
}

pub fn find_fastest_member(
    groups: &[GroupView],
    group_name: &str,
    delays: &HashMap<String, Option<u16>>,
) -> Option<String> {
    groups.iter().find(|g| g.name == group_name).and_then(|g| {
        g.members
            .iter()
            .filter_map(|member| delays.get(member).and_then(|d| *d).map(|ms| (ms, member)))
            .min_by_key(|(ms, _)| *ms)
            .map(|(_, member)| member.clone())
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fastest_and_delay_sort_prioritize_lowest_reachable_latency() {
        let groups = vec![GroupView {
            name: "proxy".to_owned(),
            group_type: "Selector".to_owned(),
            now: "slow".to_owned(),
            members: vec![
                "untested".to_owned(),
                "timeout".to_owned(),
                "slow".to_owned(),
                "fast".to_owned(),
            ],
        }];
        let delays = HashMap::from([
            ("timeout".to_owned(), None),
            ("slow".to_owned(), Some(320)),
            ("fast".to_owned(), Some(68)),
        ]);

        assert_eq!(
            find_fastest_member(&groups, "proxy", &delays).as_deref(),
            Some("fast")
        );
        let sorted = filter_and_sort_members(&groups, "proxy", "", true, &delays);
        let names: Vec<&str> = sorted.iter().map(|(_, n, _)| n.as_str()).collect();
        assert_eq!(names, vec!["fast", "slow", "untested", "timeout"]);
    }
}
