//! sing-box 分段覆写工作台：
//! - 一级页为清爽的分类入口卡片（路由 / 出站 / DNS / 日志 / 缓存），避免单页堆砌；
//! - 点击任一分类进入独立二级编辑页（自动隐藏底部悬浮导航），支持可视化表单与 JSON 源码双模式。

use lanpath_client::singbox_overwrite::{SingboxOverwriteStore, SingboxSliceKind};
use nsh_base::{button, input as base_input, theme};
use nsh_core::prelude::*;
use serde_json::{Map, Value};

use crate::app_state::MobileState;
pub use crate::overwrite_data::{
    format_current, load_active_node_tags, load_dns_server_tags, load_outbound_tags,
    load_route_final_tags, load_slice, mutate_section, overwrite_more_menu, parse_active_json,
    read_bool, read_str, reset_confirm_modal, save_current, toggle_row,
};
use crate::overwrite_dns::dns_form;
use crate::overwrite_forms::{log_form, route_form};
use crate::overwrite_outbounds::outbounds_form;
use crate::ui::{
    Tone, card, live_text_field, pill, primary_button, secondary_button, segment_chip,
    subpage_header,
};
use crate::ui_motion::{
    ICON_ARROWS, ICON_DATABASE, ICON_FILE_TEXT, ICON_GLOBE, ICON_MAP, INSTANT_MS, duration,
    icon_badge,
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
    pub refresh_rev: Signal<u64>,
}

pub fn overwrite_page(app: MobileState) -> AnyElement {
    let store = SingboxOverwriteStore::new(app.data_dir());
    let _ = store.ensure_initialized();
    let initial_kind = SingboxSliceKind::Route;
    let initial_raw = store.load_raw(initial_kind).unwrap_or_default();

    let ui = OverwriteUiState {
        selected: signal(initial_kind),
        edit_mode: signal(EditMode::Form),
        editor_text: signal(initial_raw.clone()),
        saved_text: signal(initial_raw),
        customized: signal(false),
        refresh_rev: signal(0),
    };

    view()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .child(when(
            move || app.overwrite_slice.get().is_none(),
            move || overwrite_hub(app, ui),
        ))
        .child(when(
            move || app.overwrite_slice.get().is_some(),
            move || slice_detail_shell(app, ui),
        ))
        .into_element()
}

fn overwrite_hub(app: MobileState, ui: OverwriteUiState) -> impl IntoElement {
    let categories: [(SingboxSliceKind, &'static str, nsh_icon_lucide::Icon); 5] = [
        (
            SingboxSliceKind::Route,
            "mobile-overwrite-cat-route",
            ICON_MAP,
        ),
        (
            SingboxSliceKind::Outbounds,
            "mobile-overwrite-cat-outbounds",
            ICON_ARROWS,
        ),
        (
            SingboxSliceKind::Dns,
            "mobile-overwrite-cat-dns",
            ICON_GLOBE,
        ),
        (
            SingboxSliceKind::Log,
            "mobile-overwrite-cat-log",
            ICON_FILE_TEXT,
        ),
        (
            SingboxSliceKind::Experimental,
            "mobile-overwrite-cat-experimental",
            ICON_DATABASE,
        ),
    ];

    let customized = computed(move || {
        let _ = ui.refresh_rev.get();
        let bundle = SingboxOverwriteStore::new(app.data_dir()).load_bundle_resilient();
        categories.map(|(kind, _, _)| bundle.is_slice_customized(kind))
    });
    scroll().flex_1().min_h(px(0.0)).child(
        view()
            .flex_col()
            .gap_4()
            .p_4()
            .pb(move || px(108.0) + safe_area().bottom)
            .child(
                view()
                    .flex_col()
                    .gap_1()
                    .pt_1()
                    .child(
                        text(|| t!("more.overwrite.hub_title"))
                            .text_size(px(26.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(move || theme().foreground),
                    )
                    .child(
                        text(|| t!("more.overwrite.hub_subtitle"))
                            .text_size(px(14.0))
                            .text_color(move || theme().muted_foreground),
                    ),
            )
            .children(
                categories
                    .into_iter()
                    .enumerate()
                    .map(move |(i, (kind, test_id, icon))| {
                        category_card(app, ui, kind, test_id, icon, move || customized.get()[i])
                    }),
            ),
    )
}

fn category_card(
    app: MobileState,
    ui: OverwriteUiState,
    kind: SingboxSliceKind,
    test_id: &'static str,
    icon: nsh_icon_lucide::Icon,
    is_custom: impl Fn() -> bool + Copy + 'static,
) -> AnyElement {
    button()
        .test_id(test_id)
        .on_press(move || {
            load_slice(app, ui, kind);
            ui.edit_mode.set(EditMode::Form);
            app.open_overwrite_slice(kind);
        })
        .w_full()
        .p(px(14.0))
        .rounded(move || {
            theme()
                .number("radius-lg")
                .map(px)
                .unwrap_or(theme().radius)
        })
        .bg(move || theme().card)
        .border(px(1.0))
        .border_color(move || {
            if is_custom() {
                theme().primary.opacity(0.5)
            } else {
                theme().border
            }
        })
        .transition_colors()
        .duration(move || duration(INSTANT_MS))
        .active(|s| s.bg(move || theme().accent.opacity(0.5_f32)))
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(icon_badge(icon, false))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_col()
                .gap(px(2.0))
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(
                            text(move || slice_card_title(kind))
                                .text_size(px(15.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().foreground),
                        )
                        .child(when(is_custom, || {
                            pill(Tone::Primary, || t!("more.overwrite.customized"))
                        })),
                )
                .child(
                    text(move || slice_card_desc(kind))
                        .text_size(px(12.5))
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(crate::ui_motion::vector_icon(
            nsh_icon_lucide::Lucide::ChevronRight,
            20.0,
            move || theme().muted_foreground,
        ))
        .into_element()
}

fn slice_detail_shell(app: MobileState, ui: OverwriteUiState) -> impl IntoElement {
    let menu_open = signal(false);
    let confirm_reset = signal(false);
    let header_trailing = view()
        .flex_row()
        .items_center()
        .gap_1()
        .child(when(
            move || ui.editor_text.get() != ui.saved_text.get(),
            || pill(Tone::Warning, || t!("more.overwrite.unsaved")),
        ))
        .child(overwrite_more_menu(ui, menu_open, confirm_reset))
        .into_element();

    view()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .child(subpage_header(
            "mobile-overwrite-back",
            move || slice_card_title(ui.selected.get()),
            Some(header_trailing),
            move || {
                menu_open.set(false);
                app.close_overwrite_slice();
            },
        ))
        .child(
            view()
                .flex_row()
                .gap_2()
                .px_4()
                .py_2()
                .border_b(px(1.0))
                .border_color(move || theme().border.opacity(0.28_f32))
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
        .child(
            scroll().flex_1().min_h(px(0.0)).child(
                view()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .child(when(
                        move || ui.edit_mode.get() == EditMode::Form,
                        move || form_dispatch_card(app, ui),
                    ))
                    .child(when(
                        move || ui.edit_mode.get() == EditMode::Json,
                        move || json_editor_card(ui),
                    )),
            ),
        )
        .child(action_bar(app, ui))
        .child(when(
            move || confirm_reset.get(),
            move || reset_confirm_modal(app, ui, confirm_reset),
        ))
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
            .min_h(px(280.0))
            .p_3()
            .rounded(move || theme().radius)
            .bg(move || theme().background)
            .border(px(1.0))
            .border_color(move || theme().border.opacity(0.5_f32))
            .text_size(px(12.5))
            .text_color(move || theme().foreground),
    )
}

fn action_bar(app: MobileState, ui: OverwriteUiState) -> impl IntoElement {
    view()
        .flex_row()
        .gap_2()
        .flex_none()
        .px_4()
        .pt_2()
        .pb(move || px(8.) + safe_area().bottom)
        .border_t(px(1.))
        .border_color(move || theme().border.opacity(0.28_f32))
        .child(when(
            move || ui.edit_mode.get() == EditMode::Json,
            move || {
                secondary_button(
                    "mobile-overwrite-format",
                    || t!("more.overwrite.format"),
                    || false,
                    move || format_current(ui),
                )
            },
        ))
        .child(view().flex_1().child(primary_button(
            "mobile-overwrite-save",
            || t!("more.overwrite.save"),
            move || ui.editor_text.get() == ui.saved_text.get(),
            move || save_current(app, ui),
        )))
}

fn slice_card_title(kind: SingboxSliceKind) -> String {
    match kind {
        SingboxSliceKind::Route => t!("more.overwrite.cat_route_title"),
        SingboxSliceKind::Outbounds => t!("more.overwrite.cat_outbounds_title"),
        SingboxSliceKind::Dns => t!("more.overwrite.cat_dns_title"),
        SingboxSliceKind::Log => t!("more.overwrite.cat_log_title"),
        SingboxSliceKind::Experimental => t!("more.overwrite.cat_exp_title"),
    }
}

fn slice_card_desc(kind: SingboxSliceKind) -> String {
    match kind {
        SingboxSliceKind::Route => t!("more.overwrite.cat_route_desc"),
        SingboxSliceKind::Outbounds => t!("more.overwrite.cat_outbounds_desc"),
        SingboxSliceKind::Dns => t!("more.overwrite.cat_dns_desc"),
        SingboxSliceKind::Log => t!("more.overwrite.cat_log_desc"),
        SingboxSliceKind::Experimental => t!("more.overwrite.cat_exp_desc"),
    }
}

fn experimental_form(ui: OverwriteUiState) -> AnyElement {
    let path_sig = signal(read_str(ui, "/experimental/cache_file/path", ""));
    let id_sig = signal(read_str(ui, "/experimental/cache_file/cache_id", ""));
    effect(move || {
        if ui.selected.get() == SingboxSliceKind::Experimental {
            let p = read_str(ui, "/experimental/cache_file/path", "");
            if path_sig.get_untracked() != p {
                path_sig.set(p);
            }
            let id = read_str(ui, "/experimental/cache_file/cache_id", "");
            if id_sig.get_untracked() != id {
                id_sig.set(id);
            }
        }
    });

    card()
        .test_id("mobile-overwrite-exp-form")
        .child(
            text(|| t!("more.overwrite.exp_clash_hint"))
                .text_size(px(13.0))
                .text_color(move || theme().muted_foreground),
        )
        .child(toggle_row(
            "mobile-overwrite-exp-cache",
            || t!("more.overwrite.exp_cache_enabled"),
            move || read_bool(ui, "/experimental/cache_file/enabled", false),
            move |v| {
                mutate_cache_file(ui, |m| {
                    m.insert("enabled".into(), Value::Bool(v));
                })
            },
        ))
        .child(live_text_field(
            "mobile-overwrite-exp-path",
            path_sig,
            || "runtime/db/cache.db".into(),
            move |val| {
                mutate_cache_file(ui, |m| {
                    m.insert("path".into(), Value::String(val));
                });
            },
        ))
        .child(live_text_field(
            "mobile-overwrite-exp-id",
            id_sig,
            || "cache_id".into(),
            move |val| {
                mutate_cache_file(ui, |m| {
                    if val.trim().is_empty() {
                        m.remove("cache_id");
                    } else {
                        m.insert("cache_id".into(), Value::String(val));
                    }
                });
            },
        ))
        .child(toggle_row(
            "mobile-overwrite-exp-fakeip",
            || t!("more.overwrite.exp_store_fakeip"),
            move || read_bool(ui, "/experimental/cache_file/store_fakeip", false),
            move |v| {
                mutate_cache_file(ui, |m| {
                    m.insert("store_fakeip".into(), Value::Bool(v));
                })
            },
        ))
        .child(toggle_row(
            "mobile-overwrite-exp-rdrc",
            || t!("more.overwrite.exp_store_rdrc"),
            move || read_bool(ui, "/experimental/cache_file/store_rdrc", false),
            move |v| {
                mutate_cache_file(ui, |m| {
                    m.insert("store_rdrc".into(), Value::Bool(v));
                })
            },
        ))
        .into_element()
}

fn mutate_cache_file(ui: OverwriteUiState, f: impl FnOnce(&mut Map<String, Value>)) {
    mutate_section(ui, SingboxSliceKind::Experimental, |s| {
        if let Some(exp) = s.as_object_mut() {
            let cf = exp
                .entry("cache_file")
                .or_insert_with(|| Value::Object(Map::new()));
            if let Some(map) = cf.as_object_mut() {
                f(map);
            }
        }
    });
}
