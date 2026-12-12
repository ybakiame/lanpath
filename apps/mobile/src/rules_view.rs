//! 自定义分流规则页：管理 `<data_root>/rules.toml`（搜索、新增、开关、优先级排序与删除），
//! 与桌面端 `rules.toml` 及加密备份格式完全一致，并在启动 VPN 时注入 sing-box 路由。

use lanpath_client::rules::{LocalRule, RuleAction, RuleMatchType, load_rules, persist_rules};
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::app_state::MobileState;
use crate::rules_form::add_rule_form;
use crate::ui::{Tone, card, mobile_switch, pill, show_toast, text_field};
use crate::ui_compact::{compact_action, empty_state};
use crate::ui_motion::ICON_RULES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftMatch {
    DomainSuffix,
    Domain,
    DomainKeyword,
    IpCidr,
    RuleSet,
    #[cfg(target_os = "android")]
    AppPackage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DraftAction {
    Proxy,
    Direct,
    Reject,
    Outbound(String),
}

#[derive(Clone, Copy)]
pub struct RulesUiState {
    pending_remove: Signal<Option<LocalRule>>,
    pub items: Signal<Vec<LocalRule>>,
    pub search: Signal<String>,
    pub form_open: Signal<bool>,
    pub draft_match: Signal<DraftMatch>,
    pub draft_action: Signal<DraftAction>,
    pub draft_target: Signal<String>,
    pub custom_outbounds: Signal<Vec<String>>,
}

pub fn rules_section(app: MobileState) -> AnyElement {
    let initial = load_rules(&app.data_dir()).unwrap_or_default();
    let custom_outbounds = crate::rules_form::load_custom_outbound_groups(&app.data_dir());
    let ui = RulesUiState {
        pending_remove: signal(None),
        items: signal(initial),
        search: signal(String::new()),
        form_open: signal(false),
        draft_match: signal(DraftMatch::DomainSuffix),
        draft_action: signal(DraftAction::Proxy),
        draft_target: signal(String::new()),
        custom_outbounds: signal(custom_outbounds),
    };

    let filtered = computed(move || {
        let kw = ui.search.get().trim().to_lowercase();
        let list = ui.items.get();
        let total = list.len();
        list.into_iter()
            .enumerate()
            .filter(|(_, r)| {
                kw.is_empty()
                    || r.target.to_lowercase().contains(&kw)
                    || match_type_label(&r.match_type).to_lowercase().contains(&kw)
                    || action_label(&r.action).to_lowercase().contains(&kw)
            })
            .map(move |(idx, r)| (idx, total, r))
            .collect::<Vec<_>>()
    });

    view()
        .flex_col()
        .gap_3()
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
                            text(|| t!("more.rules.hint"))
                                .flex_1()
                                .min_w(px(0.0))
                                .text_size(px(12.5))
                                .text_color(move || theme().muted_foreground),
                        )
                        .child(compact_action(
                            "mobile-rule-add-toggle",
                            Tone::Primary,
                            || t!("more.rules.add"),
                            || false,
                            move || {
                                ui.draft_target.set(String::new());
                                ui.custom_outbounds.set(
                                    crate::rules_form::load_custom_outbound_groups(&app.data_dir()),
                                );
                                ui.form_open.set(true);
                            },
                        )),
                )
                .child(when(
                    move || !ui.items.get().is_empty(),
                    move || {
                        text_field(
                            "mobile-rules-search",
                            ui.search,
                            || t!("more.rules.search_placeholder"),
                            false,
                        )
                    },
                )),
        )
        .child(when(
            move || ui.form_open.get(),
            move || add_rule_form(app, ui),
        ))
        .child(when(
            move || filtered.with(Vec::is_empty),
            move || {
                empty_state(
                    "mobile-rules-empty",
                    ICON_RULES,
                    move || {
                        if ui.items.with(Vec::is_empty) {
                            t!("more.rules.empty")
                        } else {
                            t!("more.rules.no_match")
                        }
                    },
                    None,
                )
            },
        ))
        .child(each(
            filtered,
            |(idx, _, rule)| format!("{}:{}:{}", rule.id, idx, rule.enabled),
            move |row_sig, _| rule_card(app, ui, row_sig),
        ))
        .child(when(
            move || ui.pending_remove.get().is_some(),
            move || confirm_remove(app, ui),
        ))
        .into_element()
}

fn confirm_remove(app: MobileState, ui: RulesUiState) -> AnyElement {
    let dismiss = move || ui.pending_remove.set(None);
    let footer = view()
        .flex_row()
        .gap_3()
        .child(view().flex_1().child(crate::ui::secondary_button(
            "mobile-rule-delete-cancel",
            || t!("common.cancel"),
            || false,
            dismiss,
        )))
        .child(view().flex_1().child(crate::ui::danger_button(
            "mobile-rule-delete-ok",
            || t!("common.delete"),
            || false,
            move || {
                if let Some(rule) = ui.pending_remove.get() {
                    remove_rule(app, ui, &rule.id);
                    dismiss();
                }
            },
        )))
        .into_element();
    crate::ui_overlays::mobile_modal(
        "mobile-rule-delete-confirm",
        || t!("more.rules.delete_title"),
        dismiss,
        text(move || {
            ui.pending_remove
                .get()
                .map(|rule| {
                    format!(
                        "{} · {}\n{}",
                        match_type_label(&rule.match_type),
                        action_label(&rule.action),
                        rule.target
                    )
                })
                .unwrap_or_default()
        })
        .text_size(px(15.0)),
        Some(footer),
    )
}

fn rule_card(
    app: MobileState,
    ui: RulesUiState,
    row_sig: ReadSignal<(usize, usize, LocalRule)>,
) -> impl IntoElement {
    let (idx, _, initial) = row_sig.get();
    let id_toggle = initial.id.clone();
    let id_up = initial.id.clone();
    let id_down = initial.id.clone();

    card()
        .p(px(12.0))
        .gap(px(8.0))
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            text(format!("#{}", idx + 1))
                                .text_size(px(12.0))
                                .text_color(move || theme().muted_foreground),
                        )
                        .child(pill(Tone::Neutral, move || {
                            match_type_label(&row_sig.get().2.match_type)
                        }))
                        .child(pill(action_tone(&initial.action), move || {
                            action_label(&row_sig.get().2.action)
                        })),
                )
                .child(mobile_switch(
                    "mobile-rule-toggle",
                    move || row_sig.get().2.enabled,
                    move || row_sig.get().2.target,
                    move |enabled| toggle_rule(app, ui, &id_toggle, enabled),
                )),
        )
        .child(
            text(move || row_sig.get().2.target)
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    if row_sig.get().2.enabled {
                        theme().foreground
                    } else {
                        theme().muted_foreground
                    }
                }),
        )
        .child(
            view()
                .flex_row()
                .justify_between()
                .gap_2()
                .child(
                    view()
                        .flex_row()
                        .gap(px(6.0))
                        .child(compact_action(
                            "mobile-rule-move-up",
                            Tone::Neutral,
                            || t!("more.rules.move_up"),
                            move || idx == 0,
                            move || move_rule(app, ui, &id_up, -1),
                        ))
                        .child(compact_action(
                            "mobile-rule-move-down",
                            Tone::Neutral,
                            || t!("more.rules.move_down"),
                            move || idx + 1 >= row_sig.get().1,
                            move || move_rule(app, ui, &id_down, 1),
                        )),
                )
                .child(compact_action(
                    "mobile-rule-delete",
                    Tone::Danger,
                    || t!("common.delete"),
                    || false,
                    move || ui.pending_remove.set(Some(row_sig.get().2)),
                )),
        )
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

fn move_rule(app: MobileState, ui: RulesUiState, id: &str, delta: isize) {
    let mut rules = load_rules(&app.data_dir()).unwrap_or_default();
    let Some(pos) = rules.iter().position(|r| r.id == id) else {
        return;
    };
    let next = pos as isize + delta;
    if next < 0 || (next as usize) >= rules.len() {
        return;
    }
    rules.swap(pos, next as usize);
    for (idx, rule) in rules.iter_mut().enumerate() {
        rule.sort_order = idx as i32;
    }
    if let Err(err) = persist_rules(&app.data_dir(), &rules) {
        show_toast(err.to_string());
        return;
    }
    ui.items.set(rules);
    haptic(Haptic::Selection);
}

fn remove_rule(app: MobileState, ui: RulesUiState, id: &str) {
    let mut rules = match load_rules(&app.data_dir()) {
        Ok(rules) => rules,
        Err(err) => {
            show_toast(err.to_string());
            return;
        }
    };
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
