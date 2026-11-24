//! `outbounds.json` 切片可视化表单（对齐桌面端）：
//! 一键生成常用地区自动测速分组（HK/TW/JP/SG/US/EU 并自动加入 `proxy`）与已有策略组列表管理。

use lanpath_client::singbox_overwrite::{
    NODES_PLACEHOLDER, NodeFilterSpec, RegionGroupPreset, SingboxSliceKind,
    recommended_region_presets,
};
use nsh_base::theme;
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::app_state::MobileState;
use crate::overwrite_outbounds_editor::{GroupDraft, group_editor_panel};
use crate::overwrite_view::{
    OverwriteUiState, load_active_node_tags, mutate_section, parse_active_json,
};
use crate::theme::AppLanguage;
use crate::ui::{Tone, card, danger_button, pill, primary_button, secondary_button, show_toast};

pub fn outbounds_form(app: MobileState, ui: OverwriteUiState) -> AnyElement {
    let cached_nodes = signal(load_active_node_tags(&app.data_dir()));
    let draft = GroupDraft::new();

    let items = move || {
        parse_active_json(ui)
            .and_then(|v| v.get("outbounds").and_then(Value::as_array).cloned())
            .unwrap_or_default()
    };

    view()
        .flex_col()
        .gap_3()
        .child(region_presets_card(app, ui, items, cached_nodes))
        .child(
            card()
                .test_id("mobile-overwrite-outbounds-list")
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            text(|| t!("more.overwrite.outbounds_groups_title"))
                                .text_size(px(15.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().foreground),
                        )
                        .child(primary_button(
                            "mobile-overwrite-outbound-add",
                            || t!("more.overwrite.outbounds_add_group"),
                            || false,
                            move || draft.open_add(),
                        )),
                )
                .child(when(
                    move || draft.open.get(),
                    move || group_editor_panel(ui, draft, items, cached_nodes),
                ))
                .child(each(
                    items,
                    |item: &Value| item.to_string(),
                    move |item_sig, idx| outbound_row(ui, draft, item_sig, idx, items),
                )),
        )
        .into_element()
}

fn region_presets_card(
    app: MobileState,
    ui: OverwriteUiState,
    items: impl Fn() -> Vec<Value> + Copy + 'static,
    cached_nodes: Signal<Vec<String>>,
) -> impl IntoElement {
    card()
        .test_id("mobile-overwrite-region-presets")
        .child(
            text(|| t!("more.overwrite.outbounds_presets_title"))
                .text_size(px(15.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            text(|| t!("more.overwrite.outbounds_presets_hint"))
                .text_size(px(12.5))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            view().flex_row().flex_wrap().gap_2().children(
                recommended_region_presets()
                    .iter()
                    .copied()
                    .map(move |preset| {
                        let tag = preset.tag;
                        secondary_button(
                            "mobile-overwrite-region-chip",
                            move || {
                                let zh = app.prefs.get().language == AppLanguage::ZhCn;
                                let lbl = if zh { preset.label_zh } else { preset.label_en };
                                let exists = items()
                                    .iter()
                                    .any(|it| it.get("tag").and_then(Value::as_str) == Some(tag));
                                if exists {
                                    format!("{lbl} ✓")
                                } else {
                                    let nodes = cached_nodes.get();
                                    if nodes.is_empty() {
                                        lbl.to_owned()
                                    } else {
                                        format!("{lbl} ({})", count_preset_matches(preset, &nodes))
                                    }
                                }
                            },
                            move || {
                                items()
                                    .iter()
                                    .any(|it| it.get("tag").and_then(Value::as_str) == Some(tag))
                            },
                            move || add_region_preset(ui, preset),
                        )
                    }),
            ),
        )
}

fn outbound_row(
    ui: OverwriteUiState,
    draft: GroupDraft,
    item_sig: ReadSignal<Value>,
    idx: ReadSignal<usize>,
    items: impl Fn() -> Vec<Value> + Copy + 'static,
) -> impl IntoElement {
    let obj = item_sig.get_untracked();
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
    let members: Vec<String> = obj
        .get("outbounds")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let has_nodes = members.iter().any(|v| v == NODES_PLACEHOLDER);
    let member_summary = {
        let mut parts: Vec<String> = members
            .iter()
            .filter(|m| m.as_str() != NODES_PLACEHOLDER)
            .cloned()
            .collect();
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
    };
    let has_summary = !member_summary.is_empty();
    let edit_obj = obj;

    view()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded(px(12.0))
        .bg(move || theme().background)
        .border(px(1.0))
        .border_color(move || theme().border.opacity(0.32_f32))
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
                        .child(pill(Tone::Neutral, move || kind.clone()))
                        .child(
                            text(tag)
                                .text_size(px(14.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().foreground),
                        ),
                )
                .child(when(
                    move || has_nodes,
                    || pill(Tone::Success, || NODES_PLACEHOLDER.to_owned()),
                )),
        )
        .child(when(
            move || has_summary,
            move || {
                let summary = member_summary.clone();
                text(move || summary.clone())
                    .text_size(px(12.0))
                    .text_color(move || theme().muted_foreground)
            },
        ))
        .child(
            view()
                .flex_row()
                .justify_between()
                .gap_2()
                .child(
                    view()
                        .flex_row()
                        .gap_2()
                        .child(when(
                            move || is_group,
                            move || {
                                let obj_c = edit_obj.clone();
                                secondary_button(
                                    "mobile-overwrite-ob-edit",
                                    || t!("subscriptions.edit"),
                                    || false,
                                    move || draft.open_edit(idx.get(), &obj_c),
                                )
                            },
                        ))
                        .child(secondary_button(
                            "mobile-overwrite-ob-up",
                            || "↑".into(),
                            move || idx.get() == 0,
                            move || swap_outbound(ui, idx.get(), -1),
                        ))
                        .child(secondary_button(
                            "mobile-overwrite-ob-down",
                            || "↓".into(),
                            move || idx.get() + 1 >= items().len(),
                            move || swap_outbound(ui, idx.get(), 1),
                        )),
                )
                .child(danger_button(
                    "mobile-overwrite-ob-del",
                    || t!("common.delete"),
                    || false,
                    move || {
                        mutate_section(ui, SingboxSliceKind::Outbounds, |s| {
                            let i = idx.get();
                            if let Some(arr) = s.as_array_mut()
                                && i < arr.len()
                            {
                                arr.remove(i);
                            }
                        });
                        haptic(Haptic::Selection);
                    },
                )),
        )
}

fn swap_outbound(ui: OverwriteUiState, idx: usize, delta: isize) {
    mutate_section(ui, SingboxSliceKind::Outbounds, |s| {
        if let Some(arr) = s.as_array_mut() {
            let next = idx as isize + delta;
            if next >= 0 && (next as usize) < arr.len() && idx < arr.len() {
                arr.swap(idx, next as usize);
            }
        }
    });
    haptic(Haptic::Selection);
}

fn count_preset_matches(preset: RegionGroupPreset, cached_nodes: &[String]) -> usize {
    let spec = NodeFilterSpec {
        include: preset.include_pattern.to_owned(),
        exclude: preset.exclude_pattern.to_owned(),
    };
    let Ok(compiled) = spec.compile() else {
        return 0;
    };
    cached_nodes.iter().filter(|n| compiled.matches(n)).count()
}

fn add_region_preset(ui: OverwriteUiState, preset: RegionGroupPreset) {
    let entry = preset.to_outbound_json("urltest");
    let tag = preset.tag.to_owned();
    mutate_section(ui, SingboxSliceKind::Outbounds, |section| {
        let Some(arr) = section.as_array_mut() else {
            return;
        };
        if arr
            .iter()
            .any(|item| item.get("tag").and_then(Value::as_str) == Some(tag.as_str()))
        {
            return;
        }
        if let Some(proxy_group) = arr
            .iter_mut()
            .find(|item| item.get("tag").and_then(Value::as_str) == Some("proxy"))
            && let Some(members) = proxy_group
                .get_mut("outbounds")
                .and_then(Value::as_array_mut)
            && !members.iter().any(|m| m.as_str() == Some(tag.as_str()))
        {
            let pos = members
                .iter()
                .position(|m| m.as_str() == Some(NODES_PLACEHOLDER))
                .unwrap_or(members.len());
            members.insert(pos, json!(tag));
        }
        arr.push(entry);
    });
    haptic(Haptic::Selection);
    show_toast(t!("more.overwrite.toast.region_added", tag = preset.tag));
}
