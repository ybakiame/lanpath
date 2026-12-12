//! 仅在合成和诊断时补齐默认 DNS。保留模式规则和用户手写的 DNS 策略。
use super::builtins;
use lanpath_client::{
    rulesets::RuleSetEntry,
    singbox_overwrite::{SingboxSliceKind, default_slice_value},
};
use lanpath_common::LanpathResult;
use serde_json::{Value, json};

fn domain_field(field: &str) -> bool {
    matches!(field, "domain" | "domain_suffix" | "domain_keyword")
}

pub(crate) fn align(config: &mut Value, entries: &[RuleSetEntry]) -> LanpathResult<()> {
    if config["dns"] != default_slice_value(SingboxSliceKind::Dns)["dns"] {
        return Ok(());
    }
    let mut additions = Vec::new();
    for row in config["route"]["rules"].as_array().into_iter().flatten() {
        let Some(fields) = row.as_object() else {
            continue;
        };
        let action = match (
            row.get("action").and_then(Value::as_str),
            row["outbound"].as_str(),
        ) {
            (None | Some("route"), Some("direct")) => json!({"action":"route","server":"local"}),
            (None | Some("route"), Some("proxy")) => json!({"action":"route","server":"proxy"}),
            (Some("reject"), None) => json!({"action":"reject"}),
            _ => continue,
        };
        // 不把端口、进程、反选等限制丢掉后再扩大匹配范围。
        let mut conditions = fields
            .iter()
            .filter(|(k, _)| !matches!(k.as_str(), "action" | "outbound"));
        let (Some((field, value)), None) = (conditions.next(), conditions.next()) else {
            continue;
        };
        let mut append = |key: &str, values: Value| {
            let mut rule = action.clone();
            rule[key] = values;
            additions.push(rule);
        };
        if domain_field(field) {
            append(field, value.clone());
        } else if field == "rule_set" {
            let tags = value
                .as_array()
                .map_or(std::slice::from_ref(value), Vec::as_slice);
            for tag in tags.iter().filter_map(Value::as_str) {
                if tag.starts_with("geosite-") {
                    append("rule_set", json!(tag));
                } else if builtins::index(tag).is_some()
                    && let Some(entry) = entries.iter().find(|e| e.id == tag && e.tag == tag)
                {
                    for (key, values) in builtins::conditions(entry)? {
                        if domain_field(&key) && !values.is_empty() {
                            append(&key, Value::Array(values));
                        }
                    }
                }
            }
        }
    }
    if let Some(rules) = config["dns"]["rules"].as_array_mut() {
        rules.extend(additions);
    }
    Ok(())
}

#[test]
fn only_default_dns_follows_simple_domain_routes_in_order() {
    let mut config = default_slice_value(SingboxSliceKind::Dns);
    config["route"] = json!({"rules":[
        {"domain":"except.cn","outbound":"proxy"},
        {"domain":"conditional.cn","port":443,"outbound":"direct"},
        {"rule_set":"geosite-other","invert":true,"outbound":"direct"},
        {"rule_set":["geoip-cn","geosite-cn"],"outbound":"direct"},
        {"rule_set":"geosite-ads","action":"reject"}
    ]});
    align(&mut config, &[]).unwrap();
    let rules = config["dns"]["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 5);
    assert_eq!(rules[0]["clash_mode"], "direct");
    assert_eq!(rules[1]["clash_mode"], "global");
    assert_eq!(rules[2]["server"], "proxy");
    assert_eq!(rules[3]["rule_set"], "geosite-cn");
    assert_eq!(rules[3]["server"], "local");
    assert_eq!(rules[4]["action"], "reject");
    let manual = config.clone();
    align(&mut config, &[]).unwrap();
    assert_eq!(config, manual);
}
