//! 概览页：Lanpath 品牌顶栏、单行生效订阅条、连接主卡、连接后快捷控制、实时图表与错误提示。

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::app_state::{MobileState, MobileTab, MoreSection, VpnUiPhase};
use crate::format::format_subscription_userinfo;
use crate::overview_analytics;
use crate::overview_hero::vpn_hero_card;
use crate::platform::current_platform;
use crate::theme::AppLanguage;
use crate::ui::{Tone, card, pill, primary_button, secondary_button, segment_chip, show_toast};
use crate::ui_motion::{INSTANT_MS, brand_logo_badge, duration};

pub fn overview_page(state: MobileState) -> AnyElement {
    scroll()
        .flex_1()
        .min_h(px(0.0))
        .child(
            view()
                .flex_col()
                .gap_4()
                .p_4()
                .pb(move || px(108.0) + safe_area().bottom)
                .child(header_bar(state))
                .child(subscription_pill_bar(state))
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
                .child(overview_analytics::analytics_section(state))
                .child(error_detail_card(state)),
        )
        .into_element()
}

fn header_bar(state: MobileState) -> impl IntoElement {
    view()
        .flex_col()
        .gap_1()
        .pt_1()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .child(brand_logo_badge(36.0))
                        .child(
                            text(|| t!("overview.brand_title"))
                                .text_size(px(23.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(move || theme().foreground),
                        ),
                )
                .child(
                    button()
                        .test_id("mobile-overview-core-badge")
                        .on_press(move || state.open_more(MoreSection::Diagnostics))
                        .child(pill(Tone::Neutral, move || {
                            t!("overview.core_badge", version = state.core_version.get())
                        })),
                ),
        )
        .child(
            text(|| t!("overview.tagline"))
                .text_size(px(13.5))
                .text_color(move || theme().muted_foreground),
        )
}

/// 紧贴品牌顶栏的单行生效订阅条（参考旧版紧凑设计，点击直达二级订阅管理页）。
fn subscription_pill_bar(state: MobileState) -> impl IntoElement {
    button()
        .test_id("mobile-manage-subs")
        .on_press(move || state.open_more(MoreSection::Subscriptions))
        .w_full()
        .min_h(px(52.0))
        .px_4()
        .py_3()
        .rounded(px(16.0))
        .bg(move || theme().card)
        .border(px(1.0))
        .border_color(move || theme().border.opacity(0.32_f32))
        .transition_colors()
        .duration(move || duration(INSTANT_MS))
        .active(|s| s.bg(move || theme().accent.opacity(0.5_f32)))
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            text(|| t!("overview.active_sub.title"))
                .text_size(px(14.0))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .justify_end()
                .gap_2()
                .child(
                    text(move || match state.active_subscription() {
                        Some(sub) => {
                            let nodes = t!("overview.active_sub.nodes", count = sub.node_count);
                            let zh = state.prefs.get().language == AppLanguage::ZhCn;
                            if let Some(quota) = sub
                                .userinfo
                                .as_ref()
                                .and_then(|u| format_subscription_userinfo(u, zh))
                            {
                                format!("{} · {} · {}", sub.name, nodes, quota)
                            } else {
                                format!("{} · {}", sub.name, nodes)
                            }
                        }
                        None => t!("overview.active_sub.none"),
                    })
                    .text_size(px(14.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || theme().foreground)
                    .truncate(),
                )
                .child(
                    text("›")
                        .text_size(px(18.0))
                        .text_color(move || theme().muted_foreground),
                ),
        )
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
                    move || state.open_more(MoreSection::Subscriptions),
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

fn error_detail_card(state: MobileState) -> impl IntoElement {
    when(
        move || state.last_error.get().is_some(),
        move || {
            card()
                .test_id("mobile-vpn-error-card")
                .border_color(move || theme().destructive.opacity(0.6_f32))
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
