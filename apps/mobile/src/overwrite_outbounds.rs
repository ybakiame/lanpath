//! `outbounds.json` 切片可视化表单：
//! - 策略分组（`selector` / `urltest`）独立列表，支持命中节点数展示、点击编辑、排序与更多菜单
//! - 快捷地区分组收入按需弹层；系统内置出站（`direct` / `block`）在底部只读展示

use std::rc::Rc;

use lanpath_client::singbox_overwrite::{
    NODES_PLACEHOLDER, NodeFilterSpec, SingboxSliceKind, is_builtin_base_outbound,
    match_outbound_nodes,
};
use nsh_base::{button, theme};
use nsh_core::prelude::*;
use serde_json::Value;

use crate::app_state::MobileState;
use crate::overwrite_outbounds_editor::{GroupDraft, group_editor_panel};
use crate::overwrite_outbounds_presets::region_presets_modal;
use crate::overwrite_view::{
    OverwriteUiState, load_active_node_tags, mutate_section, parse_active_json,
};
use crate::ui::{Tone, card, pill, primary_button, secondary_button};
use crate::ui_compact::{RowAction, row_more_popover};

pub fn outbounds_form(app: MobileState, ui: OverwriteUiState) -> AnyElement {
    let cached_nodes = signal(load_active_node_tags(&app.data_dir()));
    let draft = GroupDraft::new();
    let region_modal = signal(false);

    let items = move || {
        parse_active_json(ui)
            .and_then(|v| v.get("outbounds").and_then(Value::as_array).cloned())
            .unwrap_or_default()
    };
    let group_entries = move || {
        items()
            .into_iter()
            .enumerate()
            .filter(|(_, v)| !is_builtin_base_outbound(v))
            .collect::<Vec<(usize, Value)>>()
    };
    let builtin_entries = move || {
        items()
            .into_iter()
            .filter(is_builtin_base_outbound)
            .collect::<Vec<Value>>()
    };

    view()
        .flex_col()
        .gap_3()
        .child(
            card()
                .test_id("mobile-overwrite-outbounds-list")
                .child(
                    view()
                        .flex_col()
                        .gap_2()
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
                                            text(|| t!("more.overwrite.outbounds_groups_title"))
                                                .text_size(px(15.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(move || theme().foreground),
                                        )
                                        .child(pill(Tone::Neutral, move || {
                                            group_entries().len().to_string()
                                        })),
                                )
                                .child(primary_button(
                                    "mobile-overwrite-outbound-add",
                                    || t!("more.overwrite.outbounds_add_group"),
                                    || false,
                                    move || draft.open_add(),
                                )),
                        )
                        .child(
                            view()
                                .flex_row()
                                .flex_wrap()
                                .gap_2()
                                .child(secondary_button(
                                    "mobile-overwrite-region-open",
                                    || t!("more.overwrite.outbounds_region_btn"),
                                    || false,
                                    move || region_modal.set(true),
                                )),
                        ),
                )
                .child(
                    text(|| t!("more.overwrite.outbounds_flow_hint"))
                        .text_size(px(12.0))
                        .text_color(move || theme().muted_foreground),
                )
                .child(when(
                    move || group_entries().is_empty(),
                    || {
                        view()
                            .p_4()
                            .rounded(move || theme().radius)
                            .bg(move || theme().background)
                            .border(px(1.0))
                            .border_color(move || theme().border.opacity(0.28_f32))
                            .child(
                                text(|| t!("more.overwrite.outbounds_groups_empty"))
                                    .text_size(px(12.5))
                                    .text_color(move || theme().muted_foreground),
                            )
                    },
                ))
                .child(each(
                    group_entries,
                    |(true_idx, item)| format!("{true_idx}:{item}"),
                    move |entry_sig, list_pos| {
                        outbound_row(ui, draft, entry_sig, list_pos, group_entries, cached_nodes)
                    },
                )),
        )
        .child(when(
            move || !builtin_entries().is_empty(),
            move || {
                card()
                    .test_id("mobile-overwrite-outbounds-builtin")
                    .child(
                        view()
                            .flex_col()
                            .gap_1()
                            .child(
                                text(|| t!("more.overwrite.outbounds_builtin_title"))
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(move || theme().foreground),
                            )
                            .child(
                                text(|| t!("more.overwrite.outbounds_builtin_hint"))
                                    .text_size(px(12.0))
                                    .text_color(move || theme().muted_foreground),
                            ),
                    )
                    .child(view().flex_row().flex_wrap().gap_2().children(
                        builtin_entries().into_iter().map(|entry| {
                            let tag = entry
                                .get("tag")
                                .and_then(Value::as_str)
                                .unwrap_or("—")
                                .to_owned();
                            let kind = entry
                                .get("type")
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                                .to_owned();
                            let label = if kind.is_empty() || kind == tag {
                                tag
                            } else {
                                format!("{tag} ({kind})")
                            };
                            pill(Tone::Neutral, move || label.clone())
                        }),
                    ))
            },
        ))
        .child(when(
            move || region_modal.get(),
            move || region_presets_modal(app, ui, items, cached_nodes, region_modal),
        ))
        .child(when(
            move || draft.open.get(),
            move || group_editor_panel(ui, draft, items, cached_nodes),
        ))
        .into_element()
}

fn group_kind_label(kind: &str) -> String {
    match kind {
        "selector" => t!("more.overwrite.outbounds_type_selector"),
        "urltest" => t!("more.overwrite.outbounds_type_urltest"),
        other => other.to_owned(),
    }
}

fn format_group_summary(obj: &Value) -> String {
    let mut parts: Vec<String> = obj
        .get("outbounds")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .filter(|m| *m != NODES_PLACEHOLDER)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    if let Some(def) = obj.get("default").and_then(Value::as_str)
        && !def.trim().is_empty()
    {
        parts.push(format!("def:{def}"));
    }
    if let Some(f) = obj
        .as_object()
        .and_then(|o| NodeFilterSpec::from_outbound_map(o).ok().flatten())
        .filter(|f| !f.is_empty())
    {
        if !f.include.is_empty() {
            parts.push(format!("+{}", f.include));
        }
        if !f.exclude.is_empty() {
            parts.push(format!("-{}", f.exclude));
        }
    }
    parts.join(" · ")
}

fn outbound_row(
    ui: OverwriteUiState,
    draft: GroupDraft,
    entry_sig: ReadSignal<(usize, Value)>,
    list_pos: ReadSignal<usize>,
    group_entries: impl Fn() -> Vec<(usize, Value)> + Copy + 'static,
    cached_nodes: Signal<Vec<String>>,
) -> impl IntoElement {
    let (true_idx, obj) = entry_sig.get_untracked();
    let tag = obj
        .get("tag")
        .and_then(Value::as_str)
        .unwrap_or("—")
        .to_owned();
    let kind = obj
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_owned();
    let is_group = kind == "selector" || kind == "urltest";
    let kind_tone = if kind == "selector" {
        Tone::Primary
    } else {
        Tone::Neutral
    };
    let kind_text = group_kind_label(&kind);
    let cached = cached_nodes.get_untracked();
    let hits_label = match_outbound_nodes(&obj, &cached).map(|(hits, _)| {
        if cached.is_empty() {
            NODES_PLACEHOLDER.to_owned()
        } else {
            t!("more.overwrite.outbounds_hits_badge", hits = hits)
        }
    });
    let show_hits = hits_label.is_some();
    let hits_text = hits_label.unwrap_or_default();
    let summary = format_group_summary(&obj);
    let has_summary = !summary.is_empty();
    let edit_tap = obj.clone();
    let edit_menu = obj;
    let total_groups = group_entries().len();
    let pos_now = list_pos.get_untracked();

    let mut actions = Vec::new();
    if is_group {
        let obj_c = edit_menu;
        actions.push(RowAction {
            test_id: format!("mobile-overwrite-ob-edit-{pos_now}"),
            label: t!("subscriptions.edit"),
            destructive: false,
            disabled: false,
            on_press: Rc::new(move || draft.open_edit(true_idx, &obj_c)),
        });
    }
    actions.push(RowAction {
        test_id: format!("mobile-overwrite-ob-up-{pos_now}"),
        label: t!("more.rules.move_up"),
        destructive: false,
        disabled: pos_now == 0,
        on_press: Rc::new(move || swap_strategy_group(ui, true_idx, -1)),
    });
    actions.push(RowAction {
        test_id: format!("mobile-overwrite-ob-down-{pos_now}"),
        label: t!("more.rules.move_down"),
        destructive: false,
        disabled: pos_now + 1 >= total_groups,
        on_press: Rc::new(move || swap_strategy_group(ui, true_idx, 1)),
    });
    actions.push(RowAction {
        test_id: format!("mobile-overwrite-ob-del-{pos_now}"),
        label: t!("common.delete"),
        destructive: true,
        disabled: false,
        on_press: Rc::new(move || {
            mutate_section(ui, SingboxSliceKind::Outbounds, |s| {
                if let Some(arr) = s.as_array_mut()
                    && true_idx < arr.len()
                {
                    arr.remove(true_idx);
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
                .flex_col()
                .gap(px(3.0))
                .on_press(move || {
                    if is_group {
                        draft.open_edit(true_idx, &edit_tap);
                        haptic(Haptic::Selection);
                    }
                })
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(pill(kind_tone, move || kind_text.clone()))
                        .child(
                            text(tag)
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().foreground),
                        )
                        .child(when(
                            move || show_hits,
                            move || {
                                let label = hits_text.clone();
                                pill(Tone::Success, move || label.clone())
                            },
                        )),
                )
                .child(when(
                    move || has_summary,
                    move || {
                        let summary_c = summary.clone();
                        text(move || summary_c.clone())
                            .text_size(px(11.5))
                            .text_color(move || theme().muted_foreground)
                    },
                )),
        )
        .child(row_more_popover(
            format!("mobile-overwrite-ob-more-{pos_now}"),
            format!("mobile-overwrite-ob-menu-{pos_now}"),
            actions,
        ))
}

fn swap_strategy_group(ui: OverwriteUiState, true_idx: usize, delta: isize) {
    mutate_section(ui, SingboxSliceKind::Outbounds, |s| {
        let Some(arr) = s.as_array_mut() else {
            return;
        };
        let group_indices: Vec<usize> = arr
            .iter()
            .enumerate()
            .filter(|(_, v)| !is_builtin_base_outbound(v))
            .map(|(i, _)| i)
            .collect();
        let Some(pos) = group_indices.iter().position(|&i| i == true_idx) else {
            return;
        };
        let next = pos as isize + delta;
        if next >= 0 && (next as usize) < group_indices.len() {
            arr.swap(group_indices[pos], group_indices[next as usize]);
        }
    });
    haptic(Haptic::Selection);
}
