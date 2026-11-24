//! 概览页连接主卡（Hero）：WGSL 氛围光效、模式状态指示、大号状态标题、
//! 实时会话条与全宽胶囊启停按钮。

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::app_state::{MobileState, MoreSection, VpnUiPhase};
use crate::format::{format_bytes, format_uptime};
use crate::theme::AppLanguage;
use crate::ui::{Tone, pill, secondary_button};
use crate::ui_motion::{
    FAST_MS, ICON_PLAY, ICON_SIGNAL, ICON_STOP, PRESS_SCALE, duration, hero_aura_shader,
    vector_icon,
};

pub fn vpn_hero_card(state: MobileState) -> impl IntoElement {
    let running = move || state.phase.get() == VpnUiPhase::Connected;
    view()
        .test_id("mobile-vpn-hero")
        .relative()
        .overflow_hidden()
        .rounded(px(24.0))
        .bg(move || theme().card)
        .border(px(1.0))
        .border_color(move || {
            if running() {
                theme().primary.opacity(0.45_f32)
            } else {
                theme().border.opacity(0.32_f32)
            }
        })
        .child(hero_aura_shader(running))
        .child(
            view()
                .flex_col()
                .gap_4()
                .p_5()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            text(|| t!("overview.connection_label"))
                                .text_size(px(13.5))
                                .text_color(move || theme().muted_foreground),
                        )
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(when(
                                    move || state.phase.get() == VpnUiPhase::Unauthorized,
                                    || pill(Tone::Warning, || t!("overview.status.unauthorized")),
                                ))
                                .child(when(
                                    move || state.phase.get() == VpnUiPhase::Error,
                                    || pill(Tone::Danger, || t!("overview.status.error")),
                                ))
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap_1()
                                        .child(vector_icon(ICON_SIGNAL, 15.0, move || {
                                            if running() {
                                                theme().primary
                                            } else {
                                                theme().muted_foreground
                                            }
                                        }))
                                        .child(
                                            text(move || match state.live_mode.get().as_str() {
                                                "global" => t!("proxies.mode.global"),
                                                "direct" => t!("proxies.mode.direct"),
                                                _ => t!("proxies.mode.rule"),
                                            })
                                            .text_size(px(13.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(move || {
                                                if running() {
                                                    theme().primary
                                                } else {
                                                    theme().muted_foreground
                                                }
                                            }),
                                        ),
                                ),
                        ),
                )
                .child(
                    view()
                        .flex_col()
                        .gap_1()
                        .child(
                            text(move || status_title(state.phase.get()))
                                .test_id("mobile-vpn-status-title")
                                .text_size(px(30.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            text(move || status_subtitle(state.phase.get()))
                                .text_size(px(14.0))
                                .text_color(move || theme().muted_foreground),
                        ),
                )
                .child(when(running, move || live_session_strip(state)))
                .child(when(running, move || hero_cta_button(state, true)))
                .child(when(
                    move || !running(),
                    move || hero_cta_button(state, false),
                )),
        )
}

fn live_session_strip(state: MobileState) -> impl IntoElement {
    view()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded(px(14.0))
        .bg(move || theme().background.opacity(0.65_f32))
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(move || {
                        let zh = state.prefs.get().language == AppLanguage::ZhCn;
                        t!(
                            "overview.uptime",
                            duration = format_uptime(state.uptime_secs.get(), zh)
                        )
                    })
                    .text_size(px(13.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || theme().foreground),
                )
                .child(secondary_button(
                    "mobile-overview-open-conns",
                    || t!("overview.view_connections"),
                    || false,
                    move || state.open_more(MoreSection::Connections),
                )),
        )
        .child(
            text(move || {
                let snap = state.traffic.get();
                t!(
                    "overview.live_summary",
                    count = snap.active_count,
                    up = format_bytes(snap.active_upload_total),
                    down = format_bytes(snap.active_download_total)
                )
            })
            .text_size(px(12.5))
            .text_color(move || theme().muted_foreground),
        )
}

fn hero_cta_button(state: MobileState, is_stop: bool) -> AnyElement {
    let test_id = if is_stop {
        "mobile-vpn-stop"
    } else {
        "mobile-vpn-start"
    };
    let disabled = move || {
        state.busy_vpn.get()
            || (!is_stop
                && matches!(
                    state.phase.get(),
                    VpnUiPhase::Connecting | VpnUiPhase::WaitingPermission
                ))
    };
    let icon_path = if is_stop { ICON_STOP } else { ICON_PLAY };
    let fg_color = move || {
        if is_stop {
            theme()
                .color("destructive-foreground")
                .unwrap_or(theme().primary_foreground)
        } else {
            theme().primary_foreground
        }
    };
    button()
        .test_id(test_id)
        .disabled(disabled)
        .on_press(move || {
            if is_stop {
                state.stop_vpn();
            } else {
                state.start_vpn();
            }
        })
        .w_full()
        .min_h(px(54.0))
        .px_5()
        .py_3()
        .rounded_full()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_2()
        .bg(move || {
            if is_stop {
                theme().destructive
            } else {
                theme().primary
            }
        })
        .transition_transform()
        .transition_colors()
        .duration(move || duration(FAST_MS))
        .active(move |s| {
            s.scale(if reduce_motion() { 1.0 } else { PRESS_SCALE })
                .bg(move || {
                    if is_stop {
                        theme().destructive.opacity(0.88_f32)
                    } else {
                        theme().primary.opacity(0.88_f32)
                    }
                })
        })
        .opacity(move || if disabled() { 0.45_f32 } else { 1.0_f32 })
        .child(vector_icon(icon_path, 18.0, fg_color))
        .child(
            text(move || {
                if is_stop {
                    t!("overview.action.disconnect")
                } else if disabled() {
                    t!("overview.action.connecting")
                } else {
                    t!("overview.action.connect")
                }
            })
            .text_size(px(16.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(fg_color),
        )
        .into_element()
}

fn status_title(phase: VpnUiPhase) -> String {
    match phase {
        VpnUiPhase::Connected => t!("overview.status.connected"),
        VpnUiPhase::Connecting => t!("overview.status.connecting"),
        VpnUiPhase::WaitingPermission => t!("overview.status.waiting_permission"),
        VpnUiPhase::Unauthorized => t!("overview.status.unauthorized"),
        VpnUiPhase::Disconnected => t!("overview.status.disconnected"),
        VpnUiPhase::Error => t!("overview.status.error"),
    }
}

fn status_subtitle(phase: VpnUiPhase) -> String {
    match phase {
        VpnUiPhase::Connected => t!("overview.subtitle.connected"),
        VpnUiPhase::Connecting => t!("overview.subtitle.connecting"),
        VpnUiPhase::WaitingPermission => t!("overview.subtitle.waiting_permission"),
        VpnUiPhase::Unauthorized => t!("overview.subtitle.unauthorized"),
        VpnUiPhase::Disconnected => t!("overview.subtitle.disconnected"),
        VpnUiPhase::Error => t!("overview.subtitle.error"),
    }
}
