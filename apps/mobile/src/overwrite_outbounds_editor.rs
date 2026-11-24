//! `outbounds.json` 策略组可视化编辑器：`$nodes`、`_filter` 正则实时命中预览与成员勾选。

use lanpath_client::singbox_overwrite::{NODES_PLACEHOLDER, NodeFilterSpec, SingboxSliceKind};
use nsh_base::theme;
use nsh_core::prelude::*;
use serde_json::{Map, Value, json};

use crate::overwrite_view::{OverwriteUiState, mutate_section, toggle_row};
use crate::ui::{primary_button, secondary_button, segment_chip, show_toast, text_field};
use crate::ui_overlays::mobile_modal;

#[derive(Clone, Copy)]
pub struct GroupDraft {
    pub open: Signal<bool>,
    pub editing_index: Signal<Option<usize>>,
    pub tag: Signal<String>,
    pub kind: Signal<String>,
    pub include_nodes: Signal<bool>,
    pub filter_include: Signal<String>,
    pub filter_exclude: Signal<String>,
    pub members: Signal<Vec<String>>,
    pub url: Signal<String>,
    pub interval: Signal<String>,
    pub tolerance: Signal<String>,
}

impl GroupDraft {
    pub fn new() -> Self {
        Self {
            open: signal(false),
            editing_index: signal(None),
            tag: signal(String::new()),
            kind: signal("selector".to_owned()),
            include_nodes: signal(true),
            filter_include: signal(String::new()),
            filter_exclude: signal(String::new()),
            members: signal(Vec::new()),
            url: signal("https://www.gstatic.com/generate_204".to_owned()),
            interval: signal("5m".to_owned()),
            tolerance: signal("150".to_owned()),
        }
    }

    pub fn open_add(self) {
        self.editing_index.set(None);
        self.tag.set(String::new());
        self.kind.set("selector".to_owned());
        self.include_nodes.set(true);
        self.filter_include.set(String::new());
        self.filter_exclude.set(String::new());
        self.members.set(Vec::new());
        self.url
            .set("https://www.gstatic.com/generate_204".to_owned());
        self.interval.set("5m".to_owned());
        self.tolerance.set("150".to_owned());
        self.open.set(true);
    }

    pub fn open_edit(self, index: usize, value: &Value) {
        let obj = value.as_object();
        let raw_members: Vec<String> = obj
            .and_then(|o| o.get("outbounds"))
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let filter = obj
            .and_then(|o| NodeFilterSpec::from_outbound_map(o).ok().flatten())
            .unwrap_or_default();
        self.editing_index.set(Some(index));
        self.tag.set(
            obj.and_then(|o| o.get("tag"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        );
        self.kind.set(
            obj.and_then(|o| o.get("type"))
                .and_then(Value::as_str)
                .unwrap_or("selector")
                .to_owned(),
        );
        self.include_nodes
            .set(raw_members.iter().any(|m| m == NODES_PLACEHOLDER));
        self.members.set(
            raw_members
                .into_iter()
                .filter(|m| m != NODES_PLACEHOLDER)
                .collect(),
        );
        self.filter_include.set(filter.include);
        self.filter_exclude.set(filter.exclude);
        self.url.set(
            obj.and_then(|o| o.get("url"))
                .and_then(Value::as_str)
                .unwrap_or("https://www.gstatic.com/generate_204")
                .to_owned(),
        );
        self.interval.set(
            obj.and_then(|o| o.get("interval"))
                .and_then(Value::as_str)
                .unwrap_or("5m")
                .to_owned(),
        );
        self.tolerance.set(
            obj.and_then(|o| o.get("tolerance"))
                .and_then(Value::as_u64)
                .map(|n| n.to_string())
                .unwrap_or_else(|| "150".to_owned()),
        );
        self.open.set(true);
    }
}

pub fn group_editor_panel(
    ui: OverwriteUiState,
    draft: GroupDraft,
    items: impl Fn() -> Vec<Value> + Copy + 'static,
    cached_nodes: Signal<Vec<String>>,
) -> AnyElement {
    let candidate_members = move || {
        let mut tags = vec!["direct".to_owned()];
        let self_tag = draft.tag.get().trim().to_owned();
        for item in items() {
            if let Some(tag) = item.get("tag").and_then(Value::as_str)
                && tag != self_tag
                && !tags.iter().any(|t| t == tag)
            {
                tags.push(tag.to_owned());
            }
        }
        tags
    };

    let body = view()
        .flex_col()
        .gap_3()
        .child(text_field(
            "mobile-overwrite-ob-tag",
            draft.tag,
            || t!("more.overwrite.outbounds_tag_placeholder"),
            false,
        ))
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(segment_chip(
                    "mobile-overwrite-ob-selector",
                    move || draft.kind.get() == "selector",
                    || "Selector".into(),
                    move || draft.kind.set("selector".to_owned()),
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-overwrite-ob-urltest",
                    move || draft.kind.get() == "urltest",
                    || "URLTest".into(),
                    move || draft.kind.set("urltest".to_owned()),
                ))),
        )
        .child(toggle_row(
            "mobile-overwrite-ob-nodes",
            || t!("more.overwrite.outbounds_include_nodes"),
            move || draft.include_nodes.get(),
            move |v| draft.include_nodes.set(v),
        ))
        .child(when(
            move || draft.include_nodes.get(),
            move || {
                view()
                    .flex_col()
                    .gap_2()
                    .child(text_field(
                        "mobile-overwrite-ob-include",
                        draft.filter_include,
                        || t!("more.overwrite.outbounds_filter_include"),
                        false,
                    ))
                    .child(text_field(
                        "mobile-overwrite-ob-exclude",
                        draft.filter_exclude,
                        || t!("more.overwrite.outbounds_filter_exclude"),
                        false,
                    ))
                    .child(
                        text(move || {
                            let nodes = cached_nodes.get();
                            let spec = NodeFilterSpec {
                                include: draft.filter_include.get(),
                                exclude: draft.filter_exclude.get(),
                            };
                            match spec.compile() {
                                Ok(compiled) => {
                                    let hits = nodes.iter().filter(|n| compiled.matches(n)).count();
                                    t!(
                                        "more.overwrite.outbounds_filter_hits",
                                        hits = hits,
                                        total = nodes.len()
                                    )
                                }
                                Err(err) => err.to_string(),
                            }
                        })
                        .text_size(px(12.0))
                        .text_color(move || theme().muted_foreground),
                    )
            },
        ))
        .child(when(
            move || draft.kind.get() == "urltest",
            move || {
                view()
                    .flex_col()
                    .gap_2()
                    .child(text_field(
                        "mobile-overwrite-ob-url",
                        draft.url,
                        || "https://www.gstatic.com/generate_204".into(),
                        false,
                    ))
                    .child(
                        view()
                            .flex_row()
                            .gap_2()
                            .child(view().flex_1().child(text_field(
                                "mobile-overwrite-ob-interval",
                                draft.interval,
                                || "5m".into(),
                                false,
                            )))
                            .child(view().flex_1().child(text_field(
                                "mobile-overwrite-ob-tolerance",
                                draft.tolerance,
                                || "150".into(),
                                false,
                            ))),
                    )
            },
        ))
        .child(
            text(|| t!("more.overwrite.outbounds_members_label"))
                .text_size(px(12.5))
                .text_color(move || theme().muted_foreground),
        )
        .child(view().flex_row().flex_wrap().gap_2().child(each(
            candidate_members,
            |t| t.clone(),
            move |m_sig, _| {
                let tag = m_sig.get();
                let t_sel = tag.clone();
                let t_lbl = tag.clone();
                let t_clk = tag;
                segment_chip(
                    "mobile-overwrite-ob-member-chip",
                    move || draft.members.get().iter().any(|m| m == &t_sel),
                    move || t_lbl.clone(),
                    move || toggle_member(draft, &t_clk),
                )
            },
        )));

    let footer = view()
        .flex_row()
        .gap_3()
        .child(view().flex_1().child(secondary_button(
            "mobile-overwrite-ob-cancel",
            || t!("common.cancel"),
            || false,
            move || draft.open.set(false),
        )))
        .child(view().flex_1().child(primary_button(
            "mobile-overwrite-ob-save",
            || t!("common.save"),
            || false,
            move || save_group(ui, draft),
        )))
        .into_element();

    mobile_modal(
        "mobile-overwrite-outbound-editor",
        move || {
            if draft.editing_index.get().is_some() {
                t!("more.overwrite.outbounds_edit_group")
            } else {
                t!("more.overwrite.outbounds_add_group")
            }
        },
        move || draft.open.set(false),
        body,
        Some(footer),
    )
}

fn toggle_member(draft: GroupDraft, tag: &str) {
    let mut list = draft.members.get();
    if let Some(pos) = list.iter().position(|x| x == tag) {
        list.remove(pos);
    } else {
        list.push(tag.to_owned());
    }
    draft.members.set(list);
    haptic(Haptic::Selection);
}

fn save_group(ui: OverwriteUiState, draft: GroupDraft) {
    let tag = draft.tag.get().trim().to_owned();
    if tag.is_empty() {
        show_toast(t!("more.rules.toast.invalid"));
        return;
    }
    let mut outbounds = draft.members.get();
    if draft.include_nodes.get() {
        outbounds.push(NODES_PLACEHOLDER.to_owned());
    }
    if outbounds.is_empty() {
        show_toast(t!("more.overwrite.toast.outbound_empty"));
        return;
    }
    let kind = draft.kind.get();
    let mut obj = Map::new();
    obj.insert("type".into(), Value::String(kind.clone()));
    obj.insert("tag".into(), Value::String(tag));
    obj.insert(
        "outbounds".into(),
        Value::Array(outbounds.into_iter().map(Value::String).collect()),
    );
    if draft.include_nodes.get() {
        let spec = NodeFilterSpec {
            include: draft.filter_include.get().trim().to_owned(),
            exclude: draft.filter_exclude.get().trim().to_owned(),
        };
        if let Err(err) = spec.compile() {
            show_toast(err.to_string());
            return;
        }
        if !spec.is_empty() {
            let mut f = Map::new();
            if !spec.include.is_empty() {
                f.insert("include".into(), Value::String(spec.include));
            }
            if !spec.exclude.is_empty() {
                f.insert("exclude".into(), Value::String(spec.exclude));
            }
            obj.insert("_filter".into(), Value::Object(f));
        }
    }
    if kind == "urltest" {
        let url = draft.url.get().trim().to_owned();
        if !url.is_empty() {
            obj.insert("url".into(), Value::String(url));
        }
        let interval = draft.interval.get().trim().to_owned();
        if !interval.is_empty() {
            obj.insert("interval".into(), Value::String(interval));
        }
        if let Ok(tol) = draft.tolerance.get().trim().parse::<u64>() {
            obj.insert("tolerance".into(), json!(tol));
        }
    }
    let built = Value::Object(obj);
    let edit_idx = draft.editing_index.get();
    mutate_section(ui, SingboxSliceKind::Outbounds, |s| {
        if let Some(arr) = s.as_array_mut() {
            if let Some(i) = edit_idx
                && i < arr.len()
            {
                arr[i] = built;
            } else {
                arr.push(built);
            }
        }
    });
    draft.open.set(false);
    haptic(Haptic::Selection);
}
