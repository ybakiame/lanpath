//! `dns.json` 分流规则卡片与新增/编辑弹窗。

use std::rc::Rc;

use lanpath_client::singbox_overwrite::{
    SingboxSliceKind, parse_dns_rule_summary, resolve_ruleset_display_name,
};
use nsh_base::{button, theme};
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::app_state::MobileState;
use crate::overwrite_dns::live_dns_server_tags;
use crate::overwrite_route_rules::{load_manifest_names, match_kind_label, swap_rule_array};
use crate::overwrite_view::{OverwriteUiState, mutate_section, parse_active_json, read_str};
use crate::ruleset_picker::{contains_token, extract_used_rule_sets, ruleset_picker_field};
use crate::ui::{Tone, card, pill, primary_button, secondary_button, show_toast};
use crate::ui_compact::{RowAction, row_more_popover};
use crate::ui_overlays::{mobile_modal, mobile_select};

pub fn dns_rules_card(
    app: MobileState,
    ui: OverwriteUiState,
    draft_rs: Signal<String>,
    draft_srv: Signal<String>,
) -> impl IntoElement {
    let modal_open = signal(false);
    let editing_idx = signal(None::<usize>);
    let data_dir = app.data_dir();
    let (rs_items, rs_groups) = load_manifest_names(&data_dir);
    let rules = move || {
        parse_active_json(ui)
            .and_then(|v| v.pointer("/dns/rules").and_then(Value::as_array).cloned())
            .unwrap_or_default()
    };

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
                        .child(
                            text(|| t!("more.overwrite.dns_rules_title"))
                                .text_size(px(15.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().foreground),
                        )
                        .child(pill(Tone::Neutral, move || rules().len().to_string())),
                )
                .child(secondary_button(
                    "mobile-overwrite-dns-rule-add-toggle",
                    || t!("more.overwrite.dns_add_rule"),
                    || false,
                    move || {
                        editing_idx.set(None);
                        draft_rs.set(String::new());
                        draft_srv.set("local".to_owned());
                        modal_open.set(true);
                        haptic(Haptic::Selection);
                    },
                )),
        )
        .child(
            text(move || {
                let final_srv = read_str(ui, "/dns/final", "proxy");
                t!("more.overwrite.dns_flow_hint", final_srv = final_srv)
            })
            .text_size(px(12.0))
            .text_color(move || theme().muted_foreground),
        )
        .child(when(
            move || rules().is_empty(),
            move || {
                view()
                    .p_4()
                    .rounded(move || theme().radius)
                    .bg(move || theme().background)
                    .border(px(1.0))
                    .border_color(move || theme().border.opacity(0.28_f32))
                    .child(
                        text(|| t!("more.overwrite.dns_rules_empty"))
                            .text_size(px(12.5))
                            .text_color(move || theme().muted_foreground),
                    )
            },
        ))
        .child(each(
            rules,
            |r: &Value| r.to_string(),
            move |rule_sig, idx| {
                let summary = parse_dns_rule_summary(&rule_sig.get_untracked());
                let kind = summary.kind;
                let primary_label = if summary.is_system_mode {
                    format_clash_mode_label(&summary.primary)
                } else if let Some(name) =
                    resolve_ruleset_display_name(&summary.primary, &rs_items, &rs_groups)
                {
                    format!("{} · {name}", summary.primary)
                } else {
                    summary.primary.clone()
                };
                let target_srv = summary.target.clone();
                let target_srv_pill = target_srv.clone();
                let is_system_mode = summary.is_system_mode;
                let editable = summary.editable_ruleset.clone();
                let editable_menu = editable.clone();
                let srv_for_row = target_srv.clone();
                let srv_for_menu = target_srv;
                let total_count = rules().len();
                let i = idx.get_untracked();

                let mut actions = Vec::new();
                if let Some(rs_token) = editable_menu {
                    actions.push(RowAction {
                        test_id: format!("mobile-overwrite-dns-rule-edit-{i}"),
                        label: t!("subscriptions.edit"),
                        destructive: false,
                        disabled: false,
                        on_press: Rc::new(move || {
                            editing_idx.set(Some(idx.get()));
                            draft_rs.set(rs_token.clone());
                            draft_srv.set(srv_for_menu.clone());
                            modal_open.set(true);
                        }),
                    });
                }
                actions.push(RowAction {
                    test_id: format!("mobile-overwrite-dns-rule-up-{i}"),
                    label: t!("more.rules.move_up"),
                    destructive: false,
                    disabled: i == 0,
                    on_press: Rc::new(move || {
                        swap_rule_array(ui, SingboxSliceKind::Dns, idx.get(), -1)
                    }),
                });
                actions.push(RowAction {
                    test_id: format!("mobile-overwrite-dns-rule-down-{i}"),
                    label: t!("more.rules.move_down"),
                    destructive: false,
                    disabled: i + 1 >= total_count,
                    on_press: Rc::new(move || {
                        swap_rule_array(ui, SingboxSliceKind::Dns, idx.get(), 1)
                    }),
                });
                if !is_system_mode {
                    actions.push(RowAction {
                        test_id: format!("mobile-overwrite-dns-rule-del-{i}"),
                        label: t!("common.delete"),
                        destructive: true,
                        disabled: false,
                        on_press: Rc::new(move || {
                            mutate_section(ui, SingboxSliceKind::Dns, |s| {
                                let cur = idx.get();
                                if let Some(arr) = s.get_mut("rules").and_then(Value::as_array_mut)
                                    && cur < arr.len()
                                {
                                    arr.remove(cur);
                                }
                            });
                        }),
                    });
                }

                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .rounded(move || theme().radius)
                    .bg(move || theme().background)
                    .border(px(1.0))
                    .border_color(move || theme().border.opacity(0.32_f32))
                    .child(
                        button()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .on_press(move || {
                                if let Some(rs_token) = editable.clone() {
                                    editing_idx.set(Some(idx.get()));
                                    draft_rs.set(rs_token);
                                    draft_srv.set(srv_for_row.clone());
                                    modal_open.set(true);
                                    haptic(Haptic::Selection);
                                }
                            })
                            .child(
                                text(move || format!("{:02}", idx.get() + 1))
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(move || theme().muted_foreground),
                            )
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex_col()
                                    .gap(px(3.0))
                                    .child(
                                        view()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(pill(Tone::Neutral, move || {
                                                match_kind_label(kind)
                                            }))
                                            .child(
                                                text(primary_label)
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .text_size(px(13.5))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(move || theme().foreground)
                                                    .truncate(),
                                            ),
                                    )
                                    .child(
                                        view()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(
                                                text("→ DNS")
                                                    .text_size(px(11.5))
                                                    .text_color(move || theme().muted_foreground),
                                            )
                                            .child(pill(Tone::Primary, move || {
                                                target_srv_pill.clone()
                                            }))
                                            .child(when(
                                                move || is_system_mode,
                                                || {
                                                    pill(Tone::Neutral, || {
                                                        t!("more.overwrite.rule_system_sync")
                                                    })
                                                },
                                            )),
                                    ),
                            ),
                    )
                    .child(row_more_popover(
                        format!("mobile-overwrite-dns-rule-more-{i}"),
                        format!("mobile-overwrite-dns-rule-menu-{i}"),
                        actions,
                    ))
            },
        ))
        .child(when(
            move || modal_open.get(),
            move || dns_rule_modal(app, ui, rules, modal_open, editing_idx, draft_rs, draft_srv),
        ))
}

fn dns_rule_modal(
    app: MobileState,
    ui: OverwriteUiState,
    rules: impl Fn() -> Vec<Value> + Copy + 'static,
    modal_open: Signal<bool>,
    editing_idx: Signal<Option<usize>>,
    draft_rs: Signal<String>,
    draft_srv: Signal<String>,
) -> AnyElement {
    let body = view()
        .flex_col()
        .gap_3()
        .child(
            view()
                .flex_col()
                .gap(px(6.0))
                .child(
                    text(|| t!("more.overwrite.field_ruleset"))
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().muted_foreground),
                )
                .child(ruleset_picker_field(
                    "mobile-overwrite-dns-picker",
                    app.data_dir(),
                    draft_rs,
                    move || {
                        let other: Vec<Value> = rules()
                            .into_iter()
                            .enumerate()
                            .filter(|(i, _)| Some(*i) != editing_idx.get())
                            .map(|(_, r)| r)
                            .collect();
                        extract_used_rule_sets(&other)
                    },
                    move |tok| draft_rs.set(tok),
                )),
        )
        .child(
            view()
                .flex_col()
                .gap(px(6.0))
                .child(
                    text(|| t!("more.overwrite.dns_select_server"))
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().muted_foreground),
                )
                .child(mobile_select(
                    "mobile-overwrite-dns-rule-srv",
                    || t!("more.overwrite.dns_select_server"),
                    || t!("more.overwrite.dns_select_server"),
                    move || {
                        let mut tags = live_dns_server_tags(ui);
                        let cur = draft_srv.get();
                        if !cur.is_empty() && !tags.iter().any(|t| t == &cur) {
                            tags.push(cur);
                        }
                        tags.into_iter().map(|t| (t.clone(), t)).collect()
                    },
                    move || draft_srv.get(),
                    move |val| draft_srv.set(val),
                )),
        );
    let footer = view()
        .flex_row()
        .gap_3()
        .child(view().flex_1().child(secondary_button(
            "mobile-overwrite-dns-rule-cancel",
            || t!("common.cancel"),
            || false,
            move || modal_open.set(false),
        )))
        .child(view().flex_1().child(primary_button(
            "mobile-overwrite-dns-rule-add",
            || t!("common.save"),
            || false,
            move || {
                let target = draft_rs.get().trim().to_owned();
                let srv = draft_srv.get().trim().to_owned();
                if target.is_empty() || srv.is_empty() {
                    show_toast(t!("more.rules.toast.invalid"));
                    return;
                }
                let edit_i = editing_idx.get();
                let other: Vec<Value> = rules()
                    .into_iter()
                    .enumerate()
                    .filter(|(i, _)| Some(*i) != edit_i)
                    .map(|(_, r)| r)
                    .collect();
                if contains_token(&extract_used_rule_sets(&other), &target) {
                    show_toast(t!(
                        "more.rulesets.picker_already_configured",
                        target = target
                    ));
                    return;
                }
                let entry = json!({ "rule_set": target, "server": srv });
                mutate_section(ui, SingboxSliceKind::Dns, |s| {
                    if let Some(obj) = s.as_object_mut() {
                        let arr = obj
                            .entry("rules")
                            .or_insert_with(|| Value::Array(Vec::new()));
                        if let Some(arr) = arr.as_array_mut() {
                            if let Some(i) = edit_i
                                && i < arr.len()
                            {
                                arr[i] = entry;
                            } else {
                                arr.push(entry);
                            }
                        }
                    }
                });
                draft_rs.set(String::new());
                modal_open.set(false);
                haptic(Haptic::Selection);
            },
        )))
        .into_element();
    mobile_modal(
        "mobile-overwrite-dns-rule-modal",
        move || {
            if editing_idx.get().is_some() {
                t!("more.overwrite.dns_edit_rule")
            } else {
                t!("more.overwrite.dns_add_rule")
            }
        },
        move || modal_open.set(false),
        body,
        Some(footer),
    )
}

fn format_clash_mode_label(mode: &str) -> String {
    match mode {
        "direct" => t!("more.overwrite.mode_direct_label"),
        "global" => t!("more.overwrite.mode_global_label"),
        other => other.to_owned(),
    }
}
