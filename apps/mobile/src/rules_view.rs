//! 自定义分流规则页：管理 `<data_root>/rules.toml`（新增、启用开关、删除），
//! 与桌面端 `rules.toml` 及加密备份格式完全一致，并在启动 VPN 时注入 sing-box 路由。

use std::time::{SystemTime, UNIX_EPOCH};

use lanpath_client::rules::{
    LocalRule, RuleAction, RuleAdvancedOptions, RuleMatchType, load_rules, persist_rules,
};
use nsh_base::theme;
use nsh_core::prelude::*;
use uuid::Uuid;

use crate::app_state::MobileState;
use crate::ui::{
    Tone, card, danger_button, mobile_switch, pill, primary_button, secondary_button, segment_chip,
    show_toast, text_field,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DraftMatch {
    DomainSuffix,
    Domain,
    DomainKeyword,
    IpCidr,
    RuleSet,
    #[cfg(target_os = "android")]
    AppPackage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DraftAction {
    Proxy,
    Direct,
    Reject,
}

#[derive(Clone, Copy)]
struct RulesUiState {
    items: Signal<Vec<LocalRule>>,
    form_open: Signal<bool>,
    draft_match: Signal<DraftMatch>,
    draft_action: Signal<DraftAction>,
    draft_target: Signal<String>,
}

pub fn rules_section(app: MobileState) -> AnyElement {
    let initial = load_rules(&app.data_dir()).unwrap_or_default();
    let ui = RulesUiState {
        items: signal(initial),
        form_open: signal(false),
        draft_match: signal(DraftMatch::DomainSuffix),
        draft_action: signal(DraftAction::Proxy),
        draft_target: signal(String::new()),
    };

    view()
        .flex_col()
        .gap_4()
        .child(
            card()
                .test_id("mobile-rules-header")
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            text(|| t!("more.rules.title"))
                                .text_size(px(17.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().foreground),
                        )
                        .child(primary_button(
                            "mobile-rule-add-toggle",
                            || t!("more.rules.add"),
                            || false,
                            move || {
                                ui.draft_target.set(String::new());
                                ui.form_open.set(!ui.form_open.get());
                            },
                        )),
                )
                .child(
                    text(|| t!("more.rules.hint"))
                        .text_size(px(13.5))
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(when(
            move || ui.form_open.get(),
            move || add_rule_form(app, ui),
        ))
        .child(when(
            move || ui.items.get().is_empty(),
            || {
                card().test_id("mobile-rules-empty").child(
                    text(|| t!("more.rules.empty"))
                        .text_size(px(14.5))
                        .text_color(move || theme().muted_foreground),
                )
            },
        ))
        .child(each(
            ui.items,
            |rule| rule.id.clone(),
            move |rule_sig, _| rule_card(app, ui, rule_sig),
        ))
        .into_element()
}

fn add_rule_form(app: MobileState, ui: RulesUiState) -> impl IntoElement {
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

fn rule_card(
    app: MobileState,
    ui: RulesUiState,
    rule_sig: ReadSignal<LocalRule>,
) -> impl IntoElement {
    let initial = rule_sig.get();
    let id_toggle = initial.id.clone();
    let id_del = initial.id;

    card()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(pill(Tone::Neutral, move || {
                            match_type_label(&rule_sig.get().match_type)
                        }))
                        .child(pill(action_tone(&initial.action), move || {
                            action_label(&rule_sig.get().action)
                        })),
                )
                .child(mobile_switch(
                    "mobile-rule-toggle",
                    move || rule_sig.get().enabled,
                    move || rule_sig.get().target,
                    move |enabled| toggle_rule(app, ui, &id_toggle, enabled),
                )),
        )
        .child(
            text(move || rule_sig.get().target)
                .text_size(px(15.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().foreground),
        )
        .child(view().flex_row().justify_end().child(danger_button(
            "mobile-rule-delete",
            || t!("common.delete"),
            || false,
            move || remove_rule(app, ui, &id_del),
        )))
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

fn toggle_rule(app: MobileState, ui: RulesUiState, id: &str, enabled: bool) {
    let mut rules = load_rules(&app.data_dir()).unwrap_or_default();
    if let Some(rule) = rules.iter_mut().find(|r| r.id == id) {
        rule.enabled = enabled;
    }
    match persist_rules(&app.data_dir(), &rules) {
        Ok(()) => {
            ui.items.set(rules);
            haptic(Haptic::Selection);
            show_toast(t!("more.rules.toast.updated"));
        }
        Err(err) => {
            haptic(Haptic::Notification(HapticNotification::Error));
            show_toast(err.to_string());
        }
    }
}

fn remove_rule(app: MobileState, ui: RulesUiState, id: &str) {
    let mut rules = load_rules(&app.data_dir()).unwrap_or_default();
    rules.retain(|r| r.id != id);
    match persist_rules(&app.data_dir(), &rules) {
        Ok(()) => {
            ui.items.set(rules);
            haptic(Haptic::Selection);
            show_toast(t!("more.rules.toast.deleted"));
        }
        Err(err) => {
            haptic(Haptic::Notification(HapticNotification::Error));
            show_toast(err.to_string());
        }
    }
}

fn match_type_label(kind: &RuleMatchType) -> String {
    match kind {
        RuleMatchType::Domain => t!("more.rules.match_domain"),
        RuleMatchType::DomainSuffix => t!("more.rules.match_suffix"),
        RuleMatchType::DomainKeyword => t!("more.rules.match_keyword"),
        RuleMatchType::IpCidr => t!("more.rules.match_cidr"),
        RuleMatchType::SourceIpCidr => "SRC-IP".into(),
        RuleMatchType::RuleSet => t!("more.rules.match_ruleset"),
        RuleMatchType::Port => "PORT".into(),
        RuleMatchType::Final => "FINAL".into(),
        #[cfg(target_os = "android")]
        RuleMatchType::AppPackage => t!("more.rules.match_app"),
        #[cfg(not(target_os = "android"))]
        RuleMatchType::ProcessName => "PROCESS".into(),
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

fn action_label(action: &RuleAction) -> String {
    match action {
        RuleAction::Proxy => t!("more.rules.action_proxy"),
        RuleAction::Direct => t!("more.rules.action_direct"),
        RuleAction::Reject => t!("more.rules.action_reject"),
        RuleAction::Outbound { tag } => tag.clone(),
    }
}

fn action_tone(action: &RuleAction) -> Tone {
    match action {
        RuleAction::Proxy | RuleAction::Outbound { .. } => Tone::Primary,
        RuleAction::Direct => Tone::Success,
        RuleAction::Reject => Tone::Danger,
    }
}
