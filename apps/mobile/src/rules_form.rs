//! 新增与编辑共用同一份表单。
use crate::{
    app_state::MobileState,
    rules_view::RulesUiState,
    ruleset_picker::ruleset_picker_field,
    ui::{danger_button, primary_button, secondary_button, segment_chip, text_field},
    ui_overlays::{mobile_modal, mobile_select},
};
use lanpath_client::rules::{RuleAction, RuleMatchType};
use nsh_base::theme;
use nsh_core::prelude::*;

pub(crate) fn label(kind: &str) -> String {
    match kind {
        "domain" => t!("more.rules.match_domain"),
        "suffix" => t!("more.rules.match_suffix"),
        "cidr" => t!("more.rules.match_cidr"),
        "keyword" => t!("more.rules.match_keyword"),
        "ruleset" => t!("more.rules.match_ruleset"),
        "package" => t!("more.rules.match_app"),
        "port" => t!("more.rules.port"),
        _ => kind.into(),
    }
}
pub fn add_rule_form(app: MobileState, ui: RulesUiState) -> AnyElement {
    effect(move || {
        let _ = (ui.draft_target.get(), ui.draft_action.get());
        ui.error.set(String::new());
    });
    let body = view()
        .flex_col()
        .gap_3()
        .child(
            text(|| t!("more.rules.match_label"))
                .text_size(px(13.5))
                .text_color(move || theme().muted_foreground),
        )
        .child(mobile_select(
            "mobile-rule-kind",
            || t!("more.rules.match_label"),
            String::new,
            move || {
                let mut kinds = vec!["suffix", "domain", "keyword", "cidr", "port"];
                #[cfg(target_os = "android")]
                kinds.push("package");
                if !ui
                    .editing
                    .with(|r| r.as_ref().is_some_and(|(_, line)| line.is_some()))
                {
                    kinds.push("ruleset");
                }
                kinds
                    .into_iter()
                    .map(|k| (k.to_owned(), label(k)))
                    .collect()
            },
            move || ui.draft_match.get(),
            move |v| {
                ui.error.set(String::new());
                ui.draft_match.set(v);
            },
        ))
        .child(when(
            move || ui.draft_match.get() == "ruleset",
            move || {
                ruleset_picker_field(
                    "mobile-rule-ruleset-picker",
                    app.data_dir(),
                    ui.draft_target,
                    move || {
                        ui.items
                            .get()
                            .into_iter()
                            .filter(|r| r.match_type == RuleMatchType::RuleSet)
                            .map(|r| r.target)
                            .collect()
                    },
                    move |tok| ui.draft_target.set(tok),
                )
            },
        ))
        .child(when(
            move || ui.draft_match.get() != "ruleset",
            move || {
                text_field(
                    "mobile-rule-target",
                    ui.draft_target,
                    move || match ui.draft_match.get().as_str() {
                        "port" => "443".into(),
                        "cidr" => "192.168.0.0/16".into(),
                        "package" => "com.example.app".into(),
                        "keyword" => "example".into(),
                        _ => "example.com".into(),
                    },
                    false,
                )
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
                    move || ui.draft_action.get() == RuleAction::Proxy,
                    || t!("more.rules.action_proxy"),
                    move || ui.draft_action.set(RuleAction::Proxy),
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-rule-action-direct",
                    move || ui.draft_action.get() == RuleAction::Direct,
                    || t!("more.rules.action_direct"),
                    move || ui.draft_action.set(RuleAction::Direct),
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-rule-action-reject",
                    move || ui.draft_action.get() == RuleAction::Reject,
                    || t!("more.rules.action_reject"),
                    move || ui.draft_action.set(RuleAction::Reject),
                ))),
        )
        .child(when(
            move || {
                !ui.custom_outbounds.with(Vec::is_empty)
                    && !ui
                        .editing
                        .with(|e| e.as_ref().is_some_and(|(_, line)| line.is_some()))
            },
            move || {
                mobile_select(
                    "mobile-rule-action-custom",
                    || t!("more.rules.custom"),
                    || t!("more.rules.custom"),
                    move || {
                        ui.custom_outbounds
                            .get()
                            .into_iter()
                            .enumerate()
                            .map(|(i, t)| (i.to_string(), t))
                            .collect()
                    },
                    move || {
                        if let RuleAction::Outbound { tag } = ui.draft_action.get() {
                            ui.custom_outbounds.with(|all| {
                                all.iter()
                                    .position(|t| *t == tag)
                                    .map(|i| i.to_string())
                                    .unwrap_or(tag)
                            })
                        } else {
                            String::new()
                        }
                    },
                    move |key| {
                        if let Ok(idx) = key.parse::<usize>()
                            && let Some(tag) = ui.custom_outbounds.get().get(idx)
                        {
                            ui.draft_action
                                .set(RuleAction::Outbound { tag: tag.clone() })
                        }
                    },
                )
            },
        ))
        .child(when(
            move || !ui.error.get().is_empty(),
            move || {
                text(move || ui.error.get())
                    .test_id("mobile-rule-error")
                    .text_color(move || theme().destructive)
            },
        ))
        .child(when(
            move || ui.editing.get().is_some(),
            move || {
                danger_button(
                    "mobile-rule-delete",
                    || t!("common.delete"),
                    || false,
                    move || {
                        ui.form_open.set(false);
                        ui.pending_remove.set(ui.editing.get());
                    },
                )
            },
        ));
    let footer = view()
        .flex_row()
        .gap_3()
        .child(view().flex_1().child(secondary_button(
            "mobile-rule-cancel",
            || t!("common.cancel"),
            || false,
            move || ui.form_open.set(false),
        )))
        .child(view().flex_1().child(primary_button(
            "mobile-rule-save",
            || t!("common.save"),
            move || ui.draft_target.get().trim().is_empty(),
            move || crate::rules_edit::submit(app, ui),
        )))
        .into_element();

    mobile_modal(
        "mobile-rule-form",
        move || {
            if ui.editing.get().is_some() {
                t!("more.rules.edit")
            } else {
                t!("more.rules.add")
            }
        },
        move || ui.form_open.set(false),
        body,
        Some(footer),
    )
}

pub fn load_custom_outbound_groups(root: &std::path::Path) -> Vec<String> {
    crate::overwrite_view::load_outbound_tags(root)
        .into_iter()
        .filter(|t| !matches!(t.as_str(), "direct" | "proxy" | "reject" | "block"))
        .collect()
}
