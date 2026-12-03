//! `outbounds.json` 快捷地区自动测速分组按需弹窗。

use lanpath_client::singbox_overwrite::{
    NODES_PLACEHOLDER, NodeFilterSpec, RegionGroupPreset, SingboxSliceKind,
    recommended_region_presets,
};
use nsh_base::theme;
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::app_state::MobileState;
use crate::overwrite_view::{OverwriteUiState, mutate_section};
use crate::theme::AppLanguage;
use crate::ui::{primary_button, secondary_button, show_toast};
use crate::ui_overlays::mobile_modal;

pub fn region_presets_modal(
    app: MobileState,
    ui: OverwriteUiState,
    items: impl Fn() -> Vec<Value> + Copy + 'static,
    cached_nodes: Signal<Vec<String>>,
    modal_open: Signal<bool>,
) -> AnyElement {
    let body = view()
        .flex_col()
        .gap_3()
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
                                    t!("more.overwrite.outbounds_region_added", name = lbl)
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
        );

    let footer = primary_button(
        "mobile-overwrite-region-done",
        || t!("common.close"),
        || false,
        move || modal_open.set(false),
    )
    .into_element();

    mobile_modal(
        "mobile-overwrite-region-modal",
        || t!("more.overwrite.outbounds_presets_title"),
        move || modal_open.set(false),
        body,
        Some(footer),
    )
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
