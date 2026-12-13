//! 连接监控页的纯筛选、排序与一键写规则逻辑（对齐桌面端 `connections_view/state.rs`）。

use std::collections::BTreeSet;
use std::net::IpAddr;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use lanpath_client::ConnectionView;
use lanpath_client::rules::{
    LocalRule, RuleAction, RuleAdvancedOptions, RuleMatchType, load_rules, persist_rules,
};
use lanpath_common::{LanpathError, LanpathResult};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnTab {
    Active,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnSort {
    Time,
    Total,
    Download,
    Upload,
}

/// 提取当前连接列表内去重后的出站 tag 集合，供出站筛选芯片展示。
pub fn distinct_outbounds(list: &[ConnectionView]) -> Vec<String> {
    let mut set = BTreeSet::new();
    for item in list {
        let tag = item.outbound.trim();
        if !tag.is_empty() {
            set.insert(tag.to_owned());
        }
    }
    set.into_iter().collect()
}

/// 按关键词、出站 tag 与排序模式计算当前展示列表。
pub fn filter_and_sort(
    list: &[ConnectionView],
    query: &str,
    outbound: &str,
    sort: ConnSort,
    limit: usize,
) -> Vec<ConnectionView> {
    let kw = query.trim().to_ascii_lowercase();
    let mut out: Vec<&ConnectionView> = list
        .iter()
        .filter(|c| {
            if !outbound.is_empty() && c.outbound != outbound {
                return false;
            }
            if kw.is_empty() {
                return true;
            }
            c.host.to_ascii_lowercase().contains(&kw)
                || c.target.to_ascii_lowercase().contains(&kw)
                || c.destination_ip.to_ascii_lowercase().contains(&kw)
                || c.rule.to_ascii_lowercase().contains(&kw)
                || c.rule_payload.to_ascii_lowercase().contains(&kw)
                || c.outbound.to_ascii_lowercase().contains(&kw)
                || c.chain.to_ascii_lowercase().contains(&kw)
                || c.process.to_ascii_lowercase().contains(&kw)
                || c.network.to_ascii_lowercase().contains(&kw)
        })
        .collect();

    out.sort_by(|a, b| match sort {
        ConnSort::Time => b.start.cmp(&a.start).then_with(|| b.id.cmp(&a.id)),
        ConnSort::Total => (b.upload.saturating_add(b.download))
            .cmp(&(a.upload.saturating_add(a.download)))
            .then_with(|| b.start.cmp(&a.start)),
        ConnSort::Download => b
            .download
            .cmp(&a.download)
            .then_with(|| b.start.cmp(&a.start)),
        ConnSort::Upload => b.upload.cmp(&a.upload).then_with(|| b.start.cmp(&a.start)),
    });
    out.into_iter().take(limit).cloned().collect()
}

/// 将指定连接的目标一键写入 `rules.toml` 顶部；返回 `(规则目标, 是否已存在)`。
pub fn quick_add_rule(
    root: &Path,
    conn: &ConnectionView,
    action: RuleAction,
) -> LanpathResult<(String, bool)> {
    let raw_target = if !conn.target.is_empty() {
        conn.target.trim().to_owned()
    } else if !conn.destination_ip.is_empty() {
        conn.destination_ip.trim().to_owned()
    } else {
        conn.host.split(':').next().unwrap_or("").trim().to_owned()
    };
    if raw_target.is_empty() {
        return Err(LanpathError::Validation("缺少可用的域名或 IP 目标".into()));
    }
    let (match_type, target) = match raw_target.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => (RuleMatchType::IpCidr, format!("{ip}/32")),
        Ok(IpAddr::V6(ip)) => (RuleMatchType::IpCidr, format!("{ip}/128")),
        Err(_) => (RuleMatchType::DomainSuffix, raw_target),
    };
    let mut rules = load_rules(root)?;
    if rules
        .iter()
        .any(|r| r.match_type == match_type && r.target == target && r.action == action)
    {
        return Ok((target, true));
    }
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let min_order = rules.iter().map(|r| r.sort_order).min().unwrap_or(0);
    rules.insert(
        0,
        LocalRule {
            id: Uuid::new_v4().to_string(),
            name: String::new(),
            enabled: true,
            match_type,
            target: target.clone(),
            action,
            advanced: RuleAdvancedOptions::default(),
            note: String::new(),
            created_at: now_secs,
            sort_order: min_order.saturating_sub(1),
            builtin: false,
        },
    );
    persist_rules(root, &rules)?;
    Ok((target, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn(
        id: &str,
        host: &str,
        outbound: &str,
        up: u64,
        down: u64,
        start: u64,
    ) -> ConnectionView {
        ConnectionView {
            id: id.into(),
            host: host.into(),
            target: host.into(),
            destination_ip: "1.1.1.1".into(),
            outbound: outbound.into(),
            network: "tcp".into(),
            process: String::new(),
            chain: format!("proxy → {outbound}"),
            rule: "MATCH".into(),
            rule_payload: String::new(),
            upload: up,
            download: down,
            start,
        }
    }

    #[test]
    fn filters_outbounds_and_sorts_by_total() {
        let list = vec![
            conn("1", "a.com", "direct", 10, 20, 100),
            conn("2", "b.com", "HK-01", 500, 1000, 101),
            conn("3", "c.com", "HK-01", 50, 100, 102),
        ];
        assert_eq!(distinct_outbounds(&list), vec!["HK-01", "direct"]);
        let filtered = filter_and_sort(&list, "", "HK-01", ConnSort::Total, 50);
        assert_eq!(filtered.len(), 2);
        assert_eq!(filtered[0].id, "2");
        assert_eq!(filtered[1].id, "3");
        assert_eq!(
            filter_and_sort(&list, "", "HK-01", ConnSort::Total, 1),
            filtered[..1]
        );
        assert!(filter_and_sort(&list, "", "", ConnSort::Time, 0).is_empty());
    }
    #[test]
    fn invalid_rules_file_is_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rules.toml");
        std::fs::write(&path, "[invalid").unwrap();
        assert!(
            quick_add_rule(
                dir.path(),
                &conn("1", "a.com", "direct", 0, 0, 1),
                RuleAction::Direct
            )
            .is_err()
        );
        assert_eq!(std::fs::read_to_string(path).unwrap(), "[invalid");
    }
}
