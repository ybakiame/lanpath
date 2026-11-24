//! 移动端概览页数据可视化面板（对齐桌面端 `overview_view/analytics.rs`）：
//! 使用 NSH 原生 `Plot` 展示实时流量速率曲线与近 7 日堆叠柱状图，并组合今日比例环形图。

use nsh_base::plot::{BandScale, BarCornerRadii, Curve, Scale, area, bar, grid, line, plot};
use nsh_base::theme;
use nsh_core::element::{RowAccessor, Rows};
use nsh_core::prelude::*;

use crate::app_state::{MobileState, MoreSection};
use crate::format::{format_bytes, format_rate};
use crate::overview_ratio::{legend_dot, proxy_ratio_card};
use crate::telemetry::TrafficSnapshot;
use crate::ui::{card, secondary_button};

pub fn analytics_section(state: MobileState) -> AnyElement {
    let traffic = state.traffic;
    view()
        .flex_col()
        .gap_4()
        .child(realtime_traffic_card(state, traffic))
        .child(proxy_ratio_card(traffic))
        .child(daily_usage_card(traffic))
        .into_element()
}

fn realtime_traffic_card(state: MobileState, traffic: Signal<TrafficSnapshot>) -> AnyElement {
    card()
        .test_id("mobile-overview-traffic-chart")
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
                            text(|| t!("overview.analytics.traffic_title"))
                                .text_size(px(16.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            text(move || {
                                let snap = traffic.get();
                                t!(
                                    "overview.analytics.traffic_live",
                                    down = format_rate(snap.down_bps),
                                    up = format_rate(snap.up_bps)
                                )
                            })
                            .text_size(px(12.5))
                            .text_color(move || theme().muted_foreground),
                        ),
                )
                .child(secondary_button(
                    "mobile-overview-analytics-conns",
                    || t!("overview.view_connections"),
                    || false,
                    move || state.open_more(MoreSection::Connections),
                )),
        )
        .child(
            view().h(px(136.0)).w_full().child(
                plot()
                    .w_full()
                    .h_full()
                    .interactive(false)
                    .data(move || {
                        let history = traffic.get().history;
                        let n = history.len().max(2);
                        let downs: Vec<f64> = history.iter().map(|p| p.down_bps).collect();
                        let ups: Vec<f64> = history.iter().map(|p| p.up_bps).collect();
                        Rows::from_columns(n, [("down".into(), downs), ("up".into(), ups)])
                    })
                    .x_scale(Some(Scale::Point { reverse: false }))
                    .y_scale(move || {
                        let max_val = traffic
                            .get()
                            .history
                            .iter()
                            .fold(0.0_f64, |acc, p| acc.max(p.down_bps).max(p.up_bps));
                        Some(Scale::Linear {
                            domain: Some([0.0, (max_val * 1.15).max(1024.0)]),
                            reverse: false,
                        })
                    })
                    .child(
                        grid()
                            .ticks(Some(3))
                            .stroke_color(move || theme().border.opacity(0.6))
                            .stroke_width(px(1.0)),
                    )
                    .child(
                        area()
                            .y1(Some(RowAccessor::from("down")))
                            .curve(Curve::Linear)
                            .fill_color(move || theme().primary.opacity(0.16))
                            .stroke_none(),
                    )
                    .child(
                        line()
                            .y(Some(RowAccessor::from("down")))
                            .curve(Curve::Linear)
                            .stroke_color(move || theme().primary)
                            .stroke_width(px(2.0)),
                    )
                    .child(
                        area()
                            .y1(Some(RowAccessor::from("up")))
                            .curve(Curve::Linear)
                            .fill_color(move || {
                                theme()
                                    .color("success")
                                    .unwrap_or(theme().accent_foreground)
                                    .opacity(0.14)
                            })
                            .stroke_none(),
                    )
                    .child(
                        line()
                            .y(Some(RowAccessor::from("up")))
                            .curve(Curve::Linear)
                            .stroke_color(move || {
                                theme()
                                    .color("success")
                                    .unwrap_or(theme().accent_foreground)
                            })
                            .stroke_width(px(1.75)),
                    ),
            ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_4()
                        .child(legend_dot(
                            move || theme().primary,
                            || t!("overview.analytics.download"),
                        ))
                        .child(legend_dot(
                            move || {
                                theme()
                                    .color("success")
                                    .unwrap_or(theme().accent_foreground)
                            },
                            || t!("overview.analytics.upload"),
                        )),
                )
                .child(
                    text(move || {
                        t!(
                            "overview.analytics.active_conns_count",
                            count = traffic.get().active_count
                        )
                    })
                    .text_size(px(12.0))
                    .text_color(move || theme().muted_foreground),
                ),
        )
        .into_element()
}

fn daily_usage_card(traffic: Signal<TrafficSnapshot>) -> AnyElement {
    let mut band = BandScale::default();
    band.padding_inner = Percentage(0.32);
    band.padding_outer = Percentage(0.14);
    let band_scale = Scale::Band(band);

    let mut top_radii = BarCornerRadii::default();
    top_radii.top_left = px(4.0);
    top_radii.top_right = px(4.0);

    card()
        .test_id("mobile-overview-daily-chart")
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(|| t!("overview.analytics.daily_title"))
                        .text_size(px(16.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(move || {
                        let sum: u64 = traffic
                            .get()
                            .recent_days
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
            view().h(px(128.0)).w_full().child(
                plot()
                    .w_full()
                    .h_full()
                    .interactive(false)
                    .data(move || {
                        let days = traffic.get().recent_days;
                        if days.is_empty() {
                            return Rows::from_columns(
                                7,
                                [
                                    ("proxied".into(), vec![0.0; 7]),
                                    ("direct".into(), vec![0.0; 7]),
                                ],
                            );
                        }
                        let proxied: Vec<f64> =
                            days.iter().map(|d| d.proxied_bytes.max(0) as f64).collect();
                        let direct: Vec<f64> =
                            days.iter().map(|d| d.direct_bytes.max(0) as f64).collect();
                        Rows::from_columns(
                            days.len(),
                            [("proxied".into(), proxied), ("direct".into(), direct)],
                        )
                    })
                    .x_scale(Some(band_scale))
                    .y_scale(move || {
                        let max_day = traffic.get().recent_days.iter().fold(0.0_f64, |acc, d| {
                            let total =
                                d.upload_bytes.saturating_add(d.download_bytes).max(0) as f64;
                            acc.max(total)
                        });
                        Some(Scale::Linear {
                            domain: Some([0.0, (max_day * 1.15).max(1024.0)]),
                            reverse: false,
                        })
                    })
                    .child(
                        grid()
                            .ticks(Some(3))
                            .stroke_color(move || theme().border.opacity(0.55))
                            .stroke_width(px(1.0)),
                    )
                    .child(
                        bar()
                            .value(Some(RowAccessor::from("proxied")))
                            .stack(Some("daily".into()))
                            .corner_radii(top_radii)
                            .fill_color(move || theme().primary)
                            .stroke_none(),
                    )
                    .child(
                        bar()
                            .value(Some(RowAccessor::from("direct")))
                            .stack(Some("daily".into()))
                            .corner_radii(top_radii)
                            .fill_color(move || {
                                theme()
                                    .color("success")
                                    .unwrap_or(theme().secondary_foreground)
                                    .opacity(0.75)
                            })
                            .stroke_none(),
                    ),
            ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .px_1()
                .child(each(
                    move || {
                        let days = traffic.get().recent_days;
                        if days.is_empty() {
                            (1..=7).map(|i| format!("D-{i}")).collect::<Vec<_>>()
                        } else {
                            days.into_iter()
                                .map(|d| d.date.get(5..).unwrap_or(&d.date).to_owned())
                                .collect()
                        }
                    },
                    |label| label.clone(),
                    |item, _| {
                        text(move || item.get())
                            .text_size(px(11.0))
                            .text_color(move || theme().muted_foreground)
                    },
                )),
        )
        .into_element()
}
