//! 概览页：清晰的一键连接主卡、实时模式与当前节点快捷控制、新手快速引导与错误详情。

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::app_state::{MobileState, MobileTab, MoreSection, VpnUiPhase};
use crate::format::{format_bytes, format_subscription_userinfo, format_uptime};
use crate::overview_analytics;
use crate::platform::current_platform;
use crate::theme::AppLanguage;
use crate::ui::{
    Tone, card, danger_button, pill, primary_button, secondary_button, segment_chip, show_toast,
};

pub fn overview_page(state: MobileState) -> AnyElement {
    scroll()
        .flex_1()
        .min_h(px(0.0))
        .child(
            view()
                .flex_col()
                .gap_4()
                .p_4()
                .pb(px(28.0))
                .child(header_bar(state))
                .child(vpn_hero_card(state))
                .child(when(
                    move || state.phase.get() == VpnUiPhase::Connected,
                    move || quick_routing_card(state),
                ))
                .child(notification_card(state))
                .child(when(
                    move || state.active_subscription().is_none(),
                    move || quick_start_card(state),
                ))
                .child(when(
                    move || state.active_subscription().is_some(),
                    move || active_subscription_card(state),
                ))
                .child(overview_analytics::analytics_section(state))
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
        .child(
            button()
                .test_id("mobile-overview-core-badge")
                .on_press(move || state.open_more(MoreSection::Diagnostics))
                .child(pill(Tone::Neutral, move || {
                    t!("overview.core_badge", version = state.core_version.get())
                })),
        )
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
                        .text_size(px(21.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || theme().foreground),
                )
                .child(when(
                    move || state.phase.get() == VpnUiPhase::Connected,
                    move || {
                        pill(Tone::Success, move || {
                            match state.live_mode.get().as_str() {
                                "global" => t!("proxies.mode.global"),
                                "direct" => t!("proxies.mode.direct"),
                                _ => t!("proxies.mode.rule"),
                            }
                        })
                    },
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
                                .text_size(px(14.0))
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

fn quick_routing_card(state: MobileState) -> impl IntoElement {
    card()
        .test_id("mobile-overview-quick-routing")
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
                        .gap_1()
                        .child(
                            text(|| t!("overview.current_outbound"))
                                .text_size(px(12.5))
                                .text_color(move || theme().muted_foreground),
                        )
                        .child(
                            text(move || {
                                state
                                    .live_proxy_summary
                                    .get()
                                    .unwrap_or_else(|| "—".to_owned())
                            })
                            .text_size(px(15.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(move || theme().foreground),
                        ),
                )
                .child(secondary_button(
                    "mobile-overview-switch-node",
                    || t!("overview.switch_node"),
                    || false,
                    move || {
                        state.tab.set(MobileTab::Proxies);
                        haptic(Haptic::Selection);
                    },
                )),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(segment_chip(
                    "mobile-overview-mode-rule",
                    move || state.live_mode.get() == "rule",
                    || t!("proxies.mode.rule"),
                    move || state.switch_live_mode("rule"),
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-overview-mode-global",
                    move || state.live_mode.get() == "global",
                    || t!("proxies.mode.global"),
                    move || state.switch_live_mode("global"),
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-overview-mode-direct",
                    move || state.live_mode.get() == "direct",
                    || t!("proxies.mode.direct"),
                    move || state.switch_live_mode("direct"),
                ))),
        )
}

fn quick_start_card(state: MobileState) -> impl IntoElement {
    card()
        .test_id("mobile-quick-start-card")
        .child(
            text(|| t!("overview.quick_start.title"))
                .text_size(px(17.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            text(|| t!("overview.quick_start.hint"))
                .text_size(px(14.0))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(primary_button(
                    "mobile-quick-add-sub",
                    || t!("overview.quick_start.add_sub"),
                    || false,
                    move || {
                        state.tab.set(MobileTab::Subscriptions);
                        haptic(Haptic::Selection);
                    },
                )))
                .child(view().flex_1().child(secondary_button(
                    "mobile-quick-import-backup",
                    || t!("overview.quick_start.import_backup"),
                    || false,
                    move || state.open_more(MoreSection::Backup),
                ))),
        )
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
                .child(pill(Tone::Primary, move || {
                    let count = state.active_subscription().map_or(0, |sub| sub.node_count);
                    t!("overview.active_sub.nodes", count = count)
                })),
        )
        .child(
            text(move || {
                state
                    .active_subscription()
                    .map(|s| s.name)
                    .unwrap_or_default()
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
        .child(secondary_button(
            "mobile-manage-subs",
            || t!("overview.active_sub.manage"),
            || false,
            move || {
                state.tab.set(MobileTab::Subscriptions);
                haptic(Haptic::Selection);
            },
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
                    move || state.open_more(MoreSection::Logs),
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
