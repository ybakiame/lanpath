//! 全局底栏显示代理实际归属与保存的偏好。需要恢复时在原位显示恢复按钮。
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::app_state::{self, AppState};
use crate::ui::icon::{Icon, Tone, icon_sized};
use crate::ui::layout::{AlertTone, alert_banner};
use crate::ui::{ButtonSize, ButtonVariant, button};

pub(super) fn footer(
    state: AppState,
    runtime: impl IntoElement,
    summary: impl IntoElement,
) -> AnyElement {
    let confirm = signal(false);
    let error = signal(None::<String>);
    let preference = state.proxy_preference;
    let status = state.status;
    let toggle = state.clone();
    let recover = state.clone();
    let controls = view()
        .test_id("status-proxy-controls")
        .flex_row()
        .items_center()
        .gap_2()
        .flex_none()
        .child(
            when(
                move || status.with(app_state::proxy_recovery_visible),
                move || {
                    let state = recover.clone();
                    let command = state.command;
                    button(ButtonVariant::Primary)
                        .size(ButtonSize::Sm)
                        .test_id("status-proxy-recover")
                        .prefix(|| icon_sized(Icon::Shield, Tone::OnPrimary, 14.))
                        .label(|| t!("product.action.restore_proxy"))
                        .disabled(move || {
                            command.get().busy || status.with(|s| s.operation.is_some())
                        })
                        .on_press(move || {
                            let _ = app_state::spawn_restore_proxy(&state);
                        })
                        .into_element()
                },
            )
            .otherwise(move || {
                let toggle = toggle.clone();
                view()
                    .flex_row()
                    .gap_2()
                    .items_center()
                    .child(icon_sized(Icon::Shield, Tone::Muted, 14.))
                    .child(
                        text(move || {
                            format!(
                                "{} · {}",
                                t!("product.proxy.title"),
                                status.with(app_state::proxy_ownership_line)
                            )
                        })
                        .test_id("status-proxy-label")
                        .text_size(px(12.5))
                        .text_color(move || theme().foreground),
                    )
                    .child(view().test_id("proxy-toggle").flex_none().child(
                        crate::ui::select::switch_labeled(
                            move || preference.get().unwrap_or(false),
                            || t!("core.proxy.toggle_a11y").into(),
                            move |enabled| {
                                spawn_toggle_proxy(toggle.clone(), confirm, error, enabled)
                            },
                        ),
                    ))
                    .into_element()
            }),
        );
    view()
        .test_id("app-status-panel")
        .flex_col()
        .flex_none()
        .bg(crate::ui::prefs::chrome_bg)
        .child(when(
            move || error.get().is_some(),
            move || {
                alert_banner(
                    AlertTone::Danger,
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            text(move || error.get().unwrap_or_default())
                                .test_id("status-proxy-error")
                                .flex_1()
                                .min_w(px(0.0))
                                .text_size(px(12.5))
                                .text_color(move || theme().destructive),
                        )
                        .child(
                            button(ButtonVariant::Ghost)
                                .size(ButtonSize::Sm)
                                .test_id("status-proxy-dismiss")
                                .label(|| t!("common.close"))
                                .on_press(move || error.set(None)),
                        ),
                )
            },
        ))
        .child(crate::ui::feedback::status_bar(
            runtime,
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .flex_none()
                .child(summary)
                .child(controls),
        ))
        .child(proxy_confirm_dialog(state, confirm, error))
        .into_element()
}

fn proxy_confirm_dialog(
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
