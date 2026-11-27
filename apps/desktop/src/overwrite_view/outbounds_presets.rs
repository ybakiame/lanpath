//! `outbounds.json` 策略组草稿状态与「快捷地区自动分组」按需弹窗。

use lanpath_client::singbox_overwrite::{
    NODES_PLACEHOLDER, NodeFilterSpec, RegionGroupPreset, SingboxSliceKind,
    recommended_region_presets,
};
use nsh_base::theme;
use nsh_core::prelude::*;
use serde_json::{Value, json};

use super::forms::mutate_section;
use super::state::OverwriteState;
use crate::ui::button::{ButtonSize, ButtonVariant, button};
use crate::ui::dialog::{DialogSize, form_dialog};
use crate::ui::icon::{Icon, Tone, icon_sized};

/// 可拷贝的出站分组编辑器草稿状态（用于新增与弹窗编辑）。
#[derive(Clone, Copy)]
pub(super) struct OutboundEditorDraft {
    pub(super) open: Signal<bool>,
    pub(super) editing_index: Signal<Option<usize>>,
    pub(super) tag: Signal<String>,
    pub(super) kind: Signal<String>,
    pub(super) default_member: Signal<String>,
    pub(super) include_nodes: Signal<bool>,
    pub(super) filter_include: Signal<String>,
    pub(super) filter_exclude: Signal<String>,
    pub(super) members: Signal<Vec<String>>,
    pub(super) url: Signal<String>,
    pub(super) interval: Signal<String>,
    pub(super) tolerance: Signal<String>,
    pub(super) error: Signal<Option<String>>,
}

impl OutboundEditorDraft {
    pub(super) fn new() -> Self {
        Self {
            open: signal(false),
            editing_index: signal(None),
            tag: signal(String::new()),
            kind: signal("selector".to_owned()),
            default_member: signal(String::new()),
            include_nodes: signal(true),
            filter_include: signal(String::new()),
            filter_exclude: signal(String::new()),
            members: signal(vec!["direct".to_owned()]),
            url: signal("https://www.gstatic.com/generate_204".to_owned()),
            interval: signal("5m".to_owned()),
            tolerance: signal("150".to_owned()),
            error: signal(None),
        }
    }

    pub(super) fn open_add(self) {
        self.editing_index.set(None);
        self.tag.set(String::new());
        self.kind.set("selector".to_owned());
        self.default_member.set(String::new());
        self.include_nodes.set(true);
        self.filter_include.set(String::new());
        self.filter_exclude.set(String::new());
        self.members.set(Vec::new());
        self.url
            .set("https://www.gstatic.com/generate_204".to_owned());
        self.interval.set("5m".to_owned());
        self.tolerance.set("150".to_owned());
        self.error.set(None);
        self.open.set(true);
    }

    pub(super) fn open_edit(self, index: usize, value: &Value) {
        let obj = value.as_object();
        let tag = obj
            .and_then(|o| o.get("tag"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let kind = obj
            .and_then(|o| o.get("type"))
            .and_then(Value::as_str)
            .unwrap_or("selector")
            .to_owned();
        let default_member = obj
            .and_then(|o| o.get("default"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let raw_members: Vec<String> = obj
            .and_then(|o| o.get("outbounds"))
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let include_nodes = raw_members.iter().any(|m| m == NODES_PLACEHOLDER);
        let static_members: Vec<String> = raw_members
            .into_iter()
            .filter(|m| m != NODES_PLACEHOLDER)
            .collect();
        let filter = obj
            .and_then(|o| NodeFilterSpec::from_outbound_map(o).ok().flatten())
            .unwrap_or_default();
        let url = obj
            .and_then(|o| o.get("url"))
            .and_then(Value::as_str)
            .unwrap_or("https://www.gstatic.com/generate_204")
            .to_owned();
        let interval = obj
            .and_then(|o| o.get("interval"))
            .and_then(Value::as_str)
            .unwrap_or("5m")
            .to_owned();
        let tolerance = obj
            .and_then(|o| o.get("tolerance"))
            .and_then(Value::as_u64)
            .map(|n| n.to_string())
            .unwrap_or_else(|| "150".to_owned());

        self.editing_index.set(Some(index));
        self.tag.set(tag);
        self.kind.set(kind);
        self.default_member.set(default_member);
        self.include_nodes.set(include_nodes);
        self.filter_include.set(filter.include);
        self.filter_exclude.set(filter.exclude);
        self.members.set(static_members);
        self.url.set(url);
        self.interval.set(interval);
        self.tolerance.set(tolerance);
        self.error.set(None);
        self.open.set(true);
    }

    pub(super) fn close(self) {
        self.open.set(false);
        self.editing_index.set(None);
        self.error.set(None);
    }

    pub(super) fn toggle_member(self, tag: &str) {
        self.members.update(|list| {
            if let Some(pos) = list.iter().position(|existing| existing == tag) {
                list.remove(pos);
                if self.default_member.get_untracked() == tag {
                    self.default_member.set(String::new());
                }
            } else {
                list.push(tag.to_owned());
            }
        });
    }
}

pub(super) fn region_presets_dialog(
    state: OverwriteState,
    items_memo: Memo<Vec<Value>>,
    cached_nodes: &[String],
    open: Signal<bool>,
) -> AnyElement {
    let zh = t!("nav.overwrite") == "配置切片";
    let mut chips = view().flex_row().flex_wrap().items_center().gap_2();
    for preset in recommended_region_presets() {
        let st = state.clone();
        let tag = preset.tag;
        let label = if zh { preset.label_zh } else { preset.label_en };
        let match_count = count_preset_matches(preset, cached_nodes);
        let has_cache = !cached_nodes.is_empty();
        let exists = computed(move || {
            items_memo.with(|list| {
                list.iter()
                    .any(|item| item.get("tag").and_then(Value::as_str) == Some(tag))
            })
        });
        chips = chips.child(
            button(ButtonVariant::Outline)
                .test_id(format!("overwrite-outbound-preset-{tag}"))
                .size(ButtonSize::Sm)
                .disabled(move || exists.get())
                .prefix(|| icon_sized(Icon::Plus, Tone::Muted, 12.0))
                .label(move || {
                    if exists.get() {
                        format!("{label} · {}", t!("rulesets.market.added"))
                    } else if has_cache {
                        format!("{label} ({match_count})")
                    } else {
                        label.to_owned()
                    }
                })
                .on_press(move || add_region_preset(&st, preset)),
        );
    }

    let body = view()
        .test_id("overwrite-outbound-presets-dialog")
        .flex_col()
        .gap_3()
        .child(
            text(|| t!("overwrite.outbounds.presets_hint"))
                .text_size(px(12.5))
                .text_color(move || theme().muted_foreground),
        )
        .child(chips);

    let footer = view().flex_row().justify_end().child(
        button(ButtonVariant::Primary)
            .test_id("overwrite-outbound-presets-close")
            .size(ButtonSize::Md)
            .label(|| t!("common.close"))
            .on_press(move || open.set(false)),
    );

    form_dialog(
        || t!("overwrite.outbounds.presets_title"),
        DialogSize::Form,
        element_ref(),
        move || open.set(false),
        body,
        footer,
    )
    .into_element()
}

fn count_preset_matches(preset: &RegionGroupPreset, cached_nodes: &[String]) -> usize {
    let spec = NodeFilterSpec {
        include: preset.include_pattern.to_owned(),
        exclude: preset.exclude_pattern.to_owned(),
    };
    let Ok(compiled) = spec.compile() else {
        return 0;
    };
    cached_nodes.iter().filter(|n| compiled.matches(n)).count()
}

fn add_region_preset(state: &OverwriteState, preset: &RegionGroupPreset) {
    let entry = preset.to_outbound_json("urltest");
    let tag = preset.tag.to_owned();
    mutate_section(state, SingboxSliceKind::Outbounds, |section| {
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
}
