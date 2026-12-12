//! 概览页高密度核心启停控制卡：静态微光背景、紧凑状态与运行时间、
//! 全宽胶囊启停按钮及连接后内联规则/全局/直连三态切换。

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::app_state::{MobileState, VpnUiPhase};
use crate::format::format_uptime;
use crate::theme::AppLanguage;
use crate::ui::{Tone, pill};
use crate::ui_compact::compact_chip;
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
        .rounded(move || theme().number("radius-lg").map(px).unwrap_or(px(16.0)))
        .bg(move || theme().card)
        .border(px(1.0))
        .border_color(move || {
            if running() {
                theme().primary.opacity(0.42_f32)
            } else {
                theme().border.opacity(0.30_f32)
            }
        })
        .child(hero_aura_shader(move || state.prefs.get().style, running))
        .child(
            view()
                .flex_col()
                .gap_3()
                .p(px(16.0))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    text(move || status_title(state.phase.get()))
                                        .test_id("mobile-vpn-status-title")
                                        .text_size(px(22.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(move || theme().foreground),
                                )
                                .child(
                                    text(move || {
                                        if running() {
                                            let zh =
                                                state.prefs.get().language == AppLanguage::ZhCn;
                                            t!(
                                                "overview.uptime",
                                                duration =
                                                    format_uptime(state.uptime_secs.get(), zh)
                                            )
                                        } else {
                                            status_subtitle(state.phase.get())
                                        }
                                    })
                                    .text_size(px(12.5))
                                    .text_color(move || theme().muted_foreground)
                                    .truncate(),
                                ),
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
                                        .gap(px(4.0))
                                        .px(px(9.0))
                                        .py(px(4.0))
                                        .rounded_full()
                                        .bg(move || {
                                            if running() {
                                                theme().primary.opacity(0.16_f32)
                                            } else {
                                                theme().muted.opacity(0.65_f32)
                                            }
                                        })
                                        .child(vector_icon(ICON_SIGNAL, 13.0, move || {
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
                                            .text_size(px(12.0))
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
                .child(when(running, move || {
                    view()
                        .test_id("mobile-overview-quick-routing")
                        .flex_row()
                        .gap_2()
                        .child(view().flex_1().child(compact_chip(
                            "mobile-overview-mode-rule",
                            move || state.live_mode.get() == "rule",
                            || t!("proxies.mode.rule"),
                            move || state.switch_live_mode("rule"),
                        )))
                        .child(view().flex_1().child(compact_chip(
                            "mobile-overview-mode-global",
                            move || state.live_mode.get() == "global",
                            || t!("proxies.mode.global"),
                            move || state.switch_live_mode("global"),
                        )))
                        .child(view().flex_1().child(compact_chip(
                            "mobile-overview-mode-direct",
                            move || state.live_mode.get() == "direct",
                            || t!("proxies.mode.direct"),
                            move || state.switch_live_mode("direct"),
                        )))
                }))
                .child(when(running, move || hero_cta_button(state, true)))
                .child(when(
                    move || !running(),
                    move || hero_cta_button(state, false),
                )),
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
        .min_h(px(48.0))
        .px_5()
        .py(px(11.0))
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
        .child(vector_icon(icon_path, 16.0, fg_color))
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
            .text_size(px(15.5))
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
