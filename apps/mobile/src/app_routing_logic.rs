//! Android 应用包名分流的纯筛选、排序与 `rules.toml` 持久化逻辑。

use std::collections::HashMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use lanpath_client::rules::{
    LocalRule, RuleAction, RuleAdvancedOptions, RuleMatchType, load_rules, persist_rules,
};
use lanpath_common::LanpathResult;
use uuid::Uuid;

use crate::platform::InstalledApp;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppChoice {
    Default,
    Proxy,
    Direct,
    Reject,
}

pub fn filter_visible_apps(
    installed: Vec<InstalledApp>,
    actions: &HashMap<String, AppChoice>,
    keyword: &str,
    show_system: bool,
    only_configured: bool,
    limit: usize,
) -> Vec<InstalledApp> {
    let kw = keyword.trim().to_ascii_lowercase();
    let mut list = installed;
    for pkg in actions.keys() {
        if !list.iter().any(|a| a.package_name == *pkg) {
            list.push(InstalledApp {
                package_name: pkg.clone(),
                label: pkg.clone(),
                is_system: false,
            });
        }
    }
    list.retain(|item| {
        let configured = actions.contains_key(&item.package_name);
        if only_configured && !configured {
            return false;
        }
        if !show_system && item.is_system && !configured {
            return false;
        }
        if kw.is_empty() {
            return true;
        }
        item.label.to_ascii_lowercase().contains(&kw)
            || item.package_name.to_ascii_lowercase().contains(&kw)
    });
    list.sort_by(|a, b| {
        let ca = actions.contains_key(&a.package_name);
        let cb = actions.contains_key(&b.package_name);
        cb.cmp(&ca)
            .then_with(|| a.is_system.cmp(&b.is_system))
            .then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase()))
    });
    list.truncate(limit);
    list
}

fn app_match_type() -> RuleMatchType {
    #[cfg(target_os = "android")]
    {
        RuleMatchType::AppPackage
    }
    #[cfg(not(target_os = "android"))]
    {
        RuleMatchType::ProcessName
    }
}

pub fn load_app_action_map(root: &Path) -> HashMap<String, AppChoice> {
    let kind = app_match_type();
    let mut map = HashMap::new();
    for rule in load_rules(root).unwrap_or_default() {
        if rule.enabled && rule.match_type == kind {
            let choice = match rule.action {
                RuleAction::Proxy | RuleAction::Outbound { .. } => AppChoice::Proxy,
                RuleAction::Direct => AppChoice::Direct,
                RuleAction::Reject => AppChoice::Reject,
            };
            map.insert(rule.target, choice);
        }
    }
    map
}

pub fn persist_app_choice(
    root: &Path,
    pkg: &str,
    label: &str,
    choice: AppChoice,
) -> LanpathResult<HashMap<String, AppChoice>> {
    let kind = app_match_type();
    let mut rules = load_rules(root)?;
    rules.retain(|r| !(r.match_type == kind && r.target == pkg));
    if let Some(action) = match choice {
        AppChoice::Default => None,
        AppChoice::Proxy => Some(RuleAction::Proxy),
        AppChoice::Direct => Some(RuleAction::Direct),
        AppChoice::Reject => Some(RuleAction::Reject),
    } {
        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let min_order = rules.iter().map(|r| r.sort_order).min().unwrap_or(0);
        rules.insert(
            0,
            LocalRule {
                id: Uuid::new_v4().to_string(),
                name: label.to_owned(),
                enabled: true,
                match_type: kind,
                target: pkg.to_owned(),
                action,
                advanced: RuleAdvancedOptions::default(),
                note: String::new(),
                created_at: now_secs,
                sort_order: min_order.saturating_sub(1),
                builtin: false,
            },
        );
    }
    persist_rules(root, &rules)?;
    Ok(load_app_action_map(root))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persist_and_clear_app_choice_roundtrips_rules_toml() {
        let dir = tempfile::tempdir().unwrap();
        let map =
            persist_app_choice(dir.path(), "com.example.chat", "Chat", AppChoice::Direct).unwrap();
        assert_eq!(map.get("com.example.chat"), Some(&AppChoice::Direct));

        let map =
            persist_app_choice(dir.path(), "com.example.chat", "Chat", AppChoice::Proxy).unwrap();
        assert_eq!(map.get("com.example.chat"), Some(&AppChoice::Proxy));
        assert_eq!(load_rules(dir.path()).unwrap().len(), 1);

        let map =
            persist_app_choice(dir.path(), "com.example.chat", "Chat", AppChoice::Default).unwrap();
        assert!(map.is_empty());
        assert!(load_rules(dir.path()).unwrap().is_empty());
    }
    #[test]
    fn invalid_rules_file_is_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rules.toml");
        std::fs::write(&path, "[invalid").unwrap();
        assert!(
            persist_app_choice(dir.path(), "com.example.chat", "Chat", AppChoice::Direct).is_err()
        );
        assert_eq!(std::fs::read_to_string(path).unwrap(), "[invalid");
    }
}
