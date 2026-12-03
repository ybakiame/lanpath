//! 概览页：高密度产品化仪表盘布局——精简品牌顶栏、订阅与当前出站复合条、
//! 核心启停控制卡、2 列实时遥测（连接 + 迷你速率图）、分流比例环与近 7 日用量。

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::app_state::{MobileState, MobileTab, MoreSection, VpnUiPhase};
use crate::format::format_subscription_userinfo;
use crate::overview_analytics;
use crate::overview_hero::vpn_hero_card;
use crate::platform::current_platform;
use crate::theme::AppLanguage;
use crate::ui::{Tone, card, primary_button, secondary_button, show_toast};
use crate::ui_compact::{compact_action, icon_button};
use crate::ui_motion::{
    ICON_CHECK_CIRCLE, ICON_FILE_TEXT, ICON_POWER, INSTANT_MS, brand_logo_badge, duration,
    vector_icon,
};

pub fn overview_page(state: MobileState) -> AnyElement {
    scroll()
        .flex_1()
        .min_h(px(0.0))
        .child(
            view()
                .flex_col()
                .gap_3()
                .p_3()
                .pb(move || px(102.0) + safe_area().bottom)
                .child(header_bar(state))
                .child(subscription_summary_card(state))
                .child(vpn_hero_card(state))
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
    let running = move || state.phase.get() == VpnUiPhase::Connected;
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .px_1()
        .pt_1()
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .child(brand_logo_badge(30.0))
                .child(
                    text(|| t!("overview.brand_title"))
                        .text_size(px(20.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || theme().foreground)
                        .truncate(),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .flex_none()
                .child(icon_button(
                    "mobile-overview-core-badge",
                    ICON_CHECK_CIRCLE,
                    move || t!("overview.core_badge", version = state.core_version.get()),
                    || false,
                    move || state.open_more(MoreSection::Diagnostics),
                ))
                .child(
                    button()
                        .test_id("mobile-overview-power-pill")
                        .on_press(move || {
                            if running() {
                                state.stop_vpn();
                            } else {
                                state.start_vpn();
                            }
                        })
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .min_h(px(34.0))
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded_full()
                        .bg(move || {
                            if running() {
                                theme().primary.opacity(0.18_f32)
                            } else {
                                theme().card
                            }
                        })
                        .border(px(1.0))
                        .border_color(move || {
                            if running() {
                                theme().primary.opacity(0.45_f32)
                            } else {
                                theme().border.opacity(0.32_f32)
                            }
                        })
                        .child(vector_icon(ICON_POWER, 14.0, move || {
                            if running() {
                                theme().primary
                            } else {
                                theme().muted_foreground
                            }
                        }))
                        .child(
                            text(move || {
                                if running() {
                                    t!("overview.status.connected")
                                } else {
                                    t!("overview.status.disconnected")
                                }
                            })
                            .text_size(px(12.5))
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
        )
}

/// 紧凑复合订阅与当前出站卡：上方点击直达二级订阅管理，下方展示配额与当前出站快捷切换。
fn subscription_summary_card(state: MobileState) -> impl IntoElement {
    card()
        .gap(px(8.0))
        .child(
            button()
                .test_id("mobile-manage-subs")
                .on_press(move || state.open_more(MoreSection::Subscriptions))
                .w_full()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .min_h(px(36.0))
                .rounded(px(10.0))
                .transition_colors()
                .duration(move || duration(INSTANT_MS))
                .active(|s| s.bg(move || theme().accent.opacity(0.4_f32)))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(vector_icon(ICON_FILE_TEXT, 17.0, move || theme().primary))
                        .child(
                            text(move || match state.active_subscription() {
                                Some(sub) => {
                                    let nodes =
                                        t!("overview.active_sub.nodes", count = sub.node_count);
                                    format!("{} · {}", sub.name, nodes)
                                }
                                None => t!("overview.active_sub.none"),
                            })
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(14.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(move || theme().foreground)
                            .truncate(),
                        ),
                )
                .child(crate::ui_motion::vector_icon(
                    nsh_icon_lucide::Lucide::ChevronRight,
                    18.0,
                    move || theme().muted_foreground,
                )),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(move || match state.active_subscription() {
                        Some(sub) => {
                            let zh = state.prefs.get().language == AppLanguage::ZhCn;
                            sub.userinfo
                                .as_ref()
                                .and_then(|u| format_subscription_userinfo(u, zh))
                                .unwrap_or_else(|| t!("overview.active_sub.title"))
                        }
                        None => t!("overview.tagline"),
                    })
                    .flex_1()
                    .min_w(px(0.0))
                    .text_size(px(12.0))
                    .text_color(move || theme().muted_foreground)
                    .truncate(),
                )
                .child(when(
                    move || state.phase.get() == VpnUiPhase::Connected,
                    move || {
                        compact_action(
                            "mobile-overview-switch-node",
                            Tone::Neutral,
                            move || {
                                state
                                    .live_proxy_summary
                                    .get()
                                    .unwrap_or_else(|| t!("overview.switch_node"))
                            },
                            || false,
                            move || {
                                state.tab.set(MobileTab::Proxies);
                                haptic(Haptic::Selection);
                            },
                        )
                    },
                )),
        )
}

fn quick_start_card(state: MobileState) -> impl IntoElement {
    card()
        .test_id("mobile-quick-start-card")
        .child(
            text(|| t!("overview.quick_start.title"))
                .text_size(px(15.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            text(|| t!("overview.quick_start.hint"))
                .text_size(px(13.0))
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
            card().test_id("mobile-notification-card").child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                text(|| t!("overview.notification.title"))
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(move || theme().foreground),
                            )
                            .child(
                                text(|| t!("overview.notification.hint"))
                                    .text_size(px(12.0))
                                    .text_color(move || theme().muted_foreground),
                            ),
                    )
                    .child(compact_action(
                        "mobile-grant-notifications",
                        Tone::Primary,
                        || t!("overview.notification.grant"),
                        || false,
                        || {
                            if let Err(err) = current_platform().request_notification_permission() {
                                show_toast(err.to_string());
                            }
                        },
                    )),
            )
        },
    )
}

fn error_detail_card(state: MobileState) -> impl IntoElement {
    when(
        move || state.last_error.get().is_some(),
        move || {
            card()
                .test_id("mobile-vpn-error-card")
                .border_color(move || theme().destructive.opacity(0.55_f32))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            text(|| t!("overview.error_card.title"))
                                .text_size(px(14.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().destructive),
                        )
                        .child(compact_action(
                            "mobile-open-logs-from-error",
                            Tone::Neutral,
                            || t!("overview.error_card.view_logs"),
                            || false,
                            move || state.open_more(MoreSection::Logs),
                        )),
                )
                .child(
                    text(move || state.last_error.get().unwrap_or_default())
                        .text_size(px(12.5))
                        .text_color(move || theme().foreground),
                )
        },
    )
}
