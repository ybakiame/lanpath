//! sing-box 配置切片工作台：`overwrite/sing-box/*.json` 双模式编辑（GUI 表单 + JSON 编辑器）
//! 以及 `app.toml` 受管入站端口与控制 API 表单。

mod dns_form;
mod dns_presets_panel;
mod dns_rules;
mod dns_server_dialog;
mod dns_servers;
mod editor;
mod forms;
mod forms_lists;
mod managed_card;
mod outbounds_editor;
mod outbounds_form;
mod outbounds_presets;
mod state;

use lanpath_client::singbox_overwrite::SingboxSliceKind;
use nsh_base::{PopoverEvent, button as base_button, popover as base_popover, theme};
use nsh_core::prelude::*;

use crate::singbox_overwrite::SingboxOverwriteService;
use crate::ui::button::{ButtonSize, ButtonVariant, button};
use crate::ui::icon::{Icon, Tone, icon_sized};
use crate::ui::layout::{AlertTone, SurfaceLevel, alert_banner, section_title, surface};
use crate::ui::select::{
    popup_ending, popup_starting, popup_surface, segmented_group, segmented_radio,
};
use state::{EditMode, OverwriteState};

pub(crate) fn slice_label(kind: SingboxSliceKind) -> String {
    match kind {
        SingboxSliceKind::Log => t!("overwrite.slice.log"),
        SingboxSliceKind::Dns => t!("overwrite.slice.dns"),
        SingboxSliceKind::Route => t!("overwrite.slice.route"),
        SingboxSliceKind::Outbounds => t!("overwrite.slice.outbounds"),
        SingboxSliceKind::Experimental => t!("overwrite.slice.experimental"),
    }
}

pub(crate) fn overwrite_page() -> impl IntoElement {
    let state = OverwriteState::new();
    let guard_state = state.clone();
    crate::navigation::protect(move || {
        if guard_state.is_any_dirty() {
            crate::navigation::LeaveState::Dirty
        } else {
            crate::navigation::LeaveState::Clean
        }
    });

    let active_slice = state.active_slice;
    let general = signal(true);
    let load_error = state.load_error;
    let error = state.error;
    let message = computed(move || error.get().or_else(|| load_error.get()));
    let confirm_reset = state.confirm_reset;
    let reset = state.clone();
    let bindings = state.clone();
    let sections = state.clone();
    view()
        .flex_1()
        .min_h(px(0.))
        .flex_col()
        .gap_3()
        .child(tabs(state.clone(), general))
        .child(
            scroll().flex_1().min_h(px(0.)).child(
                when(
                    move || general.get(),
                    move || managed_card::managed_bindings_card(bindings.clone()),
                )
                .otherwise(move || section(sections.clone())),
            ),
        )
        .child(when(
            move || message.get().is_some(),
            move || {
                alert_banner(
                    AlertTone::Danger,
                    text(move || message.get().unwrap_or_default())
                        .test_id("overwrite-error")
                        .text_size(px(12.5))
                        .text_color(move || theme().destructive)
                        .selectable(true),
                )
            },
        ))
        .child(actions(state, general))
        .child(
            crate::ui::confirm_dialog(move || confirm_reset.get())
                .destructive()
                .test_id("overwrite-reset-dialog")
                .confirm_test_id("overwrite-reset-confirm")
                .title(move || {
                    t!(
                        "overwrite.reset_title",
                        file = active_slice.get().file_name()
                    )
                })
                .description(|| t!("overwrite.reset_hint"))
                .confirm_label(|| t!("overwrite.reset_confirm"))
                .on_cancel(move || confirm_reset.set(false))
                .on_confirm(move || reset.reset_active_slice()),
        )
}

fn tabs(state: OverwriteState, general: Signal<bool>) -> AnyElement {
    let active = state.active_slice;
    let error = state.error;
    let bindings = state.clone();
    let mut tabs = vec![
        segmented_radio(
            move || general.get(),
            move || marked(t!("overwrite.general"), bindings.is_bindings_dirty()),
            "overwrite-general",
            move || {
                if !general.get() {
                    error.set(None);
                    general.set(true);
                }
            },
        )
        .into_element(),
    ];
    tabs.extend(SingboxSliceKind::ALL.into_iter().map(|kind| {
        let draft = state.clone();
        segmented_radio(
            move || !general.get() && active.get() == kind,
            move || marked(slice_label(kind), draft.is_slice_dirty(kind)),
            format!("overwrite-slice-{}", kind.id()),
            move || {
                if general.get() || active.get() != kind {
                    error.set(None);
                    active.set(kind);
                    general.set(false);
                }
            },
        )
        .into_element()
    }));
    segmented_group("overwrite-slice-group", tabs)
}

fn marked(mut label: String, dirty: bool) -> String {
    if dirty {
        label.push_str(" •");
    }
    label
}

fn section(state: OverwriteState) -> AnyElement {
    let active = state.active_slice;
    let mode = state.edit_mode;
    let form = state.clone();
    let editor = state.clone();
    surface(SurfaceLevel::Card)
        .flex_col()
        .p_4()
        .gap_4()
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .items_center()
                .justify_between()
                .child(section_title(move || slice_label(active.get())))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(segmented_group(
                            "overwrite-mode-group",
                            vec![
                                segmented_radio(
                                    move || mode.get() == EditMode::Form,
                                    || t!("overwrite.mode.form"),
                                    "overwrite-mode-form",
                                    move || mode.set(EditMode::Form),
                                )
                                .into_element(),
                                segmented_radio(
                                    move || mode.get() == EditMode::Json,
                                    || t!("overwrite.mode.json"),
                                    "overwrite-mode-json",
                                    move || mode.set(EditMode::Json),
                                )
                                .into_element(),
                            ],
                        ))
                        .child(slice_more_menu(
                            active,
                            signal(false),
                            state.confirm_reset,
                            state,
                        )),
                ),
        )
        .child(
            when(
                move || mode.get() == EditMode::Form,
                move || forms::slice_form(form.clone()),
            )
            .otherwise(move || editor::json_editor(editor.clone())),
        )
        .into_element()
}

fn actions(state: OverwriteState, general: Signal<bool>) -> impl IntoElement {
    let dirty = state.clone();
    when(
        move || {
            if general.get() {
                dirty.is_bindings_dirty()
            } else {
                dirty.is_active_slice_dirty()
            }
        },
        move || {
            let revert = state.clone();
            let save = state.clone();
            let bindings = state.clone();
            view()
                .test_id("overwrite-actions")
                .flex_none()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .border_t(px(1.))
                .border_color(move || theme().border)
                .pt_3()
                .child(
                    text(|| t!("overwrite.unsaved"))
                        .flex_1()
                        .text_size(px(13.))
                        .text_color(move || theme().muted_foreground),
                )
                .child(
                    button(ButtonVariant::Outline)
                        .size(ButtonSize::Md)
                        .test_id("overwrite-revert")
                        .label(|| t!("overwrite.revert"))
                        .on_press(move || revert.revert(general.get())),
                )
                .child(
                    when(
                        move || general.get(),
                        move || {
                            let st = bindings.clone();
                            button(ButtonVariant::Primary)
                                .size(ButtonSize::Md)
                                .test_id("overwrite-bindings-save")
                                .disabled(move || st.clash_api_secret.with(|v| v.trim().is_empty()))
                                .label(|| t!("common.save"))
                                .on_press(move || st.save_bindings())
                        },
                    )
                    .otherwise(move || {
                        let st = save.clone();
                        button(ButtonVariant::Primary)
                            .size(ButtonSize::Md)
                            .test_id("overwrite-save")
                            .label(|| t!("common.save"))
                            .on_press(move || st.save_active_slice())
                    }),
                )
        },
    )
}

fn editor_sheet(
    title: impl Fn() -> String + 'static,
    close: impl Fn() + 'static,
    body: impl IntoElement,
    footer: impl IntoElement,
) -> AnyElement {
    crate::ui::sheet::sheet(
        440.,
        title,
        || true,
        close,
        || {},
        view()
            .flex_1()
            .min_h(px(0.))
            .flex_col()
            .gap_4()
            .child(scroll().flex_1().min_h(px(0.)).child(body))
            .child(
                view()
                    .flex_none()
                    .border_t(px(1.))
                    .border_color(move || theme().border)
                    .pt_4()
                    .child(footer),
            ),
    )
}

fn slice_more_menu(
    active_slice: Signal<SingboxSliceKind>,
    more_open: Signal<bool>,
    confirm_reset: Signal<bool>,
    state: OverwriteState,
) -> AnyElement {
    let reduced = crate::ui::prefs::prefs().reduced;
    let dir = state
        .service
        .as_ref()
        .map(SingboxOverwriteService::overwrite_dir_display)
        .unwrap_or_else(|| "overwrite/sing-box".to_owned());
    let format = state.clone();
    let mode = state.edit_mode;
    let can_reset = move || {
        let idx = OverwriteState::slice_index(state.active_slice.get());
        let is_custom = state
            .customized
            .with(|f| f.get(idx).copied().unwrap_or(false));
        is_custom || state.is_active_slice_dirty()
    };
    let can_reset_disabled = can_reset.clone();
    let can_reset_press = can_reset.clone();
    let can_reset_color = can_reset.clone();
    let can_reset_hover_bg = can_reset.clone();
    let can_reset_hover_fg = can_reset.clone();

    let trigger = crate::ui::icon_button()
        .tool_size()
        .test_id("overwrite-more")
        .accessibility_label(|| t!("overwrite.more_actions").into())
        .child(icon_sized(Icon::More, Tone::Muted, 15.0));

    let popup_content = view()
        .test_id("overwrite-more-menu")
        .flex_col()
        .gap(px(2.0))
        .child(
            text(move || format!("{}/{}", dir, active_slice.get().file_name()))
                .test_id("overwrite-path")
                .selectable(true)
                .text_size(px(12.))
                .px_3()
                .py_2()
                .text_color(move || theme().muted_foreground),
        )
        .child(when(
            move || mode.get() == EditMode::Json,
            move || {
                let fmt = format.clone();
                button(ButtonVariant::Ghost)
                    .size(ButtonSize::Md)
                    .test_id("overwrite-format")
                    .label(|| t!("overwrite.format_json"))
                    .on_press(move || {
                        more_open.set(false);
                        fmt.format_active_slice();
                    })
            },
        ))
        .child(
            base_button()
                .test_id("overwrite-docs")
                .on_press(move || {
                    more_open.set(false);
                    drop(open_url(active_slice.get().docs_url()));
                })
                .w_full()
                .px_3()
                .py_2()
                .min_h(px(32.0))
                .flex_row()
                .items_center()
                .gap_2()
                .cursor(Cursor::Default)
                .rounded(move || theme().number("radius-sm").map(px).unwrap_or(px(4.0)))
                .transition_colors()
                .duration(move || {
                    crate::ui::motion::motion_duration(crate::ui::motion::INSTANT_MS, reduced.get())
                })
                .text_color(move || theme().popover_foreground)
                .hover(|s| {
                    s.bg(move || theme().accent)
                        .text_color(move || theme().accent_foreground)
                })
                .child(icon_sized(Icon::ExternalLink, Tone::Muted, 14.0))
                .child(text(|| t!("overwrite.view_docs")).text_size(px(13.0))),
        )
        .child(view().h(px(1.0)).my_1().bg(move || theme().border))
        .child(
            base_button()
                .test_id("overwrite-reset")
                .disabled(move || !can_reset_disabled())
                .on_press(move || {
                    if !can_reset_press() {
                        return;
                    }
                    more_open.set(false);
                    confirm_reset.set(true);
                })
                .w_full()
                .px_3()
                .py_2()
                .min_h(px(32.0))
                .flex_row()
                .items_center()
                .gap_2()
                .cursor(Cursor::Default)
                .rounded(move || theme().number("radius-sm").map(px).unwrap_or(px(4.0)))
                .transition_colors()
                .duration(move || {
                    crate::ui::motion::motion_duration(crate::ui::motion::INSTANT_MS, reduced.get())
                })
                .text_color(move || {
                    if can_reset_color() {
                        theme().destructive
                    } else {
                        theme().muted_foreground.opacity(0.5_f32)
                    }
                })
                .hover(move |s| {
                    let can_reset_bg = can_reset_hover_bg.clone();
                    let can_reset_fg = can_reset_hover_fg.clone();
                    s.bg(move || {
                        if can_reset_bg() {
                            theme()
                                .color("danger-surface")
                                .unwrap_or_else(|| theme().accent)
                        } else {
                            transparent_black().into()
                        }
                    })
                    .text_color(move || {
                        if can_reset_fg() {
                            theme().destructive
                        } else {
                            theme().muted_foreground.opacity(0.5_f32)
                        }
                    })
                })
                .child(
                    when(can_reset, || icon_sized(Icon::Refresh, Tone::Danger, 14.0))
                        .otherwise(|| icon_sized(Icon::Refresh, Tone::Muted, 14.0)),
                )
                .child(text(|| t!("overwrite.reset_slice")).text_size(px(13.0))),
        );

    base_popover()
        .open(move || Some(more_open.get()))
        .placement(Placement::Bottom)
        .align(Align::End)
        .offset(px(4.0))
        .margin(px(8.0))
        .on_open_change(move |ev: &PopoverEvent| {
            if let PopoverEvent::OpenChange(next, _) = ev {
                more_open.set(*next);
            }
        })
        .popup_style(|s| popup_surface(s).w(move || px((window().width.0 - 32.).clamp(196., 320.))))
        .popup_starting_style(popup_starting)
        .popup_ending_style(popup_ending)
        .trigger(trigger)
        .child(popup_content)
        .into_element()
}
