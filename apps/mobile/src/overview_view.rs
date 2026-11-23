//! 概览页：真实 VPN 状态主卡、大尺寸启停按钮、通知授权提示、当前订阅与错误详情。

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::app_state::{MobileState, MobileTab, MoreSection, VpnUiPhase};
use crate::format::{format_bytes, format_subscription_userinfo, format_uptime};
use crate::platform::current_platform;
use crate::theme::AppLanguage;
use crate::ui::{Tone, card, danger_button, pill, primary_button, secondary_button, show_toast};

pub fn overview_page(state: MobileState) -> AnyElement {
    scroll()
        .flex_1()
        .min_h(px(0.0))
        .child(
            view()
                .flex_col()
                .gap_4()
                .p_4()
                .pb(px(24.0))
                .child(header_bar(state))
                .child(vpn_hero_card(state))
                .child(notification_card(state))
                .child(active_subscription_card(state))
                .child(error_detail_card(state)),
        )
        .into_element()
}

fn header_bar(state: MobileState) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            text(|| t!("overview.title"))
                .text_size(px(26.0))
                .font_weight(FontWeight::BOLD)
                .text_color(move || theme().foreground),
        )
        .child(pill(Tone::Neutral, move || {
            t!("overview.core_badge", version = state.core_version.get())
        }))
}

fn vpn_hero_card(state: MobileState) -> impl IntoElement {
    card()
        .test_id("mobile-vpn-hero")
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(move || status_title(state.phase.get()))
                        .test_id("mobile-vpn-status-title")
                        .text_size(px(20.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(when(
                    move || state.phase.get() == VpnUiPhase::Connected,
                    || pill(Tone::Success, || t!("overview.status.connected")),
                ))
                .child(when(
                    move || state.phase.get() == VpnUiPhase::Unauthorized,
                    || pill(Tone::Warning, || t!("overview.status.unauthorized")),
                ))
                .child(when(
                    move || state.phase.get() == VpnUiPhase::Error,
                    || pill(Tone::Danger, || t!("overview.status.error")),
                )),
        )
        .child(
            text(move || status_subtitle(state.phase.get()))
                .text_size(px(14.5))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            text(|| t!("overview.path_hint"))
                .text_size(px(12.5))
                .text_color(move || theme().muted_foreground),
        )
        .child(when(
            move || state.phase.get() == VpnUiPhase::Connected,
            move || {
                view()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .rounded(px(10.0))
                    .bg(move || theme().muted)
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
                                move || {
                                    state.more_section.set(MoreSection::Connections);
                                    state.tab.set(MobileTab::More);
                                    haptic(Haptic::Selection);
                                },
                            )),
                    )
                    .child(
                        text(move || {
                            t!(
                                "overview.live_summary",
                                count = state.active_conns_count.get(),
                                up = format_bytes(state.traffic_up.get()),
                                down = format_bytes(state.traffic_down.get())
                            )
                        })
                        .text_size(px(13.0))
                        .text_color(move || theme().muted_foreground),
                    )
            },
        ))
        .child(when(
            move || state.phase.get() == VpnUiPhase::Connected,
            move || {
                danger_button(
                    "mobile-vpn-stop",
                    || t!("overview.action.disconnect"),
                    move || state.busy_vpn.get(),
                    move || state.stop_vpn(),
                )
            },
        ))
        .child(when(
            move || state.phase.get() != VpnUiPhase::Connected,
            move || {
                primary_button(
                    "mobile-vpn-start",
                    move || {
                        if state.busy_vpn.get()
                            || matches!(
                                state.phase.get(),
                                VpnUiPhase::Connecting | VpnUiPhase::WaitingPermission
                            )
                        {
                            t!("overview.action.connecting")
                        } else {
                            t!("overview.action.connect")
                        }
                    },
                    move || {
                        state.busy_vpn.get()
                            || matches!(
                                state.phase.get(),
                                VpnUiPhase::Connecting | VpnUiPhase::WaitingPermission
                            )
                    },
                    move || state.start_vpn(),
                )
            },
        ))
}

fn notification_card(state: MobileState) -> impl IntoElement {
    when(
        move || !state.notification_granted.get(),
        move || {
            card()
                .test_id("mobile-notification-card")
                .child(
                    text(|| t!("overview.notification.title"))
                        .text_size(px(16.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(|| t!("overview.notification.hint"))
                        .text_size(px(14.0))
                        .text_color(move || theme().muted_foreground),
                )
                .child(secondary_button(
                    "mobile-grant-notifications",
                    || t!("overview.notification.grant"),
                    || false,
                    || {
                        if let Err(err) = current_platform().request_notification_permission() {
                            show_toast(err.to_string());
                        }
                    },
                ))
        },
    )
}

fn active_subscription_card(state: MobileState) -> impl IntoElement {
    card()
        .test_id("mobile-active-sub-card")
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    text(|| t!("overview.active_sub.title"))
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(when(
                    move || state.active_subscription().is_some(),
                    move || {
                        pill(Tone::Primary, move || {
                            let count = state.active_subscription().map_or(0, |sub| sub.node_count);
                            t!("overview.active_sub.nodes", count = count)
                        })
                    },
                )),
        )
        .child(
            text(move || {
                state
                    .active_subscription()
                    .map(|s| s.name)
                    .unwrap_or_else(|| t!("overview.active_sub.none"))
            })
            .text_size(px(16.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || theme().foreground),
        )
        .child(when(
            move || {
                state
                    .active_subscription()
                    .and_then(|s| s.userinfo)
                    .is_some()
            },
            move || {
                text(move || {
                    let zh = state.prefs.get().language == AppLanguage::ZhCn;
                    state
                        .active_subscription()
                        .and_then(|s| s.userinfo)
                        .and_then(|u| format_subscription_userinfo(&u, zh))
                        .unwrap_or_default()
                })
                .text_size(px(13.0))
                .text_color(move || theme().muted_foreground)
            },
        ))
        .child(when(
            move || state.active_subscription().is_none(),
            || {
                text(|| t!("overview.active_sub.none_hint"))
                    .text_size(px(13.5))
                    .text_color(move || theme().muted_foreground)
            },
        ))
        .child(secondary_button(
            "mobile-manage-subs",
            || t!("overview.active_sub.manage"),
            || false,
            move || state.tab.set(MobileTab::Subscriptions),
        ))
}

fn error_detail_card(state: MobileState) -> impl IntoElement {
    when(
        move || state.last_error.get().is_some(),
        move || {
            card()
                .test_id("mobile-vpn-error-card")
                .border_color(move || theme().destructive)
                .child(
                    text(|| t!("overview.error_card.title"))
                        .text_size(px(15.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().destructive),
                )
                .child(
                    text(move || state.last_error.get().unwrap_or_default())
                        .text_size(px(13.0))
                        .text_color(move || theme().foreground),
                )
                .child(secondary_button(
                    "mobile-open-logs-from-error",
                    || t!("overview.error_card.view_logs"),
                    || false,
                    move || {
                        state.more_section.set(MoreSection::Logs);
                        state.tab.set(MobileTab::More);
                    },
                ))
        },
    )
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
