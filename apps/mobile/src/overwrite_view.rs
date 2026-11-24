//! sing-box 分段覆写切片编辑页（`<data_root>/overwrite/sing-box/*.json`）：
//! 支持查看、格式化、校验、保存与恢复默认 5 个 sing-box 切片（与桌面端备份互通）。

use lanpath_client::singbox_overwrite::{
    SingboxOverwriteStore, SingboxSliceKind, format_json, parse_and_validate_slice,
};
use nsh_base::{input as base_input, theme};
use nsh_core::prelude::*;

use crate::app_state::MobileState;
use crate::ui::{
    Tone, card, danger_button, pill, primary_button, secondary_button, segment_chip, show_toast,
};

#[derive(Clone, Copy)]
struct OverwriteUiState {
    selected: Signal<SingboxSliceKind>,
    editor_text: Signal<String>,
    customized: Signal<bool>,
}

pub fn overwrite_section(app: MobileState) -> AnyElement {
    let store = SingboxOverwriteStore::new(app.data_dir());
    let _ = store.ensure_initialized();
    let bundle = store.load_bundle_resilient();
    let initial_kind = SingboxSliceKind::Route;
    let initial_raw = store.load_raw(initial_kind).unwrap_or_default();

    let ui = OverwriteUiState {
        selected: signal(initial_kind),
        editor_text: signal(initial_raw),
        customized: signal(bundle.is_slice_customized(initial_kind)),
    };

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
                .child(pill(Tone::Primary, move || {
                    if ui.customized.get() {
                        t!("more.overwrite.customized")
                    } else {
                        t!("more.overwrite.default")
                    }
                })),
        )
        .child(
            text(|| t!("more.overwrite.hint"))
                .text_size(px(13.5))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            scroll()
                .horizontal()
                .child(
                    view()
                        .flex_row()
                        .gap_2()
                        .children(SingboxSliceKind::ALL.into_iter().map(move |kind| {
                            segment_chip(
                                "mobile-overwrite-slice-chip",
                                move || ui.selected.get() == kind,
                                move || kind.file_name().to_owned(),
                                move || load_slice(app, ui, kind),
                            )
                        })),
                ),
        )
        .child(
            base_input()
                .test_id("mobile-overwrite-editor")
                .multiline(true)
                .value(move || ui.editor_text.get())
                .on_change(move |next: &str| ui.editor_text.set(next.to_owned()))
                .min_h(px(240.0))
                .p_3()
                .rounded(px(10.0))
                .bg(move || theme().background)
                .border(px(1.0))
                .border_color(move || theme().input)
                .text_size(px(12.5))
                .text_color(move || theme().foreground),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(secondary_button(
                    "mobile-overwrite-format",
                    || t!("more.overwrite.format"),
                    || false,
                    move || format_current(ui),
                )))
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
            || false,
            move || save_current(app, ui),
        ))
        .into_element()
}

fn load_slice(app: MobileState, ui: OverwriteUiState, kind: SingboxSliceKind) {
    let store = SingboxOverwriteStore::new(app.data_dir());
    let bundle = store.load_bundle_resilient();
    match store.load_raw(kind) {
        Ok(raw) => {
            ui.selected.set(kind);
            ui.editor_text.set(raw);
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
                ui.editor_text.set(pretty);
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
            ui.editor_text.set(default_text);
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
