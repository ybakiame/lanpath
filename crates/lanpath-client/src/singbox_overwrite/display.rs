//! sing-box 覆写切片的可读性摘要解析与节点筛选预览辅助（供桌面端与移动端共用）。

use serde_json::Value;

use crate::rulesets::{RuleSetEntry, RuleSetGroup};

use super::{NODES_PLACEHOLDER, NodeFilterSpec};

/// 路由 / DNS 规则匹配的语义类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleMatchKind {
    RuleGroup,
    RuleSet,
    ClashMode,
    Protocol,
    Domain,
    Ip,
    Custom,
}

/// 一条 sing-box 规则的结构化人类可读摘要。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedRuleSummary {
    pub kind: RuleMatchKind,
    pub primary: String,
    pub detail: Option<String>,
    pub target: String,
    pub editable_ruleset: Option<String>,
    pub is_system_mode: bool,
}

/// 解析 `route.rules` 单条记录为结构化摘要（不吐出原始 JSON）。
#[must_use]
pub fn parse_route_rule_summary(rule: &Value) -> ParsedRuleSummary {
    let target = rule
        .get("outbound")
        .and_then(Value::as_str)
        .or_else(|| rule.get("action").and_then(Value::as_str))
        .unwrap_or("—")
        .to_owned();
    parse_rule_body(rule, target)
}

/// 解析 `dns.rules` 单条记录为结构化摘要（含 `clash_mode` 等内置系统联动规则）。
#[must_use]
pub fn parse_dns_rule_summary(rule: &Value) -> ParsedRuleSummary {
    let target = rule
        .get("server")
        .and_then(Value::as_str)
        .or_else(|| rule.get("action").and_then(Value::as_str))
        .unwrap_or("—")
        .to_owned();
    parse_rule_body(rule, target)
}

fn parse_rule_body(rule: &Value, target: String) -> ParsedRuleSummary {
    if let Some(mode) = rule.get("clash_mode").and_then(Value::as_str) {
        return ParsedRuleSummary {
            kind: RuleMatchKind::ClashMode,
            primary: mode.to_owned(),
            detail: None,
            target,
            editable_ruleset: None,
            is_system_mode: true,
        };
    }
    if let Some(rs) = rule.get("rule_set") {
        let (kind, primary, editable) = match rs {
            Value::String(s) => {
                let kind = if s.starts_with('@') {
                    RuleMatchKind::RuleGroup
                } else {
                    RuleMatchKind::RuleSet
                };
                (kind, s.clone(), Some(s.clone()))
            }
            Value::Array(arr) => {
                let tokens: Vec<&str> = arr.iter().filter_map(Value::as_str).collect();
                let kind = if tokens.len() == 1 && tokens[0].starts_with('@') {
                    RuleMatchKind::RuleGroup
                } else {
                    RuleMatchKind::RuleSet
                };
                let joined = if tokens.is_empty() {
                    "rule_set".to_owned()
                } else {
                    tokens.join(", ")
                };
                let editable = (tokens.len() == 1).then(|| tokens[0].to_owned());
                (kind, joined, editable)
            }
            _ => (RuleMatchKind::Custom, "rule_set".to_owned(), None),
        };
        return ParsedRuleSummary {
            kind,
            primary,
            detail: None,
            target,
            editable_ruleset: editable,
            is_system_mode: false,
        };
    }
    if let Some(proto) = rule.get("protocol") {
        return ParsedRuleSummary {
            kind: RuleMatchKind::Protocol,
            primary: summarize_scalar_or_list(proto),
            detail: None,
            target,
            editable_ruleset: None,
            is_system_mode: false,
        };
    }
    if let Some(domain) = rule
        .get("domain_suffix")
        .or_else(|| rule.get("domain"))
        .or_else(|| rule.get("domain_keyword"))
        .or_else(|| rule.get("domain_regex"))
    {
        return ParsedRuleSummary {
            kind: RuleMatchKind::Domain,
            primary: summarize_scalar_or_list(domain),
            detail: None,
            target,
            editable_ruleset: None,
            is_system_mode: false,
        };
    }
    if rule.get("ip_is_private").and_then(Value::as_bool) == Some(true) {
        return ParsedRuleSummary {
            kind: RuleMatchKind::Ip,
            primary: "ip_is_private".to_owned(),
            detail: None,
            target,
            editable_ruleset: None,
            is_system_mode: false,
        };
    }
    if let Some(cidr) = rule.get("ip_cidr").or_else(|| rule.get("source_ip_cidr")) {
        return ParsedRuleSummary {
            kind: RuleMatchKind::Ip,
            primary: summarize_scalar_or_list(cidr),
            detail: None,
            target,
            editable_ruleset: None,
            is_system_mode: false,
        };
    }
    let keys = rule
        .as_object()
        .map(|obj| {
            obj.keys()
                .filter(|k| !matches!(k.as_str(), "outbound" | "server" | "action"))
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "rule".to_owned());
    ParsedRuleSummary {
        kind: RuleMatchKind::Custom,
        primary: keys,
        detail: None,
        target,
        editable_ruleset: None,
        is_system_mode: false,
    }
}

fn summarize_scalar_or_list(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Array(arr) => {
            let items: Vec<&str> = arr.iter().filter_map(Value::as_str).collect();
            if items.len() <= 2 {
                items.join(", ")
            } else {
                format!("{}, {} (+{})", items[0], items[1], items.len() - 2)
            }
        }
        _ => value.to_string(),
    }
}

/// 根据本地受管规则集清单，将 `@分组` 或单个 `tag` 解析为可选的友好名称。
#[must_use]
pub fn resolve_ruleset_display_name(
    token: &str,
    items: &[RuleSetEntry],
    groups: &[RuleSetGroup],
) -> Option<String> {
    let trimmed = token.trim();
    if let Some(group_tag) = trimmed.strip_prefix('@') {
        groups
            .iter()
            .find(|g| g.tag.eq_ignore_ascii_case(group_tag))
            .map(|g| g.name.clone())
            .filter(|name| !name.trim().is_empty())
    } else {
        items
            .iter()
            .find(|it| it.tag.eq_ignore_ascii_case(trimmed))
            .map(|it| it.name.clone())
            .filter(|name| !name.trim().is_empty())
    }
}

/// 将 sing-box DNS 上游 `type` 映射为紧凑可读协议标签。
#[must_use]
pub fn dns_protocol_label(server_type: &str) -> &'static str {
    match server_type {
        "https" => "DoH",
        "h3" => "DoH3",
        "tls" => "DoT",
        "quic" => "DoQ",
        "udp" => "UDP",
        "tcp" => "TCP",
        "local" => "System",
        _ => "DNS",
    }
}

/// 判断是否为系统内置只读基础出站（`direct` / `block`），供 UI 与策略分组列表隔离。
#[must_use]
pub fn is_builtin_base_outbound(item: &Value) -> bool {
    matches!(
        item.get("type").and_then(Value::as_str),
        Some("direct" | "block")
    )
}

/// 计算策略分组对 `$nodes` 的实际命中数及前 3 个样本节点名；未启用 `$nodes` 返回 `None`。
#[must_use]
pub fn match_outbound_nodes(item: &Value, cached_nodes: &[String]) -> Option<(usize, Vec<String>)> {
    let has_nodes = item
        .get("outbounds")
        .and_then(Value::as_array)
        .is_some_and(|arr| arr.iter().any(|v| v.as_str() == Some(NODES_PLACEHOLDER)));
    if !has_nodes {
        return None;
    }
    let filter = item
        .as_object()
        .and_then(|o| NodeFilterSpec::from_outbound_map(o).ok().flatten())
        .unwrap_or_default();
    let Ok(compiled) = filter.compile() else {
        return Some((0, Vec::new()));
    };
    let mut count = 0usize;
    let mut samples = Vec::new();
    for node in cached_nodes {
        if compiled.matches(node) {
            count += 1;
            if samples.len() < 3 {
                samples.push(node.clone());
            }
        }
    }
    Some((count, samples))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn parse_route_and_dns_rules_distinguishes_groups_sets_and_clash_mode() {
        let group_route = json!({ "rule_set": "@direct", "outbound": "direct" });
        let parsed = parse_route_rule_summary(&group_route);
        assert_eq!(parsed.kind, RuleMatchKind::RuleGroup);
        assert_eq!(parsed.primary, "@direct");
        assert_eq!(parsed.target, "direct");
        assert_eq!(parsed.editable_ruleset.as_deref(), Some("@direct"));
        assert!(!parsed.is_system_mode);

        let block_route = json!({ "rule_set": "geosite-category-ads-all", "action": "reject" });
        let parsed_block = parse_route_rule_summary(&block_route);
        assert_eq!(parsed_block.kind, RuleMatchKind::RuleSet);
        assert_eq!(parsed_block.target, "reject");

        let mode_dns = json!({ "clash_mode": "direct", "server": "local" });
        let parsed_dns = parse_dns_rule_summary(&mode_dns);
        assert_eq!(parsed_dns.kind, RuleMatchKind::ClashMode);
        assert_eq!(parsed_dns.primary, "direct");
        assert_eq!(parsed_dns.target, "local");
        assert!(parsed_dns.is_system_mode);
        assert!(parsed_dns.editable_ruleset.is_none());

        let custom = json!({ "inbound": ["tun-in"], "outbound": "proxy" });
        let parsed_custom = parse_route_rule_summary(&custom);
        assert_eq!(parsed_custom.kind, RuleMatchKind::Custom);
        assert_eq!(parsed_custom.primary, "inbound");
    }

    #[test]
    fn protocol_labels_builtin_outbounds_and_node_samples_behave_accurately() {
        assert_eq!(dns_protocol_label("https"), "DoH");
        assert_eq!(dns_protocol_label("tls"), "DoT");
        assert_eq!(dns_protocol_label("udp"), "UDP");
        assert!(is_builtin_base_outbound(
            &json!({ "type": "direct", "tag": "direct" })
        ));
        assert!(is_builtin_base_outbound(
            &json!({ "type": "block", "tag": "block" })
        ));
        assert!(!is_builtin_base_outbound(
            &json!({ "type": "selector", "tag": "proxy" })
        ));

        let group = json!({
            "type": "urltest",
            "tag": "HK",
            "outbounds": ["$nodes"],
            "_filter": { "include": "HK|香港" }
        });
        let nodes = vec![
            "HK-01".to_owned(),
            "HK-02".to_owned(),
            "HK-03".to_owned(),
            "HK-04".to_owned(),
            "US-01".to_owned(),
        ];
        let (count, samples) = match_outbound_nodes(&group, &nodes).unwrap();
        assert_eq!(count, 4);
        assert_eq!(samples, vec!["HK-01", "HK-02", "HK-03"]);
    }
}
