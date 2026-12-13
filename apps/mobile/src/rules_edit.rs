//! 修改内置条件时一次保存三个清单的快照，独立规则保留原 ID、状态与顺序。
use crate::{app_state::MobileState, rules_view::RulesUiState, storage};
use lanpath_client::rules::{LocalRule, RuleAction, builtins, load_rules, persist_rules, syntax};
use lanpath_common::{LanpathError, LanpathResult};
use nsh_core::prelude::*;
use std::path::Path;

pub(crate) fn open(app: MobileState, ui: RulesUiState, edit: Option<(LocalRule, Option<String>)>) {
    let (kind, target, action) = match &edit {
        Some((rule, line)) => {
            let encoded = syntax::rule_line(rule);
            let (kind, value) = line.as_deref().and_then(|v| v.split_once(' ')).unwrap_or((
                encoded.split_whitespace().next().unwrap_or("suffix"),
                rule.target.as_str(),
            ));
            (kind.to_owned(), value.to_owned(), rule.action.clone())
        }
        None => ("suffix".into(), String::new(), RuleAction::Proxy),
    };
    ui.editing.set(edit);
    ui.draft_match.set(kind);
    ui.draft_target.set(target);
    ui.draft_action.set(action);
    ui.error.set(String::new());
    ui.custom_outbounds
        .set(crate::rules_form::load_custom_outbound_groups(
            &app.data_dir(),
        ));
    ui.form_open.set(true);
}

fn invalid() -> LanpathError {
    LanpathError::Validation(t!("more.rules.toast.invalid"))
}

fn draft(kind: &str, target: &str, action: RuleAction) -> LanpathResult<LocalRule> {
    if target.contains(['\n', '\r']) || target.contains("->") {
        return Err(invalid());
    }
    let mut rule = syntax::parse_lines(&format!("{kind} {} -> direct", target.trim()))
        .map_err(|_| invalid())?
        .into_iter()
        .next()
        .ok_or_else(invalid)?;
    rule.action = action;
    Ok(rule)
}

fn write(
    root: &Path,
    version: u64,
    edit: Option<(LocalRule, Option<String>)>,
    original: &[String; 3],
    rule: LocalRule,
) -> LanpathResult<Vec<LocalRule>> {
    match edit {
        None => {
            let (rules, changed) = builtins::insert(root, version, vec![rule], true)?;
            if !changed {
                return Err(LanpathError::Validation(t!("more.rules.duplicate")));
            }
            Ok(rules)
        }
        Some((old, Some(line))) => {
            let from = builtins::index(&old.id).ok_or_else(invalid)?;
            let to = builtins::list_for(&rule).ok_or_else(invalid)?;
            let mut lists = original.clone();
            let new = syntax::rule_line(&rule);
            let (condition, _) = new.rsplit_once(" -> ").ok_or_else(invalid)?;
            let mut rows = lists[from].lines().collect::<Vec<_>>();
            let pos = rows.iter().position(|v| *v == line).ok_or_else(invalid)?;
            rows.remove(pos);
            lists[from] = rows.join("\n");
            if lists[to].lines().any(|v| v == condition) {
                return Err(LanpathError::Validation(t!("more.rules.duplicate")));
            }
            let mut rows = lists[to].lines().collect::<Vec<_>>();
            rows.insert(if from == to { pos } else { 0 }, condition);
            lists[to] = rows.join("\n");
            builtins::save(root, version, original, lists)
        }
        Some((old, None)) => {
            let mut rules = load_rules(root)?;
            let row = rules
                .iter_mut()
                .find(|r| **r == old)
                .ok_or_else(|| LanpathError::Validation(t!("more.rules.stale")))?;
            row.match_type = rule.match_type;
            row.target = rule.target;
            row.action = rule.action;
            persist_rules(root, &rules)?;
            Ok(rules)
        }
    }
}

pub(crate) fn submit(app: MobileState, ui: RulesUiState) {
    let root = app.data_dir();
    let result = (|| -> LanpathResult<_> {
        let rule = draft(
            &ui.draft_match.get(),
            &ui.draft_target.get(),
            ui.draft_action.get(),
        )?;
        let group = if ui
            .editing
            .with(|e| e.as_ref().is_some_and(|(_, line)| line.is_none()))
        {
            None
        } else {
            builtins::list_for(&rule)
        };
        let recent = group.and_then(|i| {
            syntax::rule_line(&rule)
                .rsplit_once(" -> ")
                .map(|(line, _)| (i, line.to_owned()))
        });
        let target = rule.target.clone();
        let version = storage::rule_version();
        let _lock = storage::lock();
        let rules = write(&root, version, ui.editing.get(), &ui.lists.get(), rule)?;
        Ok((rules, builtins::texts(&root)?, recent, target))
    })();
    match result {
        Ok((rules, lists, recent, target)) => {
            ui.items.set(rules);
            ui.lists.set(lists);
            ui.expanded.set(recent.as_ref().map(|v| v.0));
            ui.recent.set(recent);
            ui.search.set(if ui.search.get().trim().is_empty() {
                String::new()
            } else {
                target
            });
            ui.form_open.set(false);
            haptic(Haptic::Selection);
        }
        Err(e) => ui.error.set(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn editing_an_independent_rule_keeps_priority_and_disabled_state() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let (mut rules, _) = builtins::initialize(root, 5).unwrap();
        let mut old = draft(
            "domain",
            "old.example",
            RuleAction::Outbound {
                tag: "alpha".into(),
            },
        )
        .unwrap();
        old.enabled = false;
        old.sort_order = -1;
        old.note = "note".into();
        rules.insert(0, old.clone());
        persist_rules(root, &rules).unwrap();
        let new = draft("suffix", "New.Example", RuleAction::Direct).unwrap();
        let updated = write(
            root,
            5,
            Some((old.clone(), None)),
            &builtins::texts(root).unwrap(),
            new,
        )
        .unwrap();
        assert_eq!(updated[0].target, "new.example");
        assert_eq!(updated[0].id, old.id);
        assert_eq!(updated[0].note, old.note);
        assert_eq!(updated[0].sort_order, -1);
        assert!(!updated[0].enabled);
        assert_eq!(load_rules(root).unwrap(), updated);
    }
    #[test]
    fn stale_edits_leave_both_lists_intact() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let (rules, _) = builtins::insert(
            root,
            5,
            syntax::parse_lines("domain a.example -> direct\ndomain b.example -> proxy").unwrap(),
            false,
        )
        .unwrap();
        let original = builtins::texts(root).unwrap();
        let edit = Some((rules[0].clone(), Some("domain a.example".into())));
        builtins::insert(
            root,
            5,
            vec![draft("port", "443", RuleAction::Direct).unwrap()],
            false,
        )
        .unwrap();
        let current = builtins::texts(root).unwrap();
        assert!(
            write(
                root,
                5,
                edit,
                &original,
                draft("port", "80", RuleAction::Reject).unwrap()
            )
            .is_err()
        );
        assert_eq!(builtins::texts(root).unwrap(), current);
    }
}
