//! 自定义分流规则页的新增表单与规则集/`@分组` 快捷点选。

use std::time::{SystemTime, UNIX_EPOCH};

use lanpath_client::rules::{
    LocalRule, RuleAction, RuleAdvancedOptions, RuleMatchType, load_rules, persist_rules,
};
use lanpath_client::rulesets::RuleSetStore;
use nsh_base::theme;
use nsh_core::prelude::*;
use uuid::Uuid;

use crate::app_state::MobileState;
use crate::rules_view::{DraftAction, DraftMatch, RulesUiState};
use crate::ui::{card, primary_button, secondary_button, segment_chip, show_toast, text_field};

pub fn add_rule_form(app: MobileState, ui: RulesUiState) -> impl IntoElement {
    card()
        .test_id("mobile-rule-form")
        .child(
            text(|| t!("more.rules.match_label"))
                .text_size(px(13.5))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(segment_chip(
                    "mobile-rule-match-suffix",
                    move || ui.draft_match.get() == DraftMatch::DomainSuffix,
                    || t!("more.rules.match_suffix"),
                    move || ui.draft_match.set(DraftMatch::DomainSuffix),
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-rule-match-domain",
                    move || ui.draft_match.get() == DraftMatch::Domain,
                    || t!("more.rules.match_domain"),
                    move || ui.draft_match.set(DraftMatch::Domain),
                ))),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(segment_chip(
                    "mobile-rule-match-keyword",
                    move || ui.draft_match.get() == DraftMatch::DomainKeyword,
                    || t!("more.rules.match_keyword"),
                    move || ui.draft_match.set(DraftMatch::DomainKeyword),
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-rule-match-cidr",
                    move || ui.draft_match.get() == DraftMatch::IpCidr,
                    || t!("more.rules.match_cidr"),
                    move || ui.draft_match.set(DraftMatch::IpCidr),
                ))),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(segment_chip(
                    "mobile-rule-match-ruleset",
                    move || ui.draft_match.get() == DraftMatch::RuleSet,
                    || t!("more.rules.match_ruleset"),
                    move || ui.draft_match.set(DraftMatch::RuleSet),
                )))
                .child(android_app_package_chip(ui)),
        )
        .child(text_field(
            "mobile-rule-target",
            ui.draft_target,
            || t!("more.rules.target_placeholder"),
            false,
        ))
        .child(when(
            move || {
                ui.draft_match.get() == DraftMatch::RuleSet
                    && !ui.ruleset_suggestions.get().is_empty()
            },
            move || {
                view()
                    .flex_col()
                    .gap_2()
                    .child(
                        text(|| t!("more.rules.pick_ruleset_hint"))
                            .text_size(px(12.5))
                            .text_color(move || theme().muted_foreground),
                    )
                    .child(view().flex_row().flex_wrap().gap_2().child(each(
                        ui.ruleset_suggestions,
                        |token| token.clone(),
                        move |tok_sig, _| {
                            let token = tok_sig.get();
                            let t_sel = token.clone();
                            let t_lbl = token.clone();
                            let t_clk = token;
                            segment_chip(
                                "mobile-rule-ruleset-chip",
                                move || ui.draft_target.get().trim() == t_sel,
                                move || t_lbl.clone(),
                                move || {
                                    ui.draft_target.set(t_clk.clone());
                                    haptic(Haptic::Selection);
                                },
                            )
                        },
                    )))
            },
        ))
        .child(
            text(|| t!("more.rules.action_label"))
                .text_size(px(13.5))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(segment_chip(
                    "mobile-rule-action-proxy",
                    move || ui.draft_action.get() == DraftAction::Proxy,
                    || t!("more.rules.action_proxy"),
                    move || ui.draft_action.set(DraftAction::Proxy),
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-rule-action-direct",
                    move || ui.draft_action.get() == DraftAction::Direct,
                    || t!("more.rules.action_direct"),
                    move || ui.draft_action.set(DraftAction::Direct),
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-rule-action-reject",
                    move || ui.draft_action.get() == DraftAction::Reject,
                    || t!("more.rules.action_reject"),
                    move || ui.draft_action.set(DraftAction::Reject),
                ))),
        )
        .child(when(
            move || !ui.custom_outbounds.get().is_empty(),
            move || {
                view().flex_row().flex_wrap().gap_2().child(each(
                    ui.custom_outbounds,
                    |tag| tag.clone(),
                    move |tag_sig, _| {
                        let tag = tag_sig.get();
                        let t_sel = tag.clone();
                        let t_lbl = tag.clone();
                        let t_clk = tag;
                        segment_chip(
                            "mobile-rule-action-custom",
                            move || ui.draft_action.get() == DraftAction::Outbound(t_sel.clone()),
                            move || t_lbl.clone(),
                            move || {
                                ui.draft_action.set(DraftAction::Outbound(t_clk.clone()));
                                haptic(Haptic::Selection);
                            },
                        )
                    },
                ))
            },
        ))
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(secondary_button(
                    "mobile-rule-cancel",
                    || t!("common.cancel"),
                    || false,
                    move || ui.form_open.set(false),
                )))
                .child(view().flex_1().child(primary_button(
                    "mobile-rule-save",
                    || t!("common.save"),
                    || false,
                    move || add_rule(app, ui),
                ))),
        )
}

pub fn load_custom_outbound_groups(root: &std::path::Path) -> Vec<String> {
    crate::overwrite_view::load_outbound_tags(root)
        .into_iter()
        .filter(|t| !matches!(t.as_str(), "direct" | "proxy" | "reject" | "block"))
        .collect()
}

pub fn load_ruleset_suggestions(root: &std::path::Path) -> Vec<String> {
    let manifest = RuleSetStore::new(root.to_path_buf())
        .load_manifest()
        .unwrap_or_default();
    let mut out: Vec<String> = manifest.groups.iter().map(|g| g.ref_token()).collect();
    out.extend(manifest.items.into_iter().map(|e| e.tag));
    out
}

fn add_rule(app: MobileState, ui: RulesUiState) {
    let target = ui.draft_target.get().trim().to_owned();
    if target.is_empty() {
        haptic(Haptic::Notification(HapticNotification::Warning));
        show_toast(t!("more.rules.toast.invalid"));
        return;
    }
    let match_type = match ui.draft_match.get() {
        DraftMatch::DomainSuffix => RuleMatchType::DomainSuffix,
        DraftMatch::Domain => RuleMatchType::Domain,
        DraftMatch::DomainKeyword => RuleMatchType::DomainKeyword,
        DraftMatch::IpCidr => RuleMatchType::IpCidr,
        DraftMatch::RuleSet => RuleMatchType::RuleSet,
        #[cfg(target_os = "android")]
        DraftMatch::AppPackage => RuleMatchType::AppPackage,
    };
    let action = match ui.draft_action.get() {
        DraftAction::Proxy => RuleAction::Proxy,
        DraftAction::Direct => RuleAction::Direct,
        DraftAction::Reject => RuleAction::Reject,
        DraftAction::Outbound(tag) => RuleAction::Outbound { tag },
    };
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut rules = load_rules(&app.data_dir()).unwrap_or_default();
    let min_order = rules.iter().map(|r| r.sort_order).min().unwrap_or(0);
    rules.insert(
        0,
        LocalRule {
            id: Uuid::new_v4().to_string(),
            name: String::new(),
            enabled: true,
            match_type,
            target,
            action,
            advanced: RuleAdvancedOptions::default(),
            note: String::new(),
            created_at: now_secs,
            sort_order: min_order.saturating_sub(1),
            builtin: false,
        },
    );
    match persist_rules(&app.data_dir(), &rules) {
        Ok(()) => {
            ui.items.set(rules);
            ui.draft_target.set(String::new());
            ui.form_open.set(false);
            haptic(Haptic::Notification(HapticNotification::Success));
            show_toast(t!("more.rules.toast.added"));
        }
        Err(err) => {
            haptic(Haptic::Notification(HapticNotification::Error));
            show_toast(err.to_string());
        }
    }
}

#[cfg(target_os = "android")]
fn android_app_package_chip(ui: RulesUiState) -> AnyElement {
    view()
        .flex_1()
        .child(segment_chip(
            "mobile-rule-match-app",
            move || ui.draft_match.get() == DraftMatch::AppPackage,
            || t!("more.rules.match_app"),
            move || ui.draft_match.set(DraftMatch::AppPackage),
        ))
        .into_element()
}

#[cfg(not(target_os = "android"))]
fn android_app_package_chip(_ui: RulesUiState) -> AnyElement {
    view().into_element()
}
