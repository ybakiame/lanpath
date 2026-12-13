//! 移动端运行时策略与节点业务：经本机 Clash API 实时查询策略组、热切换节点与测速。

use std::collections::HashMap;
use std::path::Path;

use lanpath_client::core_config::push_clash_mode;
use lanpath_client::{
    DelayResult, GroupView, NodeView, SubscriptionStore, clash_get_mode, clash_get_proxies,
    clash_select_proxy, clash_test_delay, clash_test_group,
};
use lanpath_common::LanpathResult;
use nsh_core::prelude::*;

use crate::app_state::MobileState;
use crate::platform::current_platform;
use crate::runtime::run_async_in;
use crate::storage::{load_config, save_config};
use crate::ui::show_toast;

#[derive(Clone, Copy)]
pub struct ProxiesPageState {
    pub owner: Owner,
    pub groups: Signal<Vec<GroupView>>,
    pub selected_group: Signal<String>,
    pub delays: Signal<HashMap<String, Option<u16>>>,
    pub search_open: Signal<bool>,
    pub search_query: Signal<String>,
    pub sort_by_delay: Signal<bool>,
    pub loading: Signal<bool>,
    pub testing_group: Signal<bool>,
}

impl ProxiesPageState {
    pub fn init() -> Self {
        Self {
            owner: Owner::current(),
            groups: signal(Vec::new()),
            selected_group: signal(String::new()),
            delays: signal(HashMap::new()),
            search_open: signal(false),
            search_query: signal(String::new()),
            sort_by_delay: signal(false),
            loading: signal(false),
            testing_group: signal(false),
        }
    }
}

pub fn refresh_proxies(app: MobileState, page: ProxiesPageState) {
    if page.loading.get() {
        return;
    }
    page.loading.set(true);
    let root = app.data_dir();
    run_async_in(
        page.owner,
        async move { fetch_live_proxies(&root).await },
        move |res| {
            page.loading.set(false);
            match res {
                Ok(snapshot) => {
                    app.live_mode.set(snapshot.mode);
                    let mut delays = page.delays.get();
                    for node in &snapshot.nodes {
                        if node.delay_ms.is_some() {
                            delays.insert(node.name.clone(), node.delay_ms);
                        }
                    }
                    page.delays.set(delays);
                    let current = page.selected_group.get();
                    if (current.is_empty() || !snapshot.groups.iter().any(|g| g.name == current))
                        && let Some(first) = snapshot.groups.first()
                    {
                        page.selected_group.set(first.name.clone());
                    }
                    if let Some(primary) = snapshot
                        .groups
                        .iter()
                        .find(|g| g.name.eq_ignore_ascii_case("proxy"))
                        .or_else(|| snapshot.groups.first())
                    {
                        app.live_proxy_summary
                            .set(Some(format!("{} → {}", primary.name, primary.now)));
                    }
                    page.groups.set(snapshot.groups);
                }
                Err(err) => show_toast(err.to_string()),
            }
        },
    );
}

pub fn select_member(app: MobileState, page: ProxiesPageState, group: String, member: String) {
    let root = app.data_dir();
    let (g_toast, m_toast) = (group.clone(), member.clone());
    run_async_in(
        page.owner,
        async move { select_proxy(&root, &group, &member).await },
        move |res| match res {
            Ok(()) => {
                let mut groups = page.groups.get();
                for g in &mut groups {
                    if g.name == g_toast {
                        g.now.clone_from(&m_toast);
                    }
                }
                page.groups.set(groups);
                app.live_proxy_summary
                    .set(Some(format!("{g_toast} → {m_toast}")));
                haptic(Haptic::Selection);
            }
            Err(err) => {
                haptic(Haptic::Notification(HapticNotification::Error));
                show_toast(err.to_string());
            }
        },
    );
}

pub fn test_single_node(app: MobileState, page: ProxiesPageState, name: String) {
    let (root, key) = (app.data_dir(), name.clone());
    run_async_in(
        page.owner,
        async move { test_node_delay(&root, &name).await },
        move |res| match res {
            Ok(ms) => {
                let mut map = page.delays.get();
                map.insert(key, ms);
                page.delays.set(map);
            }
            Err(err) => show_toast(err.to_string()),
        },
    );
}

pub fn test_current_group(app: MobileState, page: ProxiesPageState) {
    let group = page.selected_group.get();
    if group.is_empty() || page.testing_group.get() {
        return;
    }
    page.testing_group.set(true);
    let (root, group_toast) = (app.data_dir(), group.clone());
    run_async_in(
        page.owner,
        async move { test_group_delay(&root, &group).await },
        move |res| {
            page.testing_group.set(false);
            match res {
                Ok(results) => {
                    let count = results.len();
                    let mut map = page.delays.get();
                    for item in results {
                        map.insert(item.name, item.delay_ms);
                    }
                    page.delays.set(map);
                    haptic(Haptic::Notification(HapticNotification::Success));
                    if page.selected_group.get() != group_toast
                        || !page.search_query.get().trim().is_empty()
                    {
                        show_toast(t!(
                            "proxies.toast.group_tested",
                            group = group_toast,
                            count = count
                        ));
                    }
                }
                Err(err) => {
                    haptic(Haptic::Notification(HapticNotification::Error));
                    show_toast(err.to_string());
                }
            }
        },
    );
}

pub fn pick_fastest_node(app: MobileState, page: ProxiesPageState) {
    let group_name = page.selected_group.get();
    match find_fastest_member(&page.groups.get(), &group_name, &page.delays.get()) {
        Some(member) => select_member(app, page, group_name, member),
        None => {
            haptic(Haptic::Notification(HapticNotification::Warning));
            show_toast(t!("proxies.toast.no_delay_data"));
        }
    }
}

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
        assert!(filter_and_sort_members(&groups, "proxy", "missing", true, &delays).is_empty());
        assert_eq!(
            filter_and_sort_members(&groups, "proxy", " SLOW ", true, &delays),
            vec![("proxy".into(), "slow".into(), true)]
        );
        let sorted = filter_and_sort_members(&groups, "proxy", "", true, &delays);
        let names: Vec<&str> = sorted.iter().map(|(_, n, _)| n.as_str()).collect();
        assert_eq!(names, vec!["fast", "slow", "untested", "timeout"]);
    }
}
