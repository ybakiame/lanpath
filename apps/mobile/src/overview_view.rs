//! 概览页按连接控制、订阅与实时统计排列。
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
    ICON_CHECK_CIRCLE, ICON_FILE_TEXT, INSTANT_MS, brand_logo_badge, duration, vector_icon,
};

pub fn overview_page(state: MobileState, offset: Signal<Point<Points>>) -> AnyElement {
    crate::ui::page_scroll(offset)
        .test_id("mobile-overview-scroll")
        .child(
            view()
                .flex_col()
                .gap_3()
                .p_3()
                .pb(move || px(102.0) + safe_area().bottom)
                .child(header_bar(state))
                .child(vpn_hero_card(state))
                .child(error_detail_card(state))
                .child(when(
                    move || state.active_subscription().is_some(),
                    move || subscription_summary_card(state),
                ))
                .child(when(
                    move || state.active_subscription().is_none(),
                    move || quick_start_card(state),
                ))
                .child(notification_card(state))
                .child(overview_analytics::analytics_section(state)),
        )
        .into_element()
}

fn header_bar(state: MobileState) -> impl IntoElement {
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
        .child(icon_button(
            "mobile-overview-core-badge",
            ICON_CHECK_CIRCLE,
            move || t!("overview.core_badge", version = state.core_version.get()),
            || false,
            move || state.open_more(MoreSection::Diagnostics),
        ))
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
                .min_h(px(48.0))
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
        .child(when(
            move || quota(state).is_some(),
            move || {
                text(move || quota(state).unwrap_or_default())
                    .text_size(px(13.))
                    .text_color(move || theme().muted_foreground)
            },
        ))
        .child(when(
            move || state.phase.get() == VpnUiPhase::Connected,
            move || {
                button()
                    .test_id("mobile-overview-switch-node")
                    .w_full()
                    .min_h(px(48.))
                    .flex_row()
                    .gap_2()
                    .items_center()
                    .active(|s| s.bg(move || theme().accent))
                    .on_press(move || {
                        state.tab.set(MobileTab::Proxies);
                        haptic(Haptic::Selection);
                    })
                    .child(vector_icon(crate::ui_motion::ICON_SIGNAL, 17., move || {
                        theme().primary
                    }))
                    .child(
                        text(move || {
                            state
                                .live_proxy_summary
                                .get()
                                .unwrap_or_else(|| t!("overview.current_outbound"))
                        })
                        .flex_1()
                        .min_w(px(0.))
                        .truncate()
                        .text_size(px(14.))
                        .text_color(move || theme().foreground),
                    )
                    .child(
                        text(|| t!("overview.switch_node"))
                            .text_size(px(13.))
                            .text_color(move || theme().primary),
                    )
            },
        ))
}

fn quota(state: MobileState) -> Option<String> {
    let sub = state.active_subscription()?;
    format_subscription_userinfo(
        sub.userinfo.as_ref()?,
        state.prefs.get().language == AppLanguage::ZhCn,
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
