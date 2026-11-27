//! `overwrite/sing-box/outbounds.json` 可视化出站策略与节点分组表单：
//! - 策略分组（`selector` / `urltest`）独立列表，展示实时命中数与精简成员/正则摘要
//! - 一键生成常用地区自动测速分组收入按需 `form_dialog`；内置基础出站（`direct` / `block`）底部只读隔离

use lanpath_client::singbox_overwrite::{
    NODES_PLACEHOLDER, NodeFilterSpec, SingboxSliceKind, is_builtin_base_outbound,
    match_outbound_nodes,
};
use nsh_base::theme;
use nsh_core::prelude::*;
use serde_json::Value;

use super::forms::{mutate_section, parse_active_json};
use super::outbounds_editor::outbound_editor_dialog;
use super::outbounds_presets::{OutboundEditorDraft, region_presets_dialog};
use super::state::OverwriteState;
use crate::singbox_overwrite::SingboxOverwriteService;
use crate::ui::button::{ButtonSize, ButtonVariant, button};
use crate::ui::icon::{Icon, Tone, icon_sized};
use crate::ui::layout::section_title;
use crate::ui::{BadgeVariant, badge};

pub(super) fn outbounds_form(state: OverwriteState) -> impl IntoElement {
    let list_state = state.clone();
    let items_memo = computed(move || {
        parse_active_json(&list_state)
            .and_then(|v| v.get("outbounds").and_then(Value::as_array).cloned())
            .unwrap_or_default()
    });
    let group_entries = computed(move || {
        items_memo.with(|list| {
            list.iter()
                .enumerate()
                .filter(|(_, v)| !is_builtin_base_outbound(v))
                .map(|(i, v)| (i, v.clone()))
                .collect::<Vec<(usize, Value)>>()
        })
    });
    let builtin_entries = computed(move || {
        items_memo.with(|list| {
            list.iter()
                .filter(|v| is_builtin_base_outbound(v))
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let cached_nodes = SingboxOverwriteService::open()
        .map(|s| s.load_active_subscription_node_tags())
        .unwrap_or_default();
    let draft = OutboundEditorDraft::new();
    let presets_open = signal(false);
    let preset_state = state.clone();
    let row_state = state.clone();
    let editor_state = state;
    let nodes_for_presets = cached_nodes.clone();
    let nodes_for_rows = cached_nodes.clone();
    let nodes_for_editor = cached_nodes;

    view()
        .flex_col()
        .gap_3()
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(section_title(|| t!("overwrite.outbounds.groups_title")))
                        .child(badge(BadgeVariant::Outline, move || {
                            group_entries.with(Vec::len).to_string()
                        })),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            button(ButtonVariant::Outline)
                                .test_id("overwrite-outbound-presets-open")
                                .size(ButtonSize::Sm)
                                .prefix(|| icon_sized(Icon::Layers, Tone::Muted, 13.0))
                                .label(|| t!("overwrite.outbounds.presets_btn"))
                                .on_press(move || presets_open.set(true)),
                        )
                        .child(
                            button(ButtonVariant::Primary)
                                .test_id("overwrite-outbound-open-add")
                                .size(ButtonSize::Sm)
                                .prefix(|| icon_sized(Icon::Plus, Tone::OnPrimary, 13.0))
                                .label(|| t!("overwrite.outbounds.add_group"))
                                .on_press(move || draft.open_add()),
                        ),
                ),
        )
        .child(
            text(|| t!("overwrite.outbounds.flow_hint"))
                .text_size(px(12.0))
                .text_color(move || theme().muted_foreground),
        )
        .child(when(
            move || group_entries.with(Vec::is_empty),
            || {
                view()
                    .px_3()
                    .py_3()
                    .rounded(move || theme().radius)
                    .bg(move || theme().muted.opacity(0.25))
                    .border(px(1.0))
                    .border_color(move || theme().border.opacity(0.6))
                    .child(
                        text(|| t!("overwrite.outbounds.groups_empty"))
                            .text_size(px(12.5))
                            .text_color(move || theme().muted_foreground),
                    )
            },
        ))
        .child(view().flex_col().gap_2().child(each(
            group_entries,
            |(true_idx, item)| format!("{true_idx}:{item}"),
            move |entry, list_pos| {
                outbound_row(
                    row_state.clone(),
                    draft,
                    entry,
                    list_pos,
                    group_entries,
                    nodes_for_rows.clone(),
                )
            },
        )))
        .child(when(
            move || !builtin_entries.with(Vec::is_empty),
            move || {
                view()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .rounded(move || theme().radius)
                    .bg(move || theme().muted.opacity(0.2))
                    .border(px(1.0))
                    .border_color(move || theme().border.opacity(0.5))
                    .child(
                        view()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                text(|| t!("overwrite.outbounds.builtin_title"))
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(move || theme().foreground),
                            )
                            .child(
                                text(|| t!("overwrite.outbounds.builtin_hint"))
                                    .text_size(px(11.5))
                                    .text_color(move || theme().muted_foreground),
                            ),
                    )
                    .child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .children(builtin_entries.get().into_iter().map(|entry| {
                                let tag = entry
                                    .get("tag")
                                    .and_then(Value::as_str)
                                    .unwrap_or("—")
                                    .to_owned();
                                badge(BadgeVariant::Outline, move || tag.clone())
                            })),
                    )
            },
        ))
        .child(when(
            move || presets_open.get(),
            move || {
                region_presets_dialog(
                    preset_state.clone(),
                    items_memo,
                    &nodes_for_presets,
                    presets_open,
                )
            },
        ))
        .child(when(
            move || draft.open.get(),
            move || {
                outbound_editor_dialog(
                    editor_state.clone(),
                    draft,
                    items_memo,
                    nodes_for_editor.clone(),
                )
            },
        ))
}

fn kind_badge_label(kind: &str) -> String {
    match kind {
        "selector" => t!("overwrite.outbounds.type_selector"),
        "urltest" => t!("overwrite.outbounds.type_urltest"),
        other => other.to_owned(),
    }
}

fn summarize_outbound(obj: &Value) -> String {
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

fn swap_strategy_group(state: &OverwriteState, true_idx: usize, delta: isize) {
    mutate_section(state, SingboxSliceKind::Outbounds, |s| {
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
}

fn outbound_row(
    state: OverwriteState,
    draft: OutboundEditorDraft,
    entry: ReadSignal<(usize, Value)>,
    list_pos: ReadSignal<usize>,
    group_entries: Memo<Vec<(usize, Value)>>,
    cached_nodes: Vec<String>,
) -> impl IntoElement {
    let (true_idx, obj) = entry.get_untracked();
    let tag = obj
        .get("tag")
        .and_then(Value::as_str)
        .unwrap_or("—")
        .to_owned();
    let tag_edit_id = tag.clone();
    let tag_del_id = tag.clone();
    let kind = obj
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_owned();
    let is_group = kind == "selector" || kind == "urltest";
    let kind_variant = if kind == "selector" {
        BadgeVariant::Default
    } else {
        BadgeVariant::Outline
    };
    let kind_text = kind_badge_label(&kind);
    let has_cache = !cached_nodes.is_empty();
    let hits_label = match_outbound_nodes(&obj, &cached_nodes).map(|(hits, _)| {
        if has_cache {
            t!("overwrite.outbounds.hits_badge", hits = hits)
        } else {
            NODES_PLACEHOLDER.to_owned()
        }
    });
    let show_hits = hits_label.is_some();
    let hits_text = hits_label.unwrap_or_default();
    let summary = summarize_outbound(&obj);
    let has_summary = !summary.is_empty();

    let edit_obj = obj;
    let up_state = state.clone();
    let down_state = state.clone();
    let del_state = state;

    view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .px_3()
        .py_2()
        .rounded(move || theme().radius)
        .bg(move || theme().muted.opacity(0.35))
        .border(px(1.0))
        .border_color(move || theme().border)
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_col()
                .gap(px(3.0))
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(badge(kind_variant, move || kind_text.clone()))
                        .child(
                            text(move || tag.clone())
                                .text_size(px(13.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().foreground),
                        )
                        .child(when(
                            move || show_hits,
                            move || {
                                let label = hits_text.clone();
                                badge(BadgeVariant::Success, move || label.clone())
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
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .child(when(
                    move || is_group,
                    move || {
                        let edit_obj = edit_obj.clone();
                        let tid = tag_edit_id.clone();
                        button(ButtonVariant::Ghost)
                            .test_id(format!("overwrite-outbound-edit-{tid}"))
                            .size(ButtonSize::Sm)
                            .label(|| t!("rulesets.edit"))
                            .on_press(move || draft.open_edit(true_idx, &edit_obj))
                    },
                ))
                .child(
                    button(ButtonVariant::Ghost)
                        .size(ButtonSize::Sm)
                        .disabled(move || list_pos.get() == 0)
                        .label(|| t!("rules.up"))
                        .on_press(move || swap_strategy_group(&up_state, true_idx, -1)),
                )
                .child(
                    button(ButtonVariant::Ghost)
                        .size(ButtonSize::Sm)
                        .disabled(move || list_pos.get() + 1 >= group_entries.with(Vec::len))
                        .label(|| t!("rules.down"))
                        .on_press(move || swap_strategy_group(&down_state, true_idx, 1)),
                )
                .child(
                    button(ButtonVariant::Ghost)
                        .test_id(format!("overwrite-outbound-delete-{tag_del_id}"))
                        .size(ButtonSize::Sm)
                        .label(|| t!("rules.delete"))
                        .on_press(move || {
                            mutate_section(&del_state, SingboxSliceKind::Outbounds, |s| {
                                if let Some(arr) = s.as_array_mut()
                                    && true_idx < arr.len()
                                {
                                    arr.remove(true_idx);
                                }
                            });
                        }),
                ),
        )
}
