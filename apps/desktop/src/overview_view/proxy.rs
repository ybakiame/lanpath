//! 概览页系统代理控制区：从核心页迁入，直接挂载于概览工作区与首次准备流程中；
//! 保持偏好持久化、进程内一次性确认授权、运行中切换安全重启周期与 Windows
//! 独立守护精确恢复的全部既有边界。

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::app_state::{self, AppState};
use crate::ui::icon::{Icon, Tone, icon_sized};
use crate::ui::layout::{AlertTone, SurfaceLevel, alert_banner, section_title, surface};
use crate::ui::{ButtonSize, ButtonVariant, button};

pub(super) fn proxy_section(
    state: AppState,
    confirm_open: Signal<bool>,
    error: Signal<Option<String>>,
    embedded: bool,
) -> AnyElement {
    let toggle_state = state.clone();
    let preference = state.proxy_preference;
    let status = state.status;
    let command = state.command;
    let restore_state = state.clone();

    let inner = view()
        .test_id("overview-proxy-section")
        .flex_col()
        .gap_3()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_4()
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_col()
                        .gap_1()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(icon_sized(Icon::Shield, Tone::Primary, 15.0))
                                .child(section_title(|| t!("product.proxy.title"))),
                        )
                        .child(
                            text(|| t!("product.proxy.preference"))
                                .text_size(px(12.5))
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            text(|| t!("product.proxy.preference_hint"))
                                .text_size(px(12.0))
                                .text_color(move || theme().muted_foreground),
                        ),
                )
                .child(view().test_id("proxy-toggle").flex_none().child(
                    crate::ui::select::switch_labeled(
                        move || preference.get().unwrap_or(false),
                        || t!("core.proxy.toggle_a11y").into(),
                        move |enabled| {
                            spawn_toggle_proxy(toggle_state.clone(), confirm_open, error, enabled)
                        },
                    ),
                )),
        )
        .child(when(
            move || !status.get().proxy_supported,
            || {
                alert_banner(
                    AlertTone::Info,
                    text(|| t!("product.proxy.unsupported"))
                        .text_size(px(12.5))
                        .text_color(move || theme().muted_foreground),
                )
            },
        ))
        .child(when(
            move || error.get().is_some(),
            move || {
                alert_banner(
                    AlertTone::Danger,
                    text(move || error.get().unwrap_or_default())
                        .test_id("overview-proxy-error")
                        .text_size(px(12.5))
                        .text_color(move || theme().destructive),
                )
            },
        ))
        .child(when(
            move || command.get().busy || status.get().operation.is_some(),
            || {
                alert_banner(
                    AlertTone::Info,
                    text(|| t!("core.proxy.change_busy"))
                        .test_id("proxy-change-busy")
                        .text_size(px(12.5))
                        .text_color(move || theme().muted_foreground),
                )
            },
        ))
        .child(when(
            move || status.get().proxy_supported,
            move || {
                let recovery_restore = restore_state.clone();
                let explicit_restore = restore_state.clone();
                view()
                    .flex_col()
                    .gap_3()
                    .child(crate::ui::separator())
                    .child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                text(move || {
                                    t!(
                                        "overview.proxy.state",
                                        preference =
                                            app_state::proxy_preference_line(preference.get()),
                                        ownership = app_state::proxy_ownership_line(
                                            &status.get().proxy_ownership
                                        )
                                    )
                                })
                                .text_size(px(12.5))
                                .text_color(move || theme().muted_foreground),
                            )
                            .child(
                                button(ButtonVariant::Outline)
                                    .size(ButtonSize::Sm)
                                    .test_id("proxy-restore")
                                    .disabled(move || {
                                        command.get().busy || status.get().operation.is_some()
                                    })
                                    .on_press(move || {
                                        let _ = app_state::spawn_restore_proxy(&explicit_restore);
                                    })
                                    .label(|| t!("product.action.restore_proxy")),
                            ),
                    )
                    .child(
                        text(|| t!("product.proxy.restore_hint"))
                            .text_size(px(12.0))
                            .text_color(move || theme().muted_foreground),
                    )
                    .child(when(
                        move || app_state::proxy_recovery_visible(&status.get()),
                        move || {
                            let recover = recovery_restore.clone();
                            alert_banner(
                                AlertTone::Warning,
                                view()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .child(
                                        text(|| t!("overview.proxy.recovery_warning"))
                                            .text_size(px(12.5))
                                            .text_color(move || theme().destructive),
                                    )
                                    .child(
                                        button(ButtonVariant::Primary)
                                            .size(ButtonSize::Sm)
                                            .test_id("overview-proxy-recover")
                                            .label(|| t!("overview.proxy.recover"))
                                            .disabled(move || command.get().busy)
                                            .on_press(move || {
                                                let _ = app_state::spawn_restore_proxy(&recover);
                                            }),
                                    ),
                            )
                        },
                    ))
            },
        ));

    if embedded {
        inner
            .p_4()
            .rounded(move || theme().radius)
            .border(px(1.0))
            .border_color(move || theme().border)
            .bg(move || theme().muted.opacity(0.32))
            .into_element()
    } else {
        surface(SurfaceLevel::Card)
            .p_5()
            .child(inner)
            .into_element()
    }
}

pub(super) fn proxy_confirm_dialog(
    state: AppState,
    confirm_open: Signal<bool>,
    error: Signal<Option<String>>,
) -> AnyElement {
    let accept_state = state;
    crate::ui::confirm_dialog(move || confirm_open.get())
        .test_id("proxy-confirm-dialog")
        .cancel_test_id("proxy-confirm-cancel")
        .confirm_test_id("proxy-confirm-accept")
        .title(|| t!("product.proxy.consent_title"))
        .description(|| t!("product.proxy.consent_hint"))
        .cancel_label(|| t!("product.action.cancel"))
        .confirm_label(|| t!("product.action.takeover"))
        .on_cancel(move || confirm_open.set(false))
        .on_confirm(move || {
            confirm_open.set(false);
            apply_proxy_enabled(accept_state.clone(), error, true);
        })
        .into_element()
}

fn reject_while_command_busy(state: &AppState, error: Signal<Option<String>>) -> bool {
    if state.command.get().busy || state.status.get().operation.is_some() {
        error.set(Some(t!("core.proxy.change_busy").to_string()));
        return true;
    }
    false
}

fn spawn_toggle_proxy(
    state: AppState,
    confirm_open: Signal<bool>,
    error: Signal<Option<String>>,
    enabled: bool,
) {
    if reject_while_command_busy(&state, error) {
        return;
    }
    if enabled {
        error.set(None);
        confirm_open.set(true);
        return;
    }
    apply_proxy_enabled(state, error, false);
}

fn apply_proxy_enabled(state: AppState, error: Signal<Option<String>>, enabled: bool) {
    if reject_while_command_busy(&state, error) {
        return;
    }
    let Some(runtime) = state.runtime.clone() else {
        error.set(Some(t!("runtime.error.unavailable").to_string()));
        return;
    };
    let previous = state.proxy_preference.get().unwrap_or(false);
    if let Err(err) = runtime.save_proxy_preference(enabled) {
        error.set(Some(
            t!("core.proxy.save_failed", error = err.to_string()).to_string(),
        ));
        return;
    }
    if enabled {
        runtime.grant_takeover_consent();
    } else {
        runtime.clear_takeover_consent();
    }
    app_state::refresh_proxy_preference(&state);
    error.set(None);
    if !state.status.get().running {
        crate::ui::feedback::show_toast(if enabled {
            t!("core.proxy.saved_next_start")
        } else {
            t!("core.proxy.saved_off")
        });
        return;
    }
    if !app_state::spawn_restart(&state) {
        let _ = runtime.save_proxy_preference(previous);
        runtime.clear_takeover_consent();
        app_state::refresh_proxy_preference(&state);
        error.set(Some(t!("core.proxy.restart_unavailable").to_string()));
    }
}
