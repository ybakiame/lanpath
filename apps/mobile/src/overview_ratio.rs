//! 概览页今日代理/直连比例环形图卡片（原生 NSH `Canvas` 矢量绘制）。

use nsh_base::theme;
use nsh_core::canvas::LineCap;
use nsh_core::prelude::*;

use crate::format::format_bytes;
use crate::telemetry::TrafficSnapshot;
use crate::ui::card;

pub fn proxy_ratio_card(traffic: Signal<TrafficSnapshot>) -> AnyElement {
    card()
        .test_id("mobile-overview-ratio-card")
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(|| t!("overview.analytics.ratio_title"))
                        .text_size(px(16.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(move || {
                        let d = traffic.get().today.date;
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
                .items_center()
                .gap_4()
                .child(proxy_ratio_canvas(traffic))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_col()
                        .gap_2()
                        .child(ratio_stat_row(
                            move || theme().primary,
                            || t!("overview.analytics.proxied"),
                            move || {
                                let s = traffic.get().today;
                                let bytes = s
                                    .proxied_upload_bytes
                                    .saturating_add(s.proxied_download_bytes)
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
                                let s = traffic.get().today;
                                let total =
                                    s.upload_bytes.saturating_add(s.download_bytes).max(0) as u64;
                                let proxied = s
                                    .proxied_upload_bytes
                                    .saturating_add(s.proxied_download_bytes)
                                    .max(0) as u64;
                                format_bytes(total.saturating_sub(proxied))
                            },
                        ))
                        .child(ratio_stat_row(
                            move || theme().muted_foreground,
                            || t!("overview.analytics.today_conns"),
                            move || traffic.get().today.connection_count.to_string(),
                        ))
                        .child(ratio_stat_row(
                            move || theme().muted_foreground,
                            || t!("overview.analytics.today_targets"),
                            move || traffic.get().today.target_count.to_string(),
                        )),
                ),
        )
        .into_element()
}

fn proxy_ratio_canvas(traffic: Signal<TrafficSnapshot>) -> AnyElement {
    const SIZE: f32 = 114.0;
    const CENTER: f32 = SIZE / 2.0;
    const RADIUS: f32 = 42.0;
    const STROKE: f32 = 11.0;

    view()
        .test_id("mobile-overview-ratio-canvas")
        .relative()
        .size(px(SIZE))
        .flex_none()
        .child(
            canvas(move || {
                let today = traffic.get().today;
                let total = today
                    .upload_bytes
                    .saturating_add(today.download_bytes)
                    .max(0) as f64;
                let proxied = today
                    .proxied_upload_bytes
                    .saturating_add(today.proxied_download_bytes)
                    .max(0) as f64;
                let ratio = if total > 0.0 {
                    (proxied / total).clamp(0.0, 1.0) as f32
                } else {
                    0.0
                };

                let t = theme();
                let track_color = color(t.muted);
                let proxy_color = color(t.primary);
                let direct_color = color(t.color("success").unwrap_or(t.secondary_foreground));

                let mut p = Painter::new()
                    .begin_path()
                    .arc(px(CENTER), px(CENTER), px(RADIUS), deg(0.0), deg(360.0))
                    .line_width(px(STROKE))
                    .stroke_color(track_color)
                    .stroke();

                if total > 0.0 {
                    let start_deg = -90.0_f32;
                    let proxy_sweep = ratio * 360.0;
                    let direct_sweep = (1.0 - ratio) * 360.0;
                    let gap = if proxy_sweep > 10.0 && direct_sweep > 10.0 {
                        10.0
                    } else {
                        0.0
                    };

                    if direct_sweep > 1.0 {
                        let d_start = start_deg + proxy_sweep + gap * 0.5;
                        let d_end = start_deg + 360.0 - gap * 0.5;
                        if d_end > d_start {
                            p = p
                                .begin_path()
                                .arc(px(CENTER), px(CENTER), px(RADIUS), deg(d_start), deg(d_end))
                                .line_width(px(STROKE))
                                .line_cap(LineCap::Round)
                                .stroke_color(direct_color)
                                .stroke();
                        }
                    }

                    if proxy_sweep > 1.0 {
                        let p_start = start_deg + gap * 0.5;
                        let p_end = start_deg + proxy_sweep - gap * 0.5;
                        if p_end > p_start {
                            p = p
                                .begin_path()
                                .arc(px(CENTER), px(CENTER), px(RADIUS), deg(p_start), deg(p_end))
                                .line_width(px(STROKE))
                                .line_cap(LineCap::Round)
                                .stroke_color(proxy_color)
                                .stroke();
                        }
                    }
                }
                p
            })
            .size(px(SIZE)),
        )
        .child(
            view()
                .absolute()
                .inset(px(0.0))
                .flex_col()
                .items_center()
                .justify_center()
                .child(
                    text(move || {
                        let today = traffic.get().today;
                        let total = today
                            .upload_bytes
                            .saturating_add(today.download_bytes)
                            .max(0) as u64;
                        let proxied = today
                            .proxied_upload_bytes
                            .saturating_add(today.proxied_download_bytes)
                            .max(0) as u64;
                        let pct = proxied.saturating_mul(100).checked_div(total).unwrap_or(0);
                        format!("{pct}%")
                    })
                    .text_size(px(18.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(move || theme().foreground),
                )
                .child(
                    text(|| t!("overview.analytics.proxied_short"))
                        .text_size(px(11.0))
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .into_element()
}

pub fn legend_dot(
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
        .gap_2()
        .child(legend_dot(dot_color, label))
        .child(
            text(value)
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .into_element()
}
