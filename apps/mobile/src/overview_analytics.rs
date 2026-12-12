//! 移动端概览页高密度数据可视化面板：
//! - 2 列实时遥测卡（活跃连接快览 + 单通道原生 `Canvas` 迷你速率面积折线图）；
//! - 紧凑型今日代理/直连比例环形卡（`Memo` 隔离，仅在 `today` 变化时重绘）；
//! - 纯原生 Flex `View` 硬件合成近 7 日堆叠柱状图（彻底消除 `Plot` 滚动掉帧）。

use lanpath_client::DailyTotalRow;
use nsh_base::{button, theme};
use nsh_core::canvas::{LineCap, LineJoin};
use nsh_core::prelude::*;

use crate::app_state::{MobileState, MoreSection, VpnUiPhase};
use crate::format::{format_bytes, format_rate};
use crate::overview_ratio::proxy_ratio_card;
use crate::telemetry::{TrafficPoint, TrafficSnapshot};
use crate::ui::card;
use crate::ui_motion::{ICON_ACTIVITY, ICON_SIGNAL, INSTANT_MS, duration, vector_icon};

pub fn analytics_section(state: MobileState) -> AnyElement {
    let traffic = state.traffic;
    let history_memo = computed(move || traffic.get().history);
    let today_memo = computed(move || traffic.get().today);
    let days_memo = computed(move || traffic.get().recent_days);

    view()
        .flex_col()
        .gap_3()
        .child(
            view()
                .flex_row()
                .gap(px(10.0))
                .child(active_connections_tile(state, traffic))
                .child(realtime_speed_tile(traffic, history_memo)),
        )
        .child(proxy_ratio_card(today_memo))
        .child(daily_usage_card(days_memo))
        .into_element()
}

fn active_connections_tile(state: MobileState, traffic: Signal<TrafficSnapshot>) -> AnyElement {
    button()
        .test_id("mobile-overview-analytics-conns")
        .on_press(move || state.open_more(MoreSection::Connections))
        .flex_1()
        .min_w(px(0.0))
        .p(px(14.0))
        .rounded(px(18.0))
        .bg(move || theme().card)
        .border(px(1.0))
        .border_color(move || theme().border.opacity(0.30_f32))
        .transition_colors()
        .duration(move || duration(INSTANT_MS))
        .active(|s| s.bg(move || theme().accent.opacity(0.45_f32)))
        .flex_col()
        .justify_between()
        .gap_2()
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
                        .gap(px(6.0))
                        .child(vector_icon(ICON_ACTIVITY, 16.0, move || theme().primary))
                        .child(
                            text(|| t!("more.connections.kpi_active"))
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().muted_foreground),
                        ),
                )
                .child(crate::ui_motion::vector_icon(
                    nsh_icon_lucide::Lucide::ChevronRight,
                    16.0,
                    move || theme().muted_foreground,
                )),
        )
        .child(
            view()
                .flex_col()
                .gap(px(2.0))
                .child(
                    text(move || traffic.get().active_count.to_string())
                        .text_size(px(24.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(move || {
                        let snap = traffic.get();
                        if state.phase.get() == VpnUiPhase::Connected {
                            format!(
                                "↑{} · ↓{}",
                                format_bytes(snap.active_upload_total),
                                format_bytes(snap.active_download_total)
                            )
                        } else {
                            t!(
                                "more.connections.kpi_today_conns",
                                count = snap.today.connection_count
                            )
                        }
                    })
                    .text_size(px(11.5))
                    .text_color(move || theme().muted_foreground)
                    .truncate(),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(5.0))
                .pt_1()
                .children((0..10).map(move |idx| {
                    view().size(px(5.0)).rounded_full().bg(move || {
                        let active = traffic.get().active_count;
                        let lit = active.min(10);
                        if idx < lit {
                            theme().primary
                        } else {
                            theme().muted_foreground.opacity(0.24_f32)
                        }
                    })
                })),
        )
        .into_element()
}

fn realtime_speed_tile(
    traffic: Signal<TrafficSnapshot>,
    history_memo: Memo<Vec<TrafficPoint>>,
) -> AnyElement {
    card()
        .test_id("mobile-overview-traffic-chart")
        .flex_1()
        .min_w(px(0.0))
        .justify_between()
        .gap_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(vector_icon(ICON_SIGNAL, 16.0, move || theme().primary))
                .child(
                    text(|| t!("overview.analytics.traffic_title"))
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().muted_foreground)
                        .truncate(),
                ),
        )
        .child(
            view()
                .flex_col()
                .gap(px(2.0))
                .child(
                    text(move || format!("↓ {}", format_rate(traffic.get().down_bps)))
                        .text_size(px(16.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || theme().foreground)
                        .truncate(),
                )
                .child(
                    text(move || format!("↑ {}", format_rate(traffic.get().up_bps)))
                        .text_size(px(16.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .truncate(),
                ),
        )
        .child(mini_sparkline_canvas(history_memo))
        .into_element()
}

/// 轻量单通道原生 `Canvas` 迷你速率图：零 `Plot` 布局树与样条开销，滚动无掉帧。
fn mini_sparkline_canvas(history_memo: Memo<Vec<TrafficPoint>>) -> AnyElement {
    const H: f32 = 46.0;
    view()
        .w_full()
        .h(px(H))
        .overflow_hidden()
        .child(
            canvas(move || {
                let pts = history_memo.get();
                let w = ((window().width.0 - 24.0 - 10.0) * 0.5 - 28.0).max(96.0);
                let pad_y = 4.0_f32;
                let usable_h = H - pad_y * 2.0;
                let max_val = pts
                    .iter()
                    .fold(0.0_f64, |acc, p| acc.max(p.down_bps).max(p.up_bps));
                let scale_max = (max_val * 1.15).max(1024.0);

                let t = theme();
                let base_line = color(t.border.opacity(0.28_f32));
                let down = t.color("chart-download").unwrap_or(t.primary);
                let down_stroke = color(down);
                let down_fill = color(down.opacity(0.18_f32));
                let up_stroke = color(t.color("chart-upload").unwrap_or(t.accent_foreground));

                let mut p = Painter::new()
                    .begin_path()
                    .move_to(0.0_f32, H - 1.0)
                    .line_to(w, H - 1.0)
                    .line_width(1.0_f32)
                    .stroke_color(base_line)
                    .stroke();

                if pts.len() < 2 {
                    return p;
                }
                let step_x = w / (pts.len() - 1) as f32;
                let map_y = |v: f64| -> f32 {
                    let norm = (v / scale_max).clamp(0.0, 1.0) as f32;
                    pad_y + usable_h * (1.0 - norm)
                };

                p = p.begin_path().move_to(0.0_f32, H);
                for (i, pt) in pts.iter().enumerate() {
                    p = p.line_to(i as f32 * step_x, map_y(pt.down_bps));
                }
                p = p.line_to(w, H).close_path().fill_color(down_fill).fill();

                p = p.begin_path().move_to(0.0_f32, map_y(pts[0].down_bps));
                for (i, pt) in pts.iter().enumerate().skip(1) {
                    p = p.line_to(i as f32 * step_x, map_y(pt.down_bps));
                }
                p = p
                    .line_width(1.8_f32)
                    .line_cap(LineCap::Round)
                    .line_join(LineJoin::Round)
                    .stroke_color(down_stroke)
                    .stroke();

                if pts.iter().any(|pt| pt.up_bps > 0.0) {
                    p = p.begin_path().move_to(0.0_f32, map_y(pts[0].up_bps));
                    for (i, pt) in pts.iter().enumerate().skip(1) {
                        p = p.line_to(i as f32 * step_x, map_y(pt.up_bps));
                    }
                    p = p
                        .line_width(1.3_f32)
                        .line_cap(LineCap::Round)
                        .line_join(LineJoin::Round)
                        .stroke_color(up_stroke)
                        .stroke();
                }
                p
            })
            .w_full()
            .h(px(H)),
        )
        .into_element()
}

fn daily_usage_card(days_memo: Memo<Vec<DailyTotalRow>>) -> AnyElement {
    const BAR_H: f32 = 84.0;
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
                let p_h = ((proxied / max_total) as f32 * (BAR_H - 6.0)).clamp(0.0, BAR_H);
                let d_h = ((direct / max_total) as f32 * (BAR_H - 6.0)).clamp(0.0, BAR_H);
                (label, p_h, d_h)
            })
            .collect()
    };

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
                        .text_size(px(14.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(move || {
                        let sum: u64 = days_memo
                            .get()
                            .iter()
                            .map(|d| d.upload_bytes.saturating_add(d.download_bytes).max(0) as u64)
                            .sum();
                        t!("overview.analytics.daily_total", size = format_bytes(sum))
                    })
                    .text_size(px(12.0))
                    .text_color(move || theme().muted_foreground),
                ),
        )
        .child(
            view()
                .h(px(BAR_H + 22.0))
                .w_full()
                .flex_row()
                .items_end()
                .gap_2()
                .pt_1()
                .child(each(
                    normalized,
                    |(label, p_h, d_h)| format!("{label}:{:.1}:{:.1}", p_h, d_h),
                    |item, _| {
                        let (label, p_h, d_h) = item.get_untracked();
                        let vis = |v: f32| if v > 0.5 { v.max(4.0) } else { 0.0 };
                        let ph = vis(p_h);
                        let dh = vis(d_h);
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex_col()
                            .items_center()
                            .justify_end()
                            .gap_1()
                            .child(
                                view()
                                    .w(px(18.0))
                                    .h(px(BAR_H))
                                    .flex_col()
                                    .justify_end()
                                    .rounded(px(5.0))
                                    .bg(move || theme().muted.opacity(0.32_f32))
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
                                    .text_size(px(10.5))
                                    .text_color(move || theme().muted_foreground),
                            )
                    },
                )),
        )
        .into_element()
}
