//! One manual source file and one sortable rule per populated domain list.
use super::*;
use lanpath_client::{
    rules::RuleMatchType,
    rulesets::{
        RuleSetEntry, RuleSetManifest, RuleSetSource, RuleSetStore,
        collect_referenced_rule_set_tags,
    },
    singbox_overwrite::{SingboxOverwriteStore, SingboxSliceKind},
};
use serde_json::json;

pub(crate) const LISTS: [(&str, &str, &str); 3] = [
    ("lanpath-domains-direct", "Direct", "direct"),
    ("lanpath-domains-proxy", "Proxy", "proxy"),
    ("lanpath-domains-block", "Block", "reject"),
];
pub(crate) fn index(id: &str) -> Option<usize> {
    LISTS.iter().position(|(tag, ..)| *tag == id)
}
fn invalid(msg: impl Into<String>) -> LanpathError {
    LanpathError::Validation(msg.into())
}

fn parse(name: &str, text: &str) -> LanpathResult<Vec<String>> {
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    for (i, line) in text.lines().enumerate() {
        let raw = line.trim();
        if raw.is_empty() {
            continue;
        }
        let value = syntax::normalize_domain(raw)
            .map_err(|e| invalid(format!("{name} · {}: {e}", i + 1)))?;
        if value.parse::<std::net::IpAddr>().is_ok() {
            return Err(invalid(format!("{name} · {}: 请输入域名", i + 1)));
        }
        if seen.insert(value.clone()) {
            out.push(value)
        }
    }
    Ok(out)
}
fn source(values: &[String]) -> Value {
    json!({"version":2,"rules":[{"domain_suffix":values}]})
}

fn read(manifest: &RuleSetManifest, rules: &[LocalRule]) -> LanpathResult<[String; 3]> {
    let mut texts: [String; 3] = Default::default();
    for (i, (tag, name, action)) in LISTS.into_iter().enumerate() {
        let conflict = || invalid(format!("{name} 清单与现有规则或规则集冲突"));
        let rule = rules.iter().find(|r| r.id == tag);
        let Some(entry) = manifest.items.iter().find(|e| e.id == tag || e.tag == tag) else {
            if rule.is_some() {
                return Err(conflict());
            }
            continue;
        };
        if entry.tag != tag
            || entry.id != tag
            || rule.is_none_or(|r| {
                rule_line(r) != format!("ruleset {tag} -> {action}") || !syntax::editable(r)
            })
        {
            return Err(conflict());
        }
        let RuleSetSource::Manual { content } = &entry.source else {
            return Err(conflict());
        };
        let raw: Value = serde_json::from_str(content)?;
        let values: Vec<String> = serde_json::from_value(raw["rules"][0]["domain_suffix"].clone())?;
        if raw != source(&values) {
            return Err(conflict());
        }
        texts[i] = values.join("\n");
    }
    Ok(texts)
}

impl Rules {
    pub(crate) fn domain_lists(&self) -> LanpathResult<[String; 3]> {
        let _guard = self.root.business_guard();
        read(
            &RuleSetStore::new(self.root.path().to_owned()).load_manifest()?,
            &self.read_unlocked()?,
        )
    }

    fn ensure_unused(
        &self,
        tag: &str,
        rules: &[LocalRule],
        manifest: &RuleSetManifest,
    ) -> LanpathResult<()> {
        let store = SingboxOverwriteStore::new(self.root.path().to_owned());
        let mut config = store.load_value(SingboxSliceKind::Route)?;
        config["dns"] = store.load_value(SingboxSliceKind::Dns)?["dns"].clone();
        if collect_referenced_rule_set_tags(&config).contains(tag)
            || manifest
                .groups
                .iter()
                .any(|g| g.member_tags.iter().any(|t| t == tag))
            || rules.iter().any(|r| {
                r.id != tag
                    && r.match_type == RuleMatchType::RuleSet
                    && r.target.split(',').any(|t| t.trim() == tag)
            })
        {
            return Err(invalid(format!("{tag} 仍被其他规则或分组引用")));
        }
        Ok(())
    }

    pub(crate) fn save_domains(
        &self,
        original: &[String; 3],
        draft: [String; 3],
    ) -> LanpathResult<Vec<LocalRule>> {
        let _guard = self.root.business_guard();
        self.root.ensure_writable()?;
        let store = RuleSetStore::new(self.root.path().to_owned());
        let old = store.load_manifest()?;
        let mut next = old.clone();
        let mut rules = self.read_unlocked()?;
        if &read(&old, &rules)? != original {
            return Err(invalid("清单已变更，请重新打开"));
        }
        for (i, (tag, name, action)) in LISTS.into_iter().enumerate() {
            if original[i] == draft[i] {
                continue;
            }
            let values = parse(name, &draft[i])?;
            if values.is_empty() {
                self.ensure_unused(tag, &rules, &old)?;
                next.items.retain(|e| e.id != tag);
                rules.retain(|r| r.id != tag);
                continue;
            }
            let source = RuleSetSource::Manual {
                content: serde_json::to_string_pretty(&source(&values))?,
            };
            if let Some(entry) = next.items.iter_mut().find(|e| e.id == tag) {
                entry.source = source;
            } else {
                let mut rule = parse_lines(&format!("ruleset {tag} -> {action}"))?.remove(0);
                rule.id = tag.into();
                next.items.push(RuleSetEntry {
                    id: tag.into(),
                    tag: tag.into(),
                    name: name.into(),
                    category: "custom".into(),
                    source,
                    remote_state: Default::default(),
                    created_at: rule.created_at,
                });
                rules.push(rule);
            }
        }
        for (i, r) in rules.iter_mut().enumerate() {
            r.sort_order = i as i32;
        }
        if next.items != old.items
            && let Err(e) = store
                .save_manifest(&next)
                .and_then(|()| self.write_unlocked(&rules))
        {
            store.save_manifest(&old)?;
            return Err(e);
        }
        Ok(rules)
    }
}
