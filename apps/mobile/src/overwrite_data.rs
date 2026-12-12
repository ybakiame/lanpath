//! sing-box 覆写切片读写与 JSON 状态操作辅助。

use lanpath_client::SubscriptionStore;
use lanpath_client::singbox_overwrite::{
    SingboxOverwriteStore, SingboxSliceKind, format_json, parse_and_validate_slice,
};
use nsh_base::{PopoverEvent, button, popover as base_popover, theme};
use nsh_core::prelude::*;
use serde_json::Value;

use crate::app_state::MobileState;
use crate::overwrite_view::OverwriteUiState;
use crate::storage::load_config;
use crate::ui::{danger_button, mobile_switch, secondary_button, show_toast};
use crate::ui_motion::{
    ICON_EXTERNAL_LINK, ICON_MORE_HORIZONTAL, ICON_REFRESH, INSTANT_MS, PRESS_SCALE_COMPACT,
    duration, vector_icon,
};
use crate::ui_overlays::mobile_modal;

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

pub fn load_slice(app: MobileState, ui: OverwriteUiState, kind: SingboxSliceKind) {
    let store = SingboxOverwriteStore::new(app.data_dir());
    let bundle = store.load_bundle_resilient();
    match store.load_raw(kind) {
        Ok(raw) => {
            ui.selected.set(kind);
            ui.editor_text.set(raw.clone());
            ui.saved_text.set(raw);
            ui.customized.set(bundle.is_slice_customized(kind));
        }
        Err(err) => {
            haptic(Haptic::Notification(HapticNotification::Error));
            show_toast(err.to_string());
        }
    }
}

pub fn format_current(ui: OverwriteUiState) {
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

pub fn save_current(app: MobileState, ui: OverwriteUiState) {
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
            ui.refresh_rev.update(|v| *v += 1);
            tracing::info!(target: "lanpath::mobile::overwrite", file = kind.file_name(), "saved overwrite slice");
            haptic(Haptic::Notification(HapticNotification::Success));
            show_toast(t!("more.overwrite.toast.saved", file = kind.file_name()));
        }
        Err(err) => {
            tracing::warn!(target: "lanpath::mobile::overwrite", file = kind.file_name(), %err, "failed to save overwrite slice");
            haptic(Haptic::Notification(HapticNotification::Error));
            show_toast(err.to_string());
        }
    }
}

pub fn reset_current(app: MobileState, ui: OverwriteUiState) {
    let kind = ui.selected.get();
    let store = SingboxOverwriteStore::new(app.data_dir());
    match store.reset_slice(kind) {
        Ok(default_text) => {
            ui.editor_text.set(default_text.clone());
            ui.saved_text.set(default_text);
            ui.customized.set(false);
            ui.refresh_rev.update(|v| *v += 1);
            tracing::info!(target: "lanpath::mobile::overwrite", file = kind.file_name(), "reset overwrite slice to default");
            haptic(Haptic::Notification(HapticNotification::Success));
            show_toast(t!("more.overwrite.toast.reset", file = kind.file_name()));
        }
        Err(err) => {
            tracing::warn!(target: "lanpath::mobile::overwrite", file = kind.file_name(), %err, "failed to reset overwrite slice");
            haptic(Haptic::Notification(HapticNotification::Error));
            show_toast(err.to_string());
        }
    }
}

/// 顶栏重置图标触发的居中二次确认弹窗。
pub fn reset_confirm_modal(
    app: MobileState,
    ui: OverwriteUiState,
    confirm_reset: Signal<bool>,
) -> AnyElement {
    let body = text(move || {
        t!(
            "more.overwrite.reset_confirm_body",
            file = ui.selected.get().file_name()
        )
    })
    .text_size(px(14.0))
    .text_color(move || theme().muted_foreground);
    let footer = view()
        .flex_row()
        .gap_2()
        .child(view().flex_1().child(secondary_button(
            "mobile-overwrite-reset-cancel",
            || t!("common.cancel"),
            || false,
            move || confirm_reset.set(false),
        )))
        .child(view().flex_1().child(danger_button(
            "mobile-overwrite-reset-confirm",
            || t!("more.overwrite.reset"),
            || false,
            move || {
                confirm_reset.set(false);
                reset_current(app, ui);
            },
        )))
        .into_element();
    mobile_modal(
        "mobile-overwrite-reset-modal",
        || t!("more.overwrite.reset_confirm_title"),
        move || confirm_reset.set(false),
        body,
        Some(footer),
    )
}

/// 顶栏右上角 `···` 点击点锚定弹出菜单：查看当前切片 sing-box 配置文档与恢复默认。
pub fn overwrite_more_menu(
    ui: OverwriteUiState,
    menu_open: Signal<bool>,
    confirm_reset: Signal<bool>,
) -> AnyElement {
    let can_reset = move || ui.customized.get() || ui.editor_text.get() != ui.saved_text.get();
    let trigger = button()
        .test_id("mobile-overwrite-more")
        .accessibility_label(|| Some(SharedString::from(t!("more.overwrite.more_actions"))))
        .size(px(40.0))
        .flex_none()
        .rounded_full()
        .items_center()
        .justify_center()
        .bg(move || {
            if menu_open.get() {
                theme().primary.opacity(0.16_f32)
            } else {
                theme().background.opacity(0.0_f32)
            }
        })
        .transition_transform()
        .transition_colors()
        .duration(move || duration(INSTANT_MS))
        .active(|s| {
            s.scale(if reduce_motion() {
                1.0
            } else {
                PRESS_SCALE_COMPACT
            })
            .bg(move || theme().accent.opacity(0.45_f32))
        })
        .child(vector_icon(ICON_MORE_HORIZONTAL, 20.0, move || {
            if menu_open.get() {
                theme().primary
            } else {
                theme().foreground
            }
        }));

    let popup_content = view()
        .test_id("mobile-overwrite-more-menu")
        .flex_col()
        .gap(px(2.0))
        .child(
            button()
                .test_id("mobile-overwrite-docs")
                .on_press(move || {
                    menu_open.set(false);
                    haptic(Haptic::Selection);
                    drop(open_url(ui.selected.get().docs_url()));
                })
                .w_full()
                .min_h(px(44.0))
                .px(px(12.0))
                .py(px(8.0))
                .rounded(crate::theme::small_radius)
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .transition_colors()
                .duration(move || duration(INSTANT_MS))
                .active(|s| s.bg(move || theme().accent.opacity(0.45_f32)))
                .child(vector_icon(ICON_EXTERNAL_LINK, 16.0, move || {
                    theme().muted_foreground
                }))
                .child(
                    text(|| t!("more.overwrite.view_docs"))
                        .text_size(px(14.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().popover_foreground),
                ),
        )
        .child(
            view()
                .h(px(1.0))
                .mx_2()
                .my(px(2.0))
                .bg(move || theme().border.opacity(0.32_f32)),
        )
        .child(
            button()
                .test_id("mobile-overwrite-reset")
                .disabled(move || !can_reset())
                .on_press(move || {
                    if !can_reset() {
                        return;
                    }
                    menu_open.set(false);
                    haptic(Haptic::Selection);
                    confirm_reset.set(true);
                })
                .w_full()
                .min_h(px(44.0))
                .px(px(12.0))
                .py(px(8.0))
                .rounded(crate::theme::small_radius)
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .transition_colors()
                .duration(move || duration(INSTANT_MS))
                .active(|s| s.bg(move || theme().accent.opacity(0.45_f32)))
                .child(vector_icon(ICON_REFRESH, 16.0, move || {
                    if can_reset() {
                        theme().destructive
                    } else {
                        theme().muted_foreground.opacity(0.55_f32)
                    }
                }))
                .child(
                    text(|| t!("more.overwrite.reset"))
                        .text_size(px(14.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || {
                            if can_reset() {
                                theme().destructive
                            } else {
                                theme().muted_foreground.opacity(0.55_f32)
                            }
                        }),
                ),
        );

    base_popover()
        .open(move || Some(menu_open.get()))
        .placement(Placement::Bottom)
        .align(Align::End)
        .offset(px(6.0))
        .margin(px(12.0))
        .on_open_change(move |ev: &PopoverEvent| {
            if let PopoverEvent::OpenChange(next, _) = ev {
                menu_open.set(*next);
            }
        })
        .popup_style(|s| {
            s.p(px(6.0))
                .min_w(px(200.0))
                .rounded(crate::theme::panel_radius)
                .border(px(1.0))
                .border_color(move || theme().border.opacity(0.42_f32))
                .bg(move || theme().popover)
                .text_color(move || theme().popover_foreground)
                .shadow_lg()
        })
        .trigger(trigger)
        .child(popup_content)
        .into_element()
}
