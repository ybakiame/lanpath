//! 从已保存设置生成离线分流预估，运行中连接单独展示。
mod probe;
#[cfg(test)]
mod tests;
use super::Rules;
use lanpath_client::{
    LocalRule,
    rulesets::{
        RuleSetGroup, RuleSetStore, collect_referenced_rule_set_tags, expand_rule_set_groups,
    },
    singbox_overwrite::{SingboxOverwriteStore, SingboxSliceKind},
};
use lanpath_common::LanpathResult;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Default)]
pub(crate) struct Decision {
    pub index: Option<usize>,
    pub via: String,
    pub matched: String,
    pub uncertain: usize,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RuleTrace {
    pub target: String,
    pub mode: String,
    pub route: Decision,
    pub dns: Decision,
    pub dns_address: String,
    pub dns_detour: String,
    pub local_count: usize,
    pub order: Vec<String>,
    pub fallback: String,
    pub skipped_groups: usize,
    pub warnings: Vec<(usize, usize, bool)>,
    pub unavailable: Vec<String>,
    pub unused: Vec<String>,
    pub live: Option<String>,
}

fn rows(section: &Value) -> &[Value] {
    section["rules"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
}

fn strings(value: &Value) -> Vec<&str> {
    match value {
        Value::String(v) => vec![v],
        Value::Array(v) => v.iter().filter_map(Value::as_str).collect(),
        _ => vec![],
    }
}

fn destination(rule: &Value) -> Option<&str> {
    match rule
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("route")
    {
        "reject" => Some("reject"),
        "route" => rule["outbound"]
            .as_str()
            .or_else(|| rule["server"].as_str()),
        _ => None,
    }
}

fn description(rule: &Value) -> String {
    for key in [
        "rule_set",
        "domain",
        "domain_suffix",
        "domain_keyword",
        "ip_cidr",
        "clash_mode",
        "process_name",
        "port",
    ] {
        if let Some(value) = rule.get(key) {
            let values = strings(value);
            let label = if values.is_empty() {
                value.to_string()
            } else {
                values.join(", ")
            };
            let invert = if rule["invert"] == true { "!" } else { "" };
            return format!("{invert}{key} · {label}");
        }
    }
    rule["action"].as_str().unwrap_or("…").to_owned()
}

// 仅比较无附加条件的终结规则。分组成员按 OR 匹配，后续子集也会被遮挡。
fn conflicts(route: &Value) -> Vec<(usize, usize, bool)> {
    let mut previous = HashMap::new();
    let mut warnings = vec![];
    for (i, rule) in rows(route).iter().enumerate() {
        let Some(dest) = destination(rule) else {
            continue;
        };
        if !simple(rule) || rule["invert"] == true {
            continue;
        }
        let keys: Vec<_> = if rule.get("rule_set").is_some() {
            strings(&rule["rule_set"])
                .into_iter()
                .map(|s| format!("@{s}"))
                .collect()
        } else {
            vec![description(rule)]
        };
        let earlier = keys
            .iter()
            .filter_map(|k| previous.get(k))
            .collect::<Vec<_>>();
        if let Some(&&(index, prior)) = earlier.first()
            && earlier.len() == keys.len()
            && earlier.iter().all(|x| x.0 == index)
        {
            warnings.push((index + 1, i + 1, prior == dest));
        }
        for key in keys {
            previous.entry(key).or_insert((i, dest));
        }
    }
    warnings
}

struct Plan {
    config: Value,
    local_count: usize,
    skipped_groups: usize,
}

impl Plan {
    fn new(local: &[LocalRule], mut config: Value, groups: &[RuleSetGroup]) -> Self {
        let mut custom = json!({"route":{"rules":[]}});
        super::apply_singbox_rules(&mut custom, local);
        let skipped_groups = expand_rule_set_groups(&mut custom, groups).len()
            + expand_rule_set_groups(&mut config, groups).len();
        let mut list = rows(&custom["route"]).to_vec();
        let local_count = list.len();
        list.extend_from_slice(rows(&config["route"]));
        config["route"]["rules"] = Value::Array(list);
        if let Some(last) = custom.pointer("/route/final") {
            config["route"]["final"] = last.clone();
        }
        Self {
            config,
            local_count,
            skipped_groups,
        }
    }
}

pub(crate) fn conflict_count(
    local: &[LocalRule],
    route: &[Value],
    groups: &[RuleSetGroup],
) -> usize {
    let plan = Plan::new(local, json!({"route":{"rules":route}}), groups);
    conflicts(&plan.config["route"]).len()
}

impl Rules {
    fn policy_unlocked(&self) -> LanpathResult<(Vec<LocalRule>, Value)> {
        let store = SingboxOverwriteStore::new(self.root.path().to_owned());
        let mut config = store.load_value(SingboxSliceKind::Route)?;
        config["dns"] = store.load_value(SingboxSliceKind::Dns)?["dns"].clone();
        Ok((self.read_unlocked()?, config))
    }

    pub(crate) fn policy(&self) -> LanpathResult<(Vec<LocalRule>, Value)> {
        let _guard = self.root.business_guard();
        self.policy_unlocked()
    }

    pub(crate) async fn inspect(&self, target: String) -> LanpathResult<RuleTrace> {
        let root = self.root.path();
        let _activity = self.root.activity().read().await;
        let (plan, settings, manifest) = {
            let _guard = self.root.business_guard();
            let (local, config) = self.policy_unlocked()?;
            let manifest = RuleSetStore::new(root.to_owned()).load_manifest()?;
            let mut plan = Plan::new(&local, config, &manifest.groups);
            super::dns::align(&mut plan.config, &manifest.items)?;
            (
                plan,
                crate::request_settings::load_request_config(root)?,
                manifest,
            )
        };
        let referenced = collect_referenced_rule_set_tags(&plan.config);
        let mut unused = manifest
            .items
            .iter()
            .filter(|e| !referenced.contains(&e.tag))
            .map(|e| e.tag.clone())
            .collect::<Vec<_>>();
        unused.sort();
        let mut hits = HashMap::new();
        for entry in &manifest.items {
            if super::builtins::index(&entry.id).is_none() || !referenced.contains(&entry.tag) {
                continue;
            }
            let lanpath_client::rulesets::RuleSetSource::Manual { content } = &entry.source else {
                continue;
            };
            let source: Value = serde_json::from_str(content)?;
            let conditions = rows(&source);
            let decisions: Vec<_> = conditions
                .iter()
                .map(|r| matches_target(r, &target, "rule", &hits))
                .collect();
            let matched = decisions.iter().flatten().any(|(yes, _)| *yes);
            if matched || decisions.iter().all(Option::is_some) {
                hits.insert(entry.tag.clone(), matched);
            }
        }
        let remaining = referenced
            .iter()
            .filter(|t| !hits.contains_key(*t))
            .cloned()
            .collect();
        hits.extend(probe::lookup(root, &settings, &manifest.items, &remaining, &target).await);
        let mut unavailable = referenced
            .iter()
            .filter(|tag| !hits.contains_key(*tag))
            .cloned()
            .collect::<Vec<_>>();
        unavailable.sort();
        let mode = settings.normalized_rule_mode();
        let route_section = &plan.config["route"];
        let dns_section = &plan.config["dns"];
        let route = if mode == "rule" {
            decide(route_section, &target, mode, &hits)
        } else {
            Decision {
                via: mode.to_owned(),
                matched: format!("clash_mode · {mode}"),
                ..Default::default()
            }
        };
        let dns = decide(dns_section, &target, mode, &hits);
        let server = dns_section["servers"]
            .as_array()
            .and_then(|s| s.iter().find(|s| s["tag"] == dns.via));
        let field = |key: &str| {
            server
                .and_then(|s| s[key].as_str())
                .unwrap_or_default()
                .to_string()
        };
        let live = if let Some(runtime) = crate::core_runtime::CoreRuntime::cached(root) {
            tokio::time::timeout(Duration::from_secs(2), runtime.active_connections())
                .await
                .ok()
                .flatten()
                .and_then(|list| {
                    list.connections
                        .into_iter()
                        .filter(|c| {
                            c.target.eq_ignore_ascii_case(&target)
                                || c.host.eq_ignore_ascii_case(&target)
                        })
                        .max_by_key(|c| c.start)
                })
                .map(|c| {
                    [c.rule, c.rule_payload, c.outbound]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · ")
                })
        } else {
            None
        };
        Ok(RuleTrace {
            target,
            mode: mode.to_owned(),
            route,
            dns,
            dns_address: field("server"),
            dns_detour: field("detour"),
            local_count: plan.local_count,
            skipped_groups: plan.skipped_groups,
            fallback: route_section["final"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            order: rows(route_section)
                .iter()
                .map(|r| format!("{} → {}", description(r), destination(r).unwrap_or("…")))
                .collect(),
            warnings: conflicts(route_section),
            unavailable,
            unused,
            live,
        })
    }
}

fn simple(rule: &Value) -> bool {
    let Some(obj) = rule.as_object() else {
        return false;
    };
    let mut count = 0;
    for k in obj.keys() {
        match k.as_str() {
            "action" | "server" | "outbound" | "invert" => (),
            "domain" | "domain_suffix" | "domain_keyword" | "ip_cidr" | "rule_set"
            | "clash_mode" => count += 1,
            _ => return false,
        }
    }
    count == 1
}

fn matches_target(
    rule: &Value,
    target: &str,
    mode: &str,
    hits: &HashMap<String, bool>,
) -> Option<(bool, String)> {
    if !simple(rule) {
        return None;
    }
    let mut matched = description(rule);
    let yes = if rule.get("rule_set").is_some() {
        let tags = strings(&rule["rule_set"]);
        if let Some(tag) = tags.iter().find(|t| hits.get(**t) == Some(&true)) {
            matched = tag.to_string();
            true
        } else if tags.is_empty()
            || tags.iter().any(|t| {
                !hits.contains_key(*t)
                    || (t.starts_with("geoip-") && target.parse::<std::net::IpAddr>().is_err())
            })
        {
            return None;
        } else {
            false
        }
    } else if let Some(value) = rule.get("ip_cidr") {
        let ip = target.parse().ok()?;
        strings(value).iter().any(|v| in_cidr(ip, v))
    } else {
        strings(&rule["clash_mode"]).contains(&mode)
            || strings(&rule["domain"])
                .iter()
                .any(|d| target.eq_ignore_ascii_case(d))
            || strings(&rule["domain_suffix"]).iter().any(|d| {
                let suffix = d.trim_start_matches('.').to_ascii_lowercase();
                target == suffix || target.ends_with(&format!(".{suffix}"))
            })
            || strings(&rule["domain_keyword"])
                .iter()
                .any(|d| target.contains(&d.to_ascii_lowercase()))
    };
    Some((yes != (rule["invert"] == true), matched))
}

fn decide(section: &Value, target: &str, mode: &str, hits: &HashMap<String, bool>) -> Decision {
    let mut decision = Decision::default();
    for (i, rule) in rows(section).iter().enumerate() {
        let Some(via) = destination(rule) else {
            if !matches!(
                rule["action"].as_str(),
                Some("sniff" | "resolve" | "route-options")
            ) {
                decision.uncertain += 1;
            }
            continue;
        };
        match matches_target(rule, target, mode, hits) {
            Some((true, matched)) => {
                return Decision {
                    via: via.to_owned(),
                    matched,
                    index: Some(i + 1),
                    ..decision
                };
            }
            None => decision.uncertain += 1,
            _ => (),
        }
    }
    decision.via = section["final"].as_str().unwrap_or_default().to_string();
    decision
}
fn in_cidr(ip: std::net::IpAddr, target: &str) -> bool {
    let Some((base, prefix)) = target.split_once('/') else {
        return false;
    };
    let (Ok(base), Ok(prefix)) = (base.parse::<std::net::IpAddr>(), prefix.parse::<u32>()) else {
        return false;
    };
    match (ip, base) {
        (std::net::IpAddr::V4(ip), std::net::IpAddr::V4(base)) if prefix <= 32 => {
            let mask = u32::MAX.checked_shl(32 - prefix).unwrap_or(0);
            u32::from(ip) & mask == u32::from(base) & mask
        }
        (std::net::IpAddr::V6(ip), std::net::IpAddr::V6(base)) if prefix <= 128 => {
            let mask = u128::MAX.checked_shl(128 - prefix).unwrap_or(0);
            u128::from(ip) & mask == u128::from(base) & mask
        }
        _ => false,
    }
}

#[cfg(test)]
pub(super) fn local(rules: &[LocalRule], target: &str) -> Decision {
    let plan = Plan::new(rules, json!({"route":{"rules":[]}}), &[]);
    decide(&plan.config["route"], target, "rule", &HashMap::new())
}
