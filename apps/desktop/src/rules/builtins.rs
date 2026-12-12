//! 内置集合仅存匹配条件。动作、排序和启停由 rules.toml 的引用规则决定。
use super::*;
use lanpath_client::{
    RuleAction, RuleMatchType,
    rulesets::{RuleSetEntry, RuleSetFormat, RuleSetManifest, RuleSetSource, RuleSetStore},
};
use serde_json::json;
use std::collections::BTreeMap;

pub(crate) const LISTS: [(&str, &str, &str); 3] = [
    ("lanpath-direct", "Direct", "direct"),
    ("lanpath-proxy", "Proxy", "proxy"),
    ("lanpath-block", "Block", "reject"),
];
pub(crate) fn index(id: &str) -> Option<usize> {
    LISTS.iter().position(|(tag, ..)| *tag == id)
}
fn invalid(msg: impl Into<String>) -> LanpathError {
    LanpathError::Validation(msg.into())
}

// sing-box 规则集源格式和 Lanpath manifest 的版本相互独立。
pub(super) fn format_version(version: &str) -> u64 {
    let mut parts = version.trim_start_matches('v').split('.');
    match (
        parts.next(),
        parts.next().and_then(|n| n.parse::<u32>().ok()),
    ) {
        (Some("1"), Some(14..)) => 5,
        (Some("1"), Some(13)) => 4,
        (Some("1"), Some(11..=12)) => 3,
        (Some("1"), Some(8..=9)) => 1,
        _ => 2,
    }
}
fn selected_version(root: &Path) -> LanpathResult<u64> {
    let current = lanpath_client::settings::load_core_settings(root)?.and_then(|s| s.current);
    Ok(current.map_or(2, |v| format_version(&v.version)))
}

#[derive(Default, Clone, PartialEq)]
struct Conditions(BTreeMap<String, Vec<Value>>);
impl Conditions {
    fn insert(&mut self, rule: &LocalRule) -> LanpathResult<bool> {
        let mut value = json!({"route":{"rules":[]}});
        apply_singbox_rules(&mut value, std::slice::from_ref(rule));
        normalize_singbox_ports(&mut value);
        let row = &value["route"]["rules"][0];
        let (field, condition) = row
            .as_object()
            .and_then(|m| {
                m.iter()
                    .find(|(k, _)| !matches!(k.as_str(), "action" | "outbound" | "rule_set"))
            })
            .ok_or_else(|| invalid("不支持的规则集条件"))?;
        // 路由格式的 port_range 已是数组，规则集需要扁平的区间列表。
        let condition = match condition {
            Value::Array(items) if items.len() == 1 => &items[0],
            other => other,
        };
        let values = self.0.entry(field.clone()).or_default();
        if values.contains(condition) {
            return Ok(false);
        }
        values.push(condition.clone());
        Ok(true)
    }
    fn source(&self, version: u64) -> LanpathResult<RuleSetSource> {
        // 不同类型独立成规则，避免把域名与进程等条件合并为 AND。
        let rules = self
            .0
            .iter()
            .map(|(key, values)| json!({(key):values}))
            .collect::<Vec<_>>();
        Ok(RuleSetSource::Manual {
            content: serde_json::to_string_pretty(&json!({"version":version,"rules":rules}))?,
        })
    }
    fn text(&self) -> LanpathResult<String> {
        let mut lines = vec![];
        for (key, values) in &self.0 {
            let kind = match key.as_str() {
                "domain" => "domain",
                "domain_suffix" => "suffix",
                "domain_keyword" => "keyword",
                "ip_cidr" => "cidr",
                "port" | "port_range" => "port",
                "process_name" => "process",
                _ => return Err(invalid("内置规则集包含未知匹配类型")),
            };
            for v in values {
                let target = if key == "port" {
                    v.as_u64().ok_or_else(|| invalid("端口无效"))?.to_string()
                } else {
                    let text = v.as_str().ok_or_else(|| invalid("匹配值无效"))?;
                    if key == "port_range" {
                        text.replace(':', "-")
                    } else {
                        text.to_owned()
                    }
                };
                lines.push(format!("{kind} {target}"));
            }
        }
        Ok(lines.join("\n"))
    }
    fn parse(text: &str, name: &str) -> LanpathResult<Self> {
        let mut out = Self::default();
        for (i, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let condition = if line.contains(char::is_whitespace) {
                line.to_owned()
            } else {
                format!("suffix {line}")
            };
            let result = syntax::parse_line(&format!("{condition} -> direct")).and_then(|r| {
                if list_for(&r) != Some(0) {
                    return Err("仅填写匹配类型和值".into());
                }
                out.insert(&r).map_err(|e| e.to_string())
            });
            result.map_err(|e| invalid(format!("{name} · {}: {e}", i + 1)))?;
        }
        Ok(out)
    }
}

pub(crate) fn list_for(rule: &LocalRule) -> Option<usize> {
    if rule.match_type == RuleMatchType::RuleSet {
        return None;
    }
    match rule.action {
        RuleAction::Direct => Some(0),
        RuleAction::Proxy => Some(1),
        RuleAction::Reject => Some(2),
        _ => None,
    }
}

fn decode(entry: &RuleSetEntry) -> LanpathResult<Conditions> {
    let RuleSetSource::Manual { content } = &entry.source else {
        return Err(invalid("内置规则集必须为本地 JSON"));
    };
    let raw: Value = serde_json::from_str(content)?;
    if !matches!(raw["version"].as_u64(), Some(1..=5))
        || raw.as_object().is_none_or(|obj| obj.len() != 2)
    {
        return Err(invalid("不支持的内置规则集版本或结构"));
    }
    let mut conditions = Conditions::default();
    for item in raw["rules"]
        .as_array()
        .ok_or_else(|| invalid("规则列表无效"))?
    {
        let (key, values) = item
            .as_object()
            .filter(|o| o.len() == 1)
            .and_then(|o| o.iter().next())
            .ok_or_else(|| invalid("内置规则集条件无效"))?;
        conditions.0.entry(key.clone()).or_default().extend(
            values
                .as_array()
                .ok_or_else(|| invalid("匹配值应为数组"))?
                .iter()
                .cloned(),
        );
    }
    conditions.text()?;
    Ok(conditions)
}

pub(crate) fn describe(entry: &RuleSetEntry) -> LanpathResult<String> {
    decode(entry)?.text()
}

fn entry_mut<'a>(
    manifest: &'a mut RuleSetManifest,
    tag: &str,
) -> LanpathResult<&'a mut RuleSetEntry> {
    manifest
        .items
        .iter_mut()
        .find(|e| e.id == tag && e.tag == tag)
        .ok_or_else(|| invalid(format!("缺少内置规则集 {tag}")))
}
fn persist(
    root: &Path,
    old: &RuleSetManifest,
    next: &RuleSetManifest,
    rules: &mut [LocalRule],
    write_rules: bool,
) -> LanpathResult<()> {
    let store = RuleSetStore::new(root.to_owned());
    let changed = old.items != next.items;
    let result = (|| {
        if changed {
            store.save_manifest(next)?
        }
        if write_rules {
            for (i, r) in rules.iter_mut().enumerate() {
                r.sort_order = i as i32;
            }
            persist_rules(root, rules)?;
        }
        Ok(())
    })();
    if result.is_err() && changed {
        store.save_manifest(old)?
    }
    result
}

/// 启动时或持有数据根业务锁时调用，已有引用保持原顺序和启停状态。
pub(crate) fn initialize(root: &Path) -> LanpathResult<(Vec<LocalRule>, RuleSetManifest)> {
    let store = RuleSetStore::new(root.to_owned());
    let old = store.load_manifest()?;
    let mut next = old.clone();
    let mut rules = load_rules(root)?;
    let version = selected_version(root)?;
    let mut added = false;
    for (tag, name, action) in LISTS {
        if let Some(r) = rules.iter().find(|r| r.id == tag) {
            if rule_line(r) != format!("ruleset {tag} -> {action}") || !syntax::editable(r) {
                return Err(invalid(format!("内置规则冲突 {tag}")));
            }
        } else {
            let mut rule = parse_lines(&format!("ruleset {tag} -> {action}"))?.remove(0);
            rule.id = tag.into();
            rules.push(rule);
            added = true;
        }
        if next.items.iter().any(|e| e.id == tag || e.tag == tag) {
            let entry = entry_mut(&mut next, tag)?;
            entry.source = decode(entry)?.source(version)?;
        } else {
            // 清单条目丢失时先找回本地文件，避免以空集合覆盖已保存的条件。
            let path = store.backing_file_path(tag, RuleSetFormat::Source);
            let source = match std::fs::read_to_string(path) {
                Ok(content) => RuleSetSource::Manual { content },
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    Conditions::default().source(version)?
                }
                Err(e) => return Err(e.into()),
            };
            let mut entry = RuleSetEntry {
                id: tag.into(),
                tag: tag.into(),
                name: name.into(),
                category: "custom".into(),
                source,
                remote_state: Default::default(),
                created_at: chrono::Utc::now().timestamp().max(0) as u64,
            };
            entry.source = decode(&entry)?.source(version)?;
            next.items.push(entry);
        }
    }
    persist(root, &old, &next, &mut rules, added)?;
    if next
        .items
        .iter()
        .any(|e| index(&e.id).is_some() && !store.has_backing_file(e))
    {
        store.sync_files(&next.items)?
    }
    Ok((rules, next))
}

fn texts(manifest: &RuleSetManifest) -> LanpathResult<[String; 3]> {
    let mut out: [String; 3] = Default::default();
    for (i, (tag, ..)) in LISTS.into_iter().enumerate() {
        let entry = manifest
            .items
            .iter()
            .find(|e| e.id == tag && e.tag == tag)
            .ok_or_else(|| invalid(format!("缺少内置规则集 {tag}")))?;
        out[i] = describe(entry)?;
    }
    Ok(out)
}

impl Rules {
    pub(crate) fn builtin_lists(&self) -> LanpathResult<[String; 3]> {
        let _guard = self.root.business_guard();
        texts(&RuleSetStore::new(self.root.path().to_owned()).load_manifest()?)
    }
    pub(crate) fn save_builtins(
        &self,
        original: &[String; 3],
        draft: [String; 3],
    ) -> LanpathResult<Vec<LocalRule>> {
        let _guard = self.root.business_guard();
        self.root.ensure_writable()?;
        let root = self.root.path();
        let old = RuleSetStore::new(root.to_owned()).load_manifest()?;
        if &texts(&old)? != original {
            return Err(invalid("规则集已变更，请重新打开"));
        }
        let mut next = old.clone();
        let version = selected_version(root)?;
        for (i, (tag, name, _)) in LISTS.into_iter().enumerate() {
            if draft[i] != original[i] {
                entry_mut(&mut next, tag)?.source =
                    Conditions::parse(&draft[i], name)?.source(version)?;
            }
        }
        let mut rules = self.read_unlocked()?;
        persist(root, &old, &next, &mut rules, false)?;
        Ok(rules)
    }

    pub(crate) fn insert_rules(
        &self,
        incoming: Vec<LocalRule>,
        first: bool,
    ) -> LanpathResult<(Vec<LocalRule>, bool)> {
        let _guard = self.root.business_guard();
        self.root.ensure_writable()?;
        let root = self.root.path();
        let (mut rules, old) = initialize(root)?;
        let mut next = old.clone();
        let version = selected_version(root)?;
        let mut separate = vec![];
        let mut grouped: [Vec<LocalRule>; 3] = Default::default();
        for rule in incoming {
            if let Some(i) = list_for(&rule) {
                grouped[i].push(rule)
            } else {
                separate.push(rule)
            }
        }
        let mut changed = !separate.is_empty();
        let write = changed;
        for (i, items) in grouped.into_iter().enumerate() {
            if items.is_empty() {
                continue;
            }
            let entry = entry_mut(&mut next, LISTS[i].0)?;
            let mut set = decode(entry)?;
            for r in items {
                changed |= set.insert(&r)?;
            }
            entry.source = set.source(version)?;
        }
        let at = if first { 0 } else { rules.len() };
        rules.splice(at..at, separate);
        persist(root, &old, &next, &mut rules, write)?;
        Ok((rules, changed))
    }
}

pub(super) fn conditions(entry: &RuleSetEntry) -> LanpathResult<BTreeMap<String, Vec<Value>>> {
    Ok(decode(entry)?.0)
}
