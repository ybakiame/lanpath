//! `route.json` 规则集分流卡片与路由/DNS 规则列表共享辅助。

use std::path::PathBuf;
use std::rc::Rc;

use lanpath_client::rulesets::{RuleSetEntry, RuleSetGroup, RuleSetStore};
use lanpath_client::singbox_overwrite::{
    RuleMatchKind, SingboxSliceKind, parse_route_rule_summary, resolve_ruleset_display_name,
};
use nsh_base::{button, theme};
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::overwrite_view::{OverwriteUiState, load_outbound_tags, mutate_section, read_str};
use crate::ruleset_picker::{contains_token, extract_used_rule_sets, ruleset_picker_field};
use crate::ui::{Tone, card, pill, primary_button, secondary_button, show_toast};
use crate::ui_compact::{RowAction, row_more_popover};
use crate::ui_overlays::{mobile_modal, mobile_select};

pub fn load_manifest_names(root: &std::path::Path) -> (Vec<RuleSetEntry>, Vec<RuleSetGroup>) {
    RuleSetStore::new(root.to_path_buf())
        .load_manifest()
        .map(|m| (m.items, m.groups))
        .unwrap_or_default()
}

pub fn match_kind_label(kind: RuleMatchKind) -> String {
    match kind {
        RuleMatchKind::RuleGroup => t!("more.overwrite.rule_kind_group"),
        RuleMatchKind::RuleSet => t!("more.overwrite.rule_kind_set"),
        RuleMatchKind::ClashMode => t!("more.overwrite.rule_kind_mode"),
        RuleMatchKind::Protocol => t!("more.overwrite.rule_kind_protocol"),
        RuleMatchKind::Domain => t!("more.overwrite.rule_kind_domain"),
        RuleMatchKind::Ip => t!("more.overwrite.rule_kind_ip"),
        RuleMatchKind::Custom => t!("more.overwrite.rule_kind_custom"),
    }
}

pub fn dest_tone(target: &str) -> Tone {
    match target {
        "direct" => Tone::Success,
        "proxy" => Tone::Primary,
        "reject" | "block" => Tone::Danger,
        _ => Tone::Neutral,
    }
}

pub fn swap_rule_array(ui: OverwriteUiState, kind: SingboxSliceKind, idx: usize, delta: isize) {
    mutate_section(ui, kind, |s| {
        if let Some(arr) = s.get_mut("rules").and_then(Value::as_array_mut) {
            let next = idx as isize + delta;
            if next >= 0 && (next as usize) < arr.len() && idx < arr.len() {
                arr.swap(idx, next as usize);
            }
        }
    });
    haptic(Haptic::Selection);
}

pub fn route_rules_card(
    ui: OverwriteUiState,
    data_dir: PathBuf,
    route_rules: impl Fn() -> Vec<Value> + Copy + 'static,
    draft_rs: Signal<String>,
    draft_out: Signal<String>,
) -> impl IntoElement {
    let modal_open = signal(false);
    let editing_idx = signal(None::<usize>);
    let out_dir = data_dir.clone();
    let (rs_items, rs_groups) = load_manifest_names(&data_dir);
    let total_rules = move || route_rules().len();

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
                            text(|| t!("more.overwrite.route_rules_title"))
                                .text_size(px(15.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().foreground),
                        )
                        .child(pill(Tone::Neutral, move || total_rules().to_string())),
                )
                .child(secondary_button(
                    "mobile-overwrite-route-rule-add-toggle",
                    || t!("more.overwrite.route_add_rule"),
                    || false,
                    move || {
                        editing_idx.set(None);
                        draft_rs.set(String::new());
                        draft_out.set("direct".to_owned());
                        modal_open.set(true);
                        haptic(Haptic::Selection);
                    },
                )),
        )
        .child(
            text(move || {
                let final_tag = read_str(ui, "/route/final", "final");
                t!("more.overwrite.route_flow_hint", final_tag = final_tag)
            })
            .text_size(px(12.0))
            .text_color(move || theme().muted_foreground),
        )
        .child(when(
            move || route_rules().is_empty(),
            move || {
                view()
                    .p_4()
                    .rounded(move || theme().radius)
                    .bg(move || theme().background)
                    .border(px(1.0))
                    .border_color(move || theme().border.opacity(0.28_f32))
                    .child(
                        text(|| t!("more.overwrite.route_rules_empty"))
                            .text_size(px(12.5))
                            .text_color(move || theme().muted_foreground),
                    )
            },
        ))
        .child(each(
            route_rules,
            |r: &Value| r.to_string(),
            move |rule_sig, idx| {
                let summary = parse_route_rule_summary(&rule_sig.get_untracked());
                let friendly =
                    resolve_ruleset_display_name(&summary.primary, &rs_items, &rs_groups);
                let subtitle = friendly.map(|name| format!("{} · {name}", summary.primary));
                let title_text = subtitle.unwrap_or_else(|| summary.primary.clone());
                let kind = summary.kind;
                let target_dest = summary.target.clone();
                let target_dest_pill = target_dest.clone();
                let editable = summary.editable_ruleset.clone();
                let editable_for_menu = editable.clone();
                let dest_for_row = target_dest.clone();
                let dest_for_menu = target_dest;
                let total_count = route_rules().len();
                let i = idx.get_untracked();

                let mut actions = Vec::new();
                if let Some(rs_token) = editable_for_menu {
                    let dest_clone = dest_for_menu.clone();
                    actions.push(RowAction {
                        test_id: format!("mobile-overwrite-route-rule-edit-{i}"),
                        label: t!("subscriptions.edit"),
                        destructive: false,
                        disabled: false,
                        on_press: Rc::new(move || {
                            editing_idx.set(Some(idx.get()));
                            draft_rs.set(rs_token.clone());
                            draft_out.set(dest_clone.clone());
                            modal_open.set(true);
                        }),
                    });
                }
                actions.push(RowAction {
                    test_id: format!("mobile-overwrite-route-rule-up-{i}"),
                    label: t!("more.rules.move_up"),
                    destructive: false,
                    disabled: i == 0,
                    on_press: Rc::new(move || {
                        swap_rule_array(ui, SingboxSliceKind::Route, idx.get(), -1)
                    }),
                });
                actions.push(RowAction {
                    test_id: format!("mobile-overwrite-route-rule-down-{i}"),
                    label: t!("more.rules.move_down"),
                    destructive: false,
                    disabled: i + 1 >= total_count,
                    on_press: Rc::new(move || {
                        swap_rule_array(ui, SingboxSliceKind::Route, idx.get(), 1)
                    }),
                });
                actions.push(RowAction {
                    test_id: format!("mobile-overwrite-route-rule-del-{i}"),
                    label: t!("common.delete"),
                    destructive: true,
                    disabled: false,
                    on_press: Rc::new(move || {
                        mutate_section(ui, SingboxSliceKind::Route, |s| {
                            let cur = idx.get();
                            if let Some(arr) = s.get_mut("rules").and_then(Value::as_array_mut)
                                && cur < arr.len()
                            {
                                arr.remove(cur);
                            }
                        });
                    }),
                });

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
                                    draft_out.set(dest_for_row.clone());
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
                                                text(title_text)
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
                                                text("→")
                                                    .text_size(px(12.0))
                                                    .text_color(move || theme().muted_foreground),
                                            )
                                            .child(pill(dest_tone(&target_dest_pill), move || {
                                                target_dest_pill.clone()
                                            })),
                                    ),
                            ),
                    )
                    .child(row_more_popover(
                        format!("mobile-overwrite-route-rule-more-{i}"),
                        format!("mobile-overwrite-route-rule-menu-{i}"),
                        actions,
                    ))
            },
        ))
        .child(when(
            move || modal_open.get(),
            move || {
                route_rule_modal(
                    ui,
                    data_dir.clone(),
                    out_dir.clone(),
                    route_rules,
                    modal_open,
                    editing_idx,
                    draft_rs,
                    draft_out,
                )
            },
        ))
}

#[allow(clippy::too_many_arguments)]
fn route_rule_modal(
    ui: OverwriteUiState,
    dir_rs: PathBuf,
    dir_out: PathBuf,
    route_rules: impl Fn() -> Vec<Value> + Copy + 'static,
    modal_open: Signal<bool>,
    editing_idx: Signal<Option<usize>>,
    draft_rs: Signal<String>,
    draft_out: Signal<String>,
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
                    "mobile-overwrite-route-picker",
                    dir_rs,
                    draft_rs,
                    move || {
                        let rules = route_rules();
                        let mut filtered = Vec::new();
                        for (i, r) in rules.into_iter().enumerate() {
                            if Some(i) != editing_idx.get() {
                                filtered.push(r);
                            }
                        }
                        extract_used_rule_sets(&filtered)
                    },
                    move |tok| draft_rs.set(tok),
                )),
        )
        .child(
            view()
                .flex_col()
                .gap(px(6.0))
                .child(
                    text(|| t!("more.overwrite.route_select_outbound"))
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().muted_foreground),
                )
                .child(mobile_select(
                    "mobile-overwrite-route-out-select",
                    || t!("more.overwrite.route_select_outbound"),
                    || t!("more.overwrite.route_select_outbound"),
                    move || {
                        load_outbound_tags(&dir_out)
                            .into_iter()
                            .map(|tag| {
                                let label = match tag.as_str() {
                                    "direct" => {
                                        format!("direct ({})", t!("more.rules.action_direct"))
                                    }
                                    "proxy" => format!("proxy ({})", t!("more.rules.action_proxy")),
                                    "reject" => {
                                        format!("reject ({})", t!("more.rules.action_reject"))
                                    }
                                    _ => tag.clone(),
                                };
                                (tag, label)
                            })
                            .collect()
                    },
                    move || draft_out.get(),
                    move |val| draft_out.set(val),
                )),
        );

    let footer = view()
        .flex_row()
        .gap_3()
        .child(view().flex_1().child(secondary_button(
            "mobile-overwrite-route-rule-cancel",
            || t!("common.cancel"),
            || false,
            move || modal_open.set(false),
        )))
        .child(view().flex_1().child(primary_button(
            "mobile-overwrite-route-rule-add",
            || t!("common.save"),
            || false,
            move || {
                let target = draft_rs.get().trim().to_owned();
                if target.is_empty() {
                    show_toast(t!("more.rules.toast.invalid"));
                    return;
                }
                let edit_i = editing_idx.get();
                let other_rules: Vec<Value> = route_rules()
                    .into_iter()
                    .enumerate()
                    .filter(|(i, _)| Some(*i) != edit_i)
                    .map(|(_, r)| r)
                    .collect();
                if contains_token(&extract_used_rule_sets(&other_rules), &target) {
                    show_toast(t!(
                        "more.rulesets.picker_already_configured",
                        target = target
                    ));
                    return;
                }
                let out = draft_out.get();
                let entry = if out == "reject" {
                    json!({ "rule_set": target, "action": "reject" })
                } else {
                    json!({ "rule_set": target, "outbound": out })
                };
                mutate_section(ui, SingboxSliceKind::Route, |s| {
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
        "mobile-overwrite-route-rule-modal",
        move || {
            if editing_idx.get().is_some() {
                t!("more.overwrite.route_edit_rule")
            } else {
                t!("more.overwrite.route_add_rule")
            }
        },
        move || modal_open.set(false),
        body,
        Some(footer),
    )
}
