//! 概览页数据可视化面板：使用 NSH 原生 `Plot` 与 `Canvas` 展示实时流量曲线、
//! 代理/直连比例环形图、近 7 日流量柱状图以及高频快捷入口。

use lanpath_client::stats::{DailyTotalRow, TodaySummary};
use nsh_base::theme;
use nsh_core::prelude::*;

use super::{shortcuts, visuals};
use crate::Page;
use crate::app_state::{AppState, TrafficSnapshot};
use crate::connections::{format_bytes, format_rate};
use crate::ui::button::{ButtonSize, ButtonVariant, button};
use crate::ui::icon::{Icon, Tone, icon_sized};
use crate::ui::layout::{SurfaceLevel, section_title, surface};

pub(super) fn dashboard(state: AppState, page: Signal<Page>) -> AnyElement {
    let traffic = state.traffic;
    let today_memo = computed(move || traffic.get().today);
    let days_memo = computed(move || traffic.get().recent_days);
    view()
        .flex_col()
        .gap_5()
        .child(
            view()
                .gap_5()
                .style_with(move |s| {
                    if window().width.0 < 1040.0 || font_scale() > 1.3 {
                        s.flex_col()
                    } else {
                        s.flex_row()
                    }
                })
                .child(realtime_traffic_card(traffic, page))
                .child(proxy_ratio_card(today_memo)),
        )
        .child(
            view()
                .gap_5()
                .style_with(move |s| {
                    if window().width.0 < 1040.0 || font_scale() > 1.3 {
                        s.flex_col()
                    } else {
                        s.flex_row()
                    }
                })
                .child(daily_usage_card(days_memo))
                .child(shortcuts::quick_shortcuts_card(page)),
        )
        .into_element()
}

pub(super) fn live_rates(traffic: Signal<TrafficSnapshot>) -> AnyElement {
    let rate = |id: &'static str,
                label: fn() -> String,
                color: &'static str,
                value: fn(&TrafficSnapshot) -> String| {
        view()
            .flex_col()
            .gap_1()
            .child(legend_dot(
                move || theme().color(color).unwrap_or(theme().primary),
                label,
            ))
            .child(
                text(move || value(&traffic.get()))
                    .test_id(id)
                    .text_size(px(19.0))
                    .font_weight(FontWeight::SEMIBOLD),
            )
    };
    view()
        .flex_row()
        .flex_wrap()
        .gap_5()
        .child(rate(
            "overview-rate-down",
            || t!("overview.analytics.download"),
            "chart-download",
            |s| format_rate(s.down_bps),
        ))
        .child(rate(
            "overview-rate-up",
            || t!("overview.analytics.upload"),
            "chart-upload",
            |s| format_rate(s.up_bps),
        ))
        .into_element()
}

fn realtime_traffic_card(traffic: Signal<TrafficSnapshot>, page: Signal<Page>) -> AnyElement {
    let history_memo = computed(move || traffic.get().history);
    surface(SurfaceLevel::Card)
        .test_id("overview-traffic-chart")
        .p_5()
        .flex_col()
        .gap_3()
        .flex_1()
        .min_w(px(0.0))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(section_title(|| t!("overview.analytics.traffic_title")))
                .child(
                    button(ButtonVariant::Ghost)
                        .size(ButtonSize::Sm)
                        .test_id("overview-goto-connections")
                        .prefix(|| icon_sized(Icon::Connections, Tone::Primary, 13.0))
                        .label(|| t!("overview.analytics.view_connections"))
                        .on_press(move || page.set(Page::Connections)),
                ),
        )
        .child(visuals::realtime_traffic_canvas(history_memo, 148.0))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_4()
                        .child(legend_dot(
                            move || theme().color("chart-download").unwrap_or(theme().primary),
                            || t!("overview.analytics.download"),
                        ))
                        .child(legend_dot(
                            move || {
                                theme()
                                    .color("chart-upload")
                                    .unwrap_or(theme().accent_foreground)
                            },
                            || t!("overview.analytics.upload"),
                        )),
                )
                .child(
                    text(move || {
                        let snap = traffic.get();
                        t!(
                            "overview.analytics.active_conns_count",
                            count = snap.active_count
                        )
                    })
                    .text_size(px(12.0))
                    .text_color(move || theme().muted_foreground),
                ),
        )
        .into_element()
}

fn proxy_ratio_card(today_memo: Memo<TodaySummary>) -> AnyElement {
    surface(SurfaceLevel::Card)
        .test_id("overview-ratio-card")
        .p_5()
        .flex_col()
        .gap_3()
        .flex_1()
        .min_w(px(0.0))
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(section_title(|| t!("overview.analytics.ratio_title")))
                .child(
                    text(move || {
                        let d = today_memo.get().date;
                        if d.is_empty() {
                            t!("overview.analytics.today")
                        } else {
                            d
                        }
                    })
                    .text_size(px(12.0))
                    .text_color(move || theme().muted_foreground),
                ),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_5()
                .child(visuals::proxy_ratio_canvas(today_memo))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(150.0))
                        .flex_col()
                        .gap_2()
                        .child(ratio_stat_row(
                            move || theme().primary,
                            || t!("overview.analytics.proxied"),
                            move || {
                                let t_sum = today_memo.get();
                                let bytes = t_sum
                                    .proxied_upload_bytes
                                    .saturating_add(t_sum.proxied_download_bytes)
                                    .max(0) as u64;
                                format_bytes(bytes)
                            },
                        ))
                        .child(ratio_stat_row(
                            move || {
                                theme()
                                    .color("success")
                                    .unwrap_or(theme().secondary_foreground)
                            },
                            || t!("overview.analytics.direct"),
                            move || {
                                let t_sum = today_memo.get();
                                let total = t_sum
                                    .upload_bytes
                                    .saturating_add(t_sum.download_bytes)
                                    .max(0) as u64;
                                let proxied = t_sum
                                    .proxied_upload_bytes
                                    .saturating_add(t_sum.proxied_download_bytes)
                                    .max(0) as u64;
                                format_bytes(total.saturating_sub(proxied))
                            },
                        ))
                        .child(ratio_stat_row(
                            move || theme().muted_foreground,
                            || t!("overview.analytics.today_conns"),
                            move || today_memo.get().connection_count.to_string(),
                        ))
                        .child(ratio_stat_row(
                            move || theme().muted_foreground,
                            || t!("overview.analytics.today_targets"),
                            move || today_memo.get().target_count.to_string(),
                        )),
                ),
        )
        .into_element()
}

fn daily_usage_card(days_memo: Memo<Vec<DailyTotalRow>>) -> AnyElement {
    const BAR_AREA_H: f32 = 128.0;
    let normalized = move || {
        let days = days_memo.get();
        if days.is_empty() {
            return (1..=7)
                .map(|i| (format!("D-{i}"), 0.0_f32, 0.0_f32))
                .collect::<Vec<_>>();
        }
        let max_total = days.iter().fold(1024.0_f64, |acc, d| {
            let total = d.upload_bytes.saturating_add(d.download_bytes).max(0) as f64;
            acc.max(total)
        });
        days.into_iter()
            .map(|d| {
                let label = d.date.get(5..).unwrap_or(&d.date).to_owned();
                let proxied = d.proxied_bytes.max(0) as f64;
                let direct = d.direct_bytes.max(0) as f64;
                let p_h =
                    ((proxied / max_total) as f32 * (BAR_AREA_H - 8.0)).clamp(0.0, BAR_AREA_H);
                let d_h = ((direct / max_total) as f32 * (BAR_AREA_H - 8.0)).clamp(0.0, BAR_AREA_H);
                (label, p_h, d_h)
            })
            .collect()
    };

    surface(SurfaceLevel::Card)
        .test_id("overview-daily-chart")
        .p_5()
        .flex_col()
        .gap_3()
        .flex_1()
        .min_w(px(0.0))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(section_title(|| t!("overview.analytics.daily_title")))
                .child(
                    text(move || {
                        let sum: u64 = days_memo
                            .get()
                            .iter()
                            .map(|d| d.upload_bytes.saturating_add(d.download_bytes).max(0) as u64)
                            .sum();
                        t!("overview.analytics.daily_total", size = format_bytes(sum))
                    })
                    .text_size(px(12.5))
                    .text_color(move || theme().muted_foreground),
                ),
        )
        .child(
            view()
                .h(px(BAR_AREA_H + 22.0))
                .w_full()
                .flex_row()
                .items_end()
                .gap_2()
                .pt_2()
                .border_t(px(1.0))
                .border_color(move || theme().border.opacity(0.32_f32))
                .child(each(
                    normalized,
                    |(label, p_h, d_h)| format!("{label}:{:.1}:{:.1}", p_h, d_h),
                    |item, _| {
                        let (label, p_h, d_h) = item.get_untracked();
                        let min_vis = |v: f32| if v > 0.5 { v.max(4.0) } else { 0.0 };
                        let ph = min_vis(p_h);
                        let dh = min_vis(d_h);
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex_col()
                            .items_center()
                            .justify_end()
                            .gap_1()
                            .child(
                                view()
                                    .w(px(22.0))
                                    .h(px(BAR_AREA_H))
                                    .flex_col()
                                    .justify_end()
                                    .items_center()
                                    .rounded(px(5.0))
                                    .bg(move || theme().muted.opacity(0.35_f32))
                                    .overflow_hidden()
                                    .child(when(
                                        move || dh > 0.0,
                                        move || {
                                            view().w_full().h(px(dh)).bg(move || {
                                                theme()
                                                    .color("success")
                                                    .unwrap_or(theme().secondary_foreground)
                                                    .opacity(0.78_f32)
                                            })
                                        },
                                    ))
                                    .child(when(
                                        move || ph > 0.0,
                                        move || {
                                            view().w_full().h(px(ph)).bg(move || theme().primary)
                                        },
                                    )),
                            )
                            .child(
                                text(label)
                                    .text_size(px(11.0))
                                    .text_color(move || theme().muted_foreground),
                            )
                    },
                )),
        )
        .into_element()
}

fn legend_dot(
    dot_color: impl Fn() -> AdaptiveColor + 'static,
    label: impl Fn() -> String + 'static,
) -> AnyElement {
    view()
        .flex_row()
        .items_center()
        .gap_1()
        .child(view().size(px(8.0)).rounded_full().bg(dot_color))
        .child(
            text(label)
                .text_size(px(12.0))
                .text_color(move || theme().muted_foreground),
        )
        .into_element()
}

fn ratio_stat_row(
    dot_color: impl Fn() -> AdaptiveColor + 'static,
    label: impl Fn() -> String + 'static,
    value: impl Fn() -> String + 'static,
) -> AnyElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(legend_dot(dot_color, label))
        .child(
            text(value)
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD),
        )
        .into_element()
}
