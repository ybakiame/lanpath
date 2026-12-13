//! 概览页视觉增强组件：原生 WGSL `Shader` 动态氛围背景与原生 `Canvas` 代理/直连比例环形图。
//!
//! - `Shader` 严格受 `shaders_available()` 与减少动效/后台窗口暂停控制，headless 与
//!   软件渲染环境自动安全降级；
//! - `Canvas` 环形图完全使用主题语义色，高 DPI 下矢量清晰。

use std::sync::OnceLock;

use nsh_base::theme;
use nsh_core::prelude::*;
use nsh_core::shader::Shader;

use lanpath_client::stats::TodaySummary;
use nsh_core::canvas::{LineCap, LineJoin};

use crate::app_state::TrafficPoint;
use crate::ui;

/// 概览主卡微光流动氛围着色器（48 字节 16 字节对齐 Uniforms）。
const HERO_AURA_WGSL: &str = include_str!("../../../../assets/shaders/overview.wgsl");

static HERO_AURA_SHADER: OnceLock<Option<Shader>> = OnceLock::new();

fn compiled_hero_aura() -> Option<Shader> {
    HERO_AURA_SHADER
        .get_or_init(|| match Shader::compile(HERO_AURA_WGSL) {
            Ok(compiled) => Some(compiled),
            Err(error) => {
                tracing::warn!(
                    target: "lanpath::overview_visuals",
                    %error,
                    "概览氛围着色器编译失败，已降级为静态卡片表面"
                );
                None
            }
        })
        .clone()
}

/// 挂载在概览 Hero 卡片底层的 WGSL 动态氛围光效；不可用时退化为空层。
pub(super) fn hero_aura_shader(running: impl Fn() -> bool + Copy + 'static) -> AnyElement {
    if !shaders_available() {
        return view().into_element();
    }
    let Some(program) = compiled_hero_aura() else {
        return view().into_element();
    };
    let prefs = ui::prefs::prefs();
    shader()
        .test_id("overview-hero-shader")
        .source(program)
        .uniform("primary", move || color(theme().primary))
        .uniform("accent", move || {
            color(
                theme()
                    .color("path-line")
                    .unwrap_or(theme().accent_foreground),
            )
        })
        .uniform("params", move || {
            [
                if running() { 1.0 } else { 0.0 },
                prefs.style.get().background_index(),
                if prefs.reduced.get() { 0.0 } else { 1.0 },
                0.0,
            ]
        })
        .paused(move || {
            prefs.style.get() == nsh_ui_palette::Style::Minimal
                || prefs.reduced.get()
                || !ui::motion::window_active()
        })
        .absolute()
        .inset(px(0.0))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .into_element()
}

/// 轻量单通道原生 `Canvas` 实时流量折线面积图：
/// 避免 `Plot` 多层布局与三次样条重算带来的掉帧，响应窗口宽度变化并在单次绘制内完成。
pub(super) fn realtime_traffic_canvas(history: Memo<Vec<TrafficPoint>>, height: f32) -> AnyElement {
    view()
        .w_full()
        .h(px(height))
        .overflow_hidden()
        .child(
            canvas(move || {
                let pts = history.get();
                let win_w = window().width.0;
                let w = if win_w < 1040.0 {
                    (win_w - 300.0).max(240.0)
                } else {
                    ((win_w - 340.0) * 0.5).max(240.0)
                };
                let h = height;
                let pad_y = 6.0_f32;
                let usable_h = (h - pad_y * 2.0).max(12.0);
                let max_val = pts
                    .iter()
                    .fold(0.0_f64, |acc, p| acc.max(p.down_bps).max(p.up_bps));
                let scale_max = (max_val * 1.15).max(1024.0);

                let t = theme();
                let grid_c = color(t.border.opacity(0.35_f32));
                let down = t.color("chart-download").unwrap_or(t.primary);
                let down_stroke = color(down);
                let down_fill = color(down.opacity(0.16_f32));
                let up_base = t.color("chart-upload").unwrap_or(t.accent_foreground);
                let up_stroke = color(up_base);
                let up_fill = color(up_base.opacity(0.12_f32));

                let mut p = Painter::new();
                for frac in [0.25_f32, 0.5_f32, 0.75_f32] {
                    let y = pad_y + usable_h * frac;
                    p = p
                        .begin_path()
                        .move_to(0.0_f32, y)
                        .line_to(w, y)
                        .line_width(1.0_f32)
                        .stroke_color(grid_c)
                        .stroke();
                }

                if pts.len() < 2 {
                    return p;
                }
                let step_x = w / (pts.len() - 1) as f32;
                let map_y = |v: f64| -> f32 {
                    let norm = (v / scale_max).clamp(0.0, 1.0) as f32;
                    pad_y + usable_h * (1.0 - norm)
                };

                // Download area + stroke
                p = p.begin_path().move_to(0.0_f32, h);
                for (i, pt) in pts.iter().enumerate() {
                    p = p.line_to(i as f32 * step_x, map_y(pt.down_bps));
                }
                p = p.line_to(w, h).close_path().fill_color(down_fill).fill();

                p = p.begin_path().move_to(0.0_f32, map_y(pts[0].down_bps));
                for (i, pt) in pts.iter().enumerate().skip(1) {
                    p = p.line_to(i as f32 * step_x, map_y(pt.down_bps));
                }
                p = p
                    .line_width(2.0_f32)
                    .line_cap(LineCap::Round)
                    .line_join(LineJoin::Round)
                    .stroke_color(down_stroke)
                    .stroke();

                // Upload area + stroke
                p = p.begin_path().move_to(0.0_f32, h);
                for (i, pt) in pts.iter().enumerate() {
                    p = p.line_to(i as f32 * step_x, map_y(pt.up_bps));
                }
                p = p.line_to(w, h).close_path().fill_color(up_fill).fill();

                p = p.begin_path().move_to(0.0_f32, map_y(pts[0].up_bps));
                for (i, pt) in pts.iter().enumerate().skip(1) {
                    p = p.line_to(i as f32 * step_x, map_y(pt.up_bps));
                }
                p.line_width(1.6_f32)
                    .line_cap(LineCap::Round)
                    .line_join(LineJoin::Round)
                    .stroke_color(up_stroke)
                    .stroke()
            })
            .w_full()
            .h(px(height)),
        )
        .into_element()
}

/// 原生 `Canvas` 代理 vs 直连比例环形仪表，居中显示代理占比（仅在 `today` 变化时重绘）。
pub(super) fn proxy_ratio_canvas(today_memo: Memo<TodaySummary>) -> AnyElement {
    const SIZE: f32 = 132.0;
    const CENTER: f32 = SIZE / 2.0;
    const RADIUS: f32 = 48.0;
    const STROKE: f32 = 12.0;

    view()
        .test_id("overview-ratio-canvas")
        .relative()
        .size(px(SIZE))
        .flex_none()
        .child(
            canvas(move || {
                let today = today_memo.get();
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
                        let today = today_memo.get();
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
                    .text_size(px(20.0))
                    .font_weight(FontWeight::BOLD),
                )
                .child(
                    text(|| t!("overview.analytics.proxied_short"))
                        .text_size(px(11.0))
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hero_aura_wgsl_compiles_and_validates() {
        let compiled = Shader::compile(HERO_AURA_WGSL).expect("WGSL hero aura shader must compile");
        assert!(compiled.animated());
    }
}
