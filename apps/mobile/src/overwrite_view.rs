//! sing-box 分段覆写切片工作台（`<data_root>/overwrite/sing-box/*.json`）：
//! 对齐桌面端双模式（可视化表单 / JSON 源码），覆盖 `log` / `dns` / `route` / `outbounds` / `experimental` 5 个切片。

use lanpath_client::SubscriptionStore;
use lanpath_client::singbox_overwrite::{
    SingboxOverwriteStore, SingboxSliceKind, format_json, parse_and_validate_slice,
};
use nsh_base::{input as base_input, theme};
use nsh_core::prelude::*;
use serde_json::Value;

use crate::app_state::MobileState;
use crate::overwrite_dns::dns_form;
use crate::overwrite_forms::{experimental_form, log_form, route_form};
use crate::overwrite_outbounds::outbounds_form;
use crate::storage::load_config;
use crate::ui::{
    Tone, card, danger_button, mobile_switch, pill, primary_button, secondary_button, segment_chip,
    show_toast,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditMode {
    Form,
    Json,
}

#[derive(Clone, Copy)]
pub struct OverwriteUiState {
    pub selected: Signal<SingboxSliceKind>,
    pub edit_mode: Signal<EditMode>,
    pub editor_text: Signal<String>,
    pub saved_text: Signal<String>,
    pub customized: Signal<bool>,
}

pub fn overwrite_page(app: MobileState) -> AnyElement {
    let store = SingboxOverwriteStore::new(app.data_dir());
    let _ = store.ensure_initialized();
    let bundle = store.load_bundle_resilient();
    let initial_kind = SingboxSliceKind::Route;
    let initial_raw = store.load_raw(initial_kind).unwrap_or_default();

    let ui = OverwriteUiState {
        selected: signal(initial_kind),
        edit_mode: signal(EditMode::Form),
        editor_text: signal(initial_raw.clone()),
        saved_text: signal(initial_raw),
        customized: signal(bundle.is_slice_customized(initial_kind)),
    };

    scroll()
        .flex_1()
        .min_h(px(0.0))
        .child(
            view()
                .flex_col()
                .gap_3()
                .p_4()
                .pb(px(28.0))
                .child(
                    text(|| t!("nav.overwrite"))
                        .text_size(px(24.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || theme().foreground),
                )
                .child(header_and_tabs_card(app, ui))
                .child(when(
                    move || ui.edit_mode.get() == EditMode::Form,
                    move || form_dispatch_card(app, ui),
                ))
                .child(when(
                    move || ui.edit_mode.get() == EditMode::Json,
                    move || json_editor_card(ui),
                ))
                .child(action_bar_card(app, ui)),
        )
        .into_element()
}

fn header_and_tabs_card(app: MobileState, ui: OverwriteUiState) -> impl IntoElement {
    card()
        .test_id("mobile-overwrite-card")
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(|| t!("more.overwrite.title"))
                        .text_size(px(17.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(when(
                            move || ui.editor_text.get() != ui.saved_text.get(),
                            || pill(Tone::Warning, || t!("more.overwrite.unsaved")),
                        ))
                        .child(pill(Tone::Primary, move || {
                            if ui.customized.get() {
                                t!("more.overwrite.customized")
                            } else {
                                t!("more.overwrite.default")
                            }
                        })),
                ),
        )
        .child(
            text(move || {
                format!(
                    "{} · {}",
                    ui.selected.get().file_name(),
                    t!("more.overwrite.hint")
                )
            })
            .text_size(px(13.0))
            .text_color(move || theme().muted_foreground),
        )
        .child(
            view().flex_row().flex_wrap().gap_2().children(
                [
                    SingboxSliceKind::Route,
                    SingboxSliceKind::Outbounds,
                    SingboxSliceKind::Dns,
                    SingboxSliceKind::Log,
                    SingboxSliceKind::Experimental,
                ]
                .into_iter()
                .map(move |kind| {
                    segment_chip(
                        "mobile-overwrite-slice-chip",
                        move || ui.selected.get() == kind,
                        move || slice_display_label(kind),
                        move || load_slice(app, ui, kind),
                    )
                }),
            ),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(segment_chip(
                    "mobile-overwrite-mode-form",
                    move || ui.edit_mode.get() == EditMode::Form,
                    || t!("more.overwrite.mode_form"),
                    move || {
                        ui.edit_mode.set(EditMode::Form);
                        haptic(Haptic::Selection);
                    },
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-overwrite-mode-json",
                    move || ui.edit_mode.get() == EditMode::Json,
                    || t!("more.overwrite.mode_json"),
                    move || {
                        ui.edit_mode.set(EditMode::Json);
                        haptic(Haptic::Selection);
                    },
                ))),
        )
}

fn form_dispatch_card(app: MobileState, ui: OverwriteUiState) -> impl IntoElement {
    when(
        move || parse_active_json(ui).is_none(),
        move || {
            card()
                .border_color(move || theme().destructive)
                .child(
                    text(|| t!("more.overwrite.invalid_json_hint"))
                        .text_size(px(13.5))
                        .text_color(move || theme().destructive),
                )
                .child(secondary_button(
                    "mobile-overwrite-goto-json",
                    || t!("more.overwrite.mode_json"),
                    || false,
                    move || ui.edit_mode.set(EditMode::Json),
                ))
        },
    )
    .otherwise(move || {
        view()
            .flex_col()
            .gap_3()
            .child(when(
                move || ui.selected.get() == SingboxSliceKind::Log,
                move || log_form(ui),
            ))
            .child(when(
                move || ui.selected.get() == SingboxSliceKind::Dns,
                move || dns_form(app, ui),
            ))
            .child(when(
                move || ui.selected.get() == SingboxSliceKind::Route,
                move || route_form(app, ui),
            ))
            .child(when(
                move || ui.selected.get() == SingboxSliceKind::Outbounds,
                move || outbounds_form(app, ui),
            ))
            .child(when(
                move || ui.selected.get() == SingboxSliceKind::Experimental,
                move || experimental_form(ui),
            ))
    })
}

fn json_editor_card(ui: OverwriteUiState) -> impl IntoElement {
    card().child(
        base_input()
            .test_id("mobile-overwrite-editor")
            .multiline(true)
            .value(move || ui.editor_text.get())
            .on_change(move |next: &str| ui.editor_text.set(next.to_owned()))
            .min_h(px(260.0))
            .p_3()
            .rounded(px(10.0))
            .bg(move || theme().background)
            .border(px(1.0))
            .border_color(move || theme().input)
            .text_size(px(12.5))
            .text_color(move || theme().foreground),
    )
}

fn action_bar_card(app: MobileState, ui: OverwriteUiState) -> impl IntoElement {
    card()
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(when(
                    move || ui.edit_mode.get() == EditMode::Json,
                    move || {
                        view().flex_1().child(secondary_button(
                            "mobile-overwrite-format",
                            || t!("more.overwrite.format"),
                            || false,
                            move || format_current(ui),
                        ))
                    },
                ))
                .child(view().flex_1().child(danger_button(
                    "mobile-overwrite-reset",
                    || t!("more.overwrite.reset"),
                    || false,
                    move || reset_current(app, ui),
                ))),
        )
        .child(primary_button(
            "mobile-overwrite-save",
            || t!("more.overwrite.save"),
            move || ui.editor_text.get() == ui.saved_text.get(),
            move || save_current(app, ui),
        ))
}

fn slice_display_label(kind: SingboxSliceKind) -> String {
    match kind {
        SingboxSliceKind::Route => t!("more.overwrite.slice_route"),
        SingboxSliceKind::Outbounds => t!("more.overwrite.slice_outbounds"),
        SingboxSliceKind::Dns => t!("more.overwrite.slice_dns"),
        SingboxSliceKind::Log => t!("more.overwrite.slice_log"),
        SingboxSliceKind::Experimental => t!("more.overwrite.slice_experimental"),
    }
}

pub fn parse_active_json(ui: OverwriteUiState) -> Option<Value> {
    let kind = ui.selected.get();
    let value: Value = serde_json::from_str(&ui.editor_text.get()).ok()?;
    value.get(kind.section_key())?;
    Some(value)
}

pub fn mutate_section(ui: OverwriteUiState, kind: SingboxSliceKind, f: impl FnOnce(&mut Value)) {
    let Ok(mut root) = serde_json::from_str::<Value>(&ui.editor_text.get()) else {
        return;
    };
    if let Some(section) = root.get_mut(kind.section_key()) {
        f(section);
        if let Ok(pretty) = serde_json::to_string_pretty(&root) {
            ui.editor_text.set(format!("{pretty}\n"));
        }
    }
}

pub fn read_str(ui: OverwriteUiState, pointer: &str, default: &str) -> String {
    parse_active_json(ui)
        .and_then(|v| v.pointer(pointer).and_then(Value::as_str).map(String::from))
        .unwrap_or_else(|| default.to_owned())
}

pub fn read_bool(ui: OverwriteUiState, pointer: &str, default: bool) -> bool {
    parse_active_json(ui)
        .and_then(|v| v.pointer(pointer).and_then(Value::as_bool))
        .unwrap_or(default)
}

pub fn toggle_row(
    test_id: &'static str,
    label: impl Fn() -> String + Copy + 'static,
    checked: impl Fn() -> bool + Clone + 'static,
    on_change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            text(label)
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(14.0))
                .text_color(move || theme().foreground),
        )
        .child(mobile_switch(test_id, checked, label, on_change))
}

pub fn load_outbound_tags(root: &std::path::Path) -> Vec<String> {
    let mut tags = vec!["direct".to_owned(), "proxy".to_owned(), "reject".to_owned()];
    let store = SingboxOverwriteStore::new(root.to_path_buf());
    if let Ok(raw) = store.load_raw(SingboxSliceKind::Outbounds)
        && let Ok(val) = serde_json::from_str::<Value>(&raw)
        && let Some(arr) = val.get("outbounds").and_then(Value::as_array)
    {
        for item in arr {
            if let Some(tag) = item.get("tag").and_then(Value::as_str)
                && !tags.iter().any(|t| t == tag)
            {
                tags.push(tag.to_owned());
            }
        }
    }
    tags
}

pub fn load_route_final_tags(root: &std::path::Path) -> Vec<String> {
    let mut tags = vec!["final".to_owned(), "proxy".to_owned(), "direct".to_owned()];
    for tag in load_outbound_tags(root) {
        if !matches!(tag.as_str(), "reject" | "block") && !tags.iter().any(|t| t == &tag) {
            tags.push(tag);
        }
    }
    tags
}

pub fn load_dns_server_tags(root: &std::path::Path) -> Vec<String> {
    let mut tags = Vec::new();
    let store = SingboxOverwriteStore::new(root.to_path_buf());
    if let Ok(raw) = store.load_raw(SingboxSliceKind::Dns)
        && let Ok(val) = serde_json::from_str::<Value>(&raw)
        && let Some(arr) = val.pointer("/dns/servers").and_then(Value::as_array)
    {
        for item in arr {
            if let Some(tag) = item.get("tag").and_then(Value::as_str).map(str::trim)
                && !tag.is_empty()
                && !tags.iter().any(|t: &String| t == tag)
            {
                tags.push(tag.to_owned());
            }
        }
    }
    if tags.is_empty() {
        tags.push("local".to_owned());
        tags.push("proxy".to_owned());
    }
    tags
}

pub fn load_active_node_tags(root: &std::path::Path) -> Vec<String> {
    let Ok(cfg) = load_config(root) else {
        return Vec::new();
    };
    let store = SubscriptionStore::new(root.to_path_buf());
    let Ok(subs) = store.load() else {
        return Vec::new();
    };
    let Some(active_id) = cfg
        .active_subscription_id
        .or_else(|| subs.iter().find(|s| s.enabled).map(|s| s.id))
    else {
        return Vec::new();
    };
    let Some(cached) = store.load_cached_content(active_id) else {
        return Vec::new();
    };
    cached
        .singbox_nodes
        .iter()
        .filter_map(|n| n.get("tag").and_then(Value::as_str).map(str::to_owned))
        .collect()
}

fn load_slice(app: MobileState, ui: OverwriteUiState, kind: SingboxSliceKind) {
    let store = SingboxOverwriteStore::new(app.data_dir());
    let bundle = store.load_bundle_resilient();
    match store.load_raw(kind) {
        Ok(raw) => {
            ui.selected.set(kind);
            ui.editor_text.set(raw.clone());
            ui.saved_text.set(raw);
            ui.customized.set(bundle.is_slice_customized(kind));
            haptic(Haptic::Selection);
        }
        Err(err) => {
            haptic(Haptic::Notification(HapticNotification::Error));
            show_toast(err.to_string());
        }
    }
}

fn format_current(ui: OverwriteUiState) {
    match format_json(&ui.editor_text.get()) {
        Ok(pretty) => {
            ui.editor_text.set(pretty);
            haptic(Haptic::Selection);
            show_toast(t!("more.overwrite.toast.formatted"));
        }
        Err(err) => {
            haptic(Haptic::Notification(HapticNotification::Error));
            show_toast(err.to_string());
        }
    }
}

fn save_current(app: MobileState, ui: OverwriteUiState) {
    let kind = ui.selected.get();
    let raw = ui.editor_text.get();
    if let Err(err) = parse_and_validate_slice(kind, &raw) {
        haptic(Haptic::Notification(HapticNotification::Error));
        show_toast(err.to_string());
        return;
    }
    let store = SingboxOverwriteStore::new(app.data_dir());
    match store.save_raw(kind, &raw) {
        Ok(_) => {
            if let Ok(pretty) = store.load_raw(kind) {
                ui.editor_text.set(pretty.clone());
                ui.saved_text.set(pretty);
            } else {
                ui.saved_text.set(raw);
            }
            let bundle = store.load_bundle_resilient();
            ui.customized.set(bundle.is_slice_customized(kind));
            haptic(Haptic::Notification(HapticNotification::Success));
            show_toast(t!("more.overwrite.toast.saved", file = kind.file_name()));
        }
        Err(err) => {
            haptic(Haptic::Notification(HapticNotification::Error));
            show_toast(err.to_string());
        }
    }
}

fn reset_current(app: MobileState, ui: OverwriteUiState) {
    let kind = ui.selected.get();
    let store = SingboxOverwriteStore::new(app.data_dir());
    match store.reset_slice(kind) {
        Ok(default_text) => {
            ui.editor_text.set(default_text.clone());
            ui.saved_text.set(default_text);
            ui.customized.set(false);
            haptic(Haptic::Notification(HapticNotification::Success));
            show_toast(t!("more.overwrite.toast.reset", file = kind.file_name()));
        }
        Err(err) => {
            haptic(Haptic::Notification(HapticNotification::Error));
            show_toast(err.to_string());
        }
    }
}
