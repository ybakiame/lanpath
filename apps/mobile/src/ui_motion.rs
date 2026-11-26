//! 移动端动效 token、矢量图标徽章、品牌标识与概览 WGSL 氛围光效。

use std::sync::OnceLock;

use nsh_base::theme;
use nsh_core::element::{AdaptiveColor, ImageSrc};
use nsh_core::prelude::*;
use nsh_core::shader::Shader;

/// 颜色/按压底色反馈时长（ms）。
pub const INSTANT_MS: f32 = 120.0;
/// 按钮、开关与导航切换时长（ms）。
pub const FAST_MS: f32 = 180.0;
/// 弹窗入场与过渡时长（ms）。
pub const BASE_MS: f32 = 240.0;

/// 按钮按压缩放比例。
pub const PRESS_SCALE: f32 = 0.97;
/// 紧凑导航/图标按压缩放比例。
pub const PRESS_SCALE_COMPACT: f32 = 0.95;

/// 按系统「减少动效」偏好解析最终过渡时长。
pub fn duration(ms: f32) -> f32 {
    if reduce_motion() { 0.0 } else { ms }
}

/// 将当前外观下的语义色解析为 `#RRGGBB`，供 Canvas-backed `svg(...)` 响应式着色。
fn resolved_hex(c: AdaptiveColor) -> String {
    let rgba: Rgba = color(c).into();
    let r = (rgba.r.clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (rgba.g.clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (rgba.b.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// 渲染统一描边矢量 SVG 图标（24x24 viewBox，响应式跟随主题与深浅模式着色）。
pub fn vector_icon(
    paths: &'static str,
    size: f32,
    tint: impl Fn() -> AdaptiveColor + 'static,
) -> AnyElement {
    svg(move || {
        let stroke = resolved_hex(tint());
        ImageSrc::svg_markup(&format!(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='{stroke}' stroke-width='1.9' stroke-linecap='round' stroke-linejoin='round'>{paths}</svg>"
        ))
    })
    .size(px(size))
    .flex_none()
    .accessibility_elements_hidden(true)
    .into_element()
}

/// 渲染带柔和主色底衬的图标徽章（`circular = true` 用于设置分组行，`false` 用于覆写分类大卡）。
pub fn icon_badge(paths: &'static str, circular: bool) -> AnyElement {
    let box_size = if circular { 40.0 } else { 44.0 };
    let mut container = view()
        .size(px(box_size))
        .flex_none()
        .items_center()
        .justify_center()
        .bg(move || theme().primary.opacity(0.14_f32))
        .child(vector_icon(paths, 20.0, move || theme().primary));
    container = if circular {
        container.rounded_full()
    } else {
        container.rounded(px(13.0))
    };
    container.into_element()
}

/// Lanpath 官方品牌几何标志（复用 `assets/brand/lanpath.svg` 路径）。
pub fn brand_logo_badge(size: f32) -> AnyElement {
    let src = ImageSrc::svg_markup(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 512 512'>\
         <rect width='512' height='512' rx='124' fill='#292D63'/>\
         <g fill='none' stroke='#FFFFFF' stroke-width='46' stroke-linecap='round' stroke-linejoin='round'>\
           <path d='M160 136v188q0 28 28 28h164'/>\
           <path d='M272 136v80q0 24 24 24h56'/>\
         </g>\
        </svg>",
    );
    svg(src)
        .size(px(size))
        .flex_none()
        .accessibility_elements_hidden(true)
        .into_element()
}

/// 概览主卡微光流动氛围着色器（与桌面端同源，静态与减少动效下自动暂停）。
const HERO_AURA_WGSL: &str = r#"
struct Uniforms {
    primary: vec4f,
    accent: vec4f,
    params: vec4f,
}

fn shade(uv: vec2f) -> vec4f {
    let running = uniforms.params.x;
    let t = nsh.time * (0.20 + running * 0.38);
    let p1 = vec2f(0.18 + 0.08 * sin(t * 0.8), 0.20 + 0.09 * cos(t * 0.6));
    let p2 = vec2f(0.84 + 0.07 * cos(t * 0.55), 0.78 + 0.08 * sin(t * 0.72));
    let d1 = length((uv - p1) * vec2f(1.3, 1.0));
    let d2 = length((uv - p2) * vec2f(1.2, 1.0));
    let g1 = exp(-d1 * d1 * 3.8);
    let g2 = exp(-d2 * d2 * 3.4);
    let strength = 0.08 + running * 0.12;
    let col = uniforms.primary.rgb * g1 + uniforms.accent.rgb * g2;
    let alpha = clamp((g1 * 0.65 + g2 * 0.48) * strength, 0.0, 0.24);
    return vec4f(col, alpha);
}
"#;

static HERO_AURA_SHADER: OnceLock<Option<Shader>> = OnceLock::new();

fn compiled_hero_aura() -> Option<Shader> {
    HERO_AURA_SHADER
        .get_or_init(|| Shader::compile(HERO_AURA_WGSL).ok())
        .clone()
}

/// 挂载在概览主卡底层的静态氛围光效（移动端保持暂停态避免持续 120fps 着色器与滚动抢占 GPU）。
pub fn hero_aura_shader(running: impl Fn() -> bool + Copy + 'static) -> AnyElement {
    let Some(program) = compiled_hero_aura() else {
        return view().into_element();
    };
    if !shaders_available() {
        return view().into_element();
    }
    shader()
        .source(program)
        .uniform("primary", move || color(theme().primary))
        .uniform("accent", move || {
            color(
                theme()
                    .color("success")
                    .unwrap_or(theme().accent_foreground),
            )
        })
        .uniform("params", move || {
            [if running() { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0]
        })
        .paused(|| true)
        .absolute()
        .inset(px(0.0))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .into_element()
}

// ── 矢量图标路径常量（统一 1.9px 圆角描边风格） ──
pub const ICON_CHEVRON_LEFT: &str = "<path d='M15 18l-6-6 6-6'/>";
pub const ICON_CLOSE: &str = "<path d='M18 6L6 18M6 6l12 12'/>";
pub const ICON_SEARCH: &str = "<circle cx='11' cy='11' r='7'/><path d='M21 21l-4.35-4.35'/>";
pub const ICON_TRASH: &str = "<polyline points='3 6 5 6 21 6'/><path d='M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6M10 11v6M14 11v6M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2'/>";
pub const ICON_SORT: &str = "<path d='M3 6h14M3 12h10M3 18h6M17 10v10M14 17l3 3 3-3'/>";
pub const ICON_REFRESH: &str =
    "<path d='M21 12a9 9 0 1 1-2.64-6.36'/><polyline points='21 3 21 9 15 9'/>";
pub const ICON_BOLT: &str = "<polygon points='13 2 3 14 12 14 11 22 21 10 12 10 13 2'/>";
pub const ICON_PAUSE: &str = "<rect x='6' y='5' width='4' height='14' rx='1'/><rect x='14' y='5' width='4' height='14' rx='1'/>";
pub const ICON_POWER: &str = "<path d='M12 2v10M18.36 6.64a9 9 0 1 1-12.73 0'/>";
pub const ICON_SHARE: &str =
    "<path d='M12 3v12M8 7l4-4 4 4M4 15v4a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-4'/>";
pub const ICON_SWAP: &str = "<path d='M7 16V4M7 4L3 8M7 4l4 4M17 8v12M17 20l4-4M17 20l-4-4'/>";
pub const ICON_SPARK: &str =
    "<path d='M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9L12 3z'/>";
pub const ICON_PLAY: &str = "<polygon points='6 4 20 12 6 20 6 4'/>";
pub const ICON_STOP: &str = "<rect x='6' y='6' width='12' height='12' rx='2.5'/>";
pub const ICON_SIGNAL: &str = "<path d='M4 20v-4M9 20v-8M14 20v-12M19 20V4'/>";
pub const ICON_GLOBE: &str = "<circle cx='12' cy='12' r='9'/><path d='M3.6 9h16.8M3.6 15h16.8M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18'/>";
pub const ICON_ARROWS: &str = "<path d='M7 10l-4-4 4-4M3 6h14M17 14l4 4-4 4M21 18H7'/>";
pub const ICON_MAP: &str =
    "<polygon points='3 6 9 3 15 6 21 3 21 18 15 21 9 18 3 21 3 6'/><path d='M9 3v15M15 6v15'/>";
pub const ICON_FILE_TEXT: &str = "<path d='M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z'/><path d='M14 2v6h6M8 13h8M8 17h6'/>";
pub const ICON_DATABASE: &str = "<ellipse cx='12' cy='5' rx='8' ry='3'/><path d='M4 5v14c0 1.66 3.58 3 8 3s8-1.34 8-3V5M4 12c0 1.66 3.58 3 8 3s8-1.34 8-3'/>";
pub const ICON_PALETTE: &str = "<circle cx='12' cy='12' r='9'/><circle cx='8.5' cy='10.5' r='1'/><circle cx='12' cy='7.5' r='1'/><circle cx='15.5' cy='10.5' r='1'/><path d='M15.5 15.5a2 2 0 0 1-2 2H12'/>";
pub const ICON_ARCHIVE: &str = "<rect x='3' y='4' width='18' height='4' rx='1'/><path d='M5 8v10a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8M10 12h4'/>";
pub const ICON_ACTIVITY: &str = "<polyline points='22 12 18 12 15 21 9 3 6 12 2 12'/>";
pub const ICON_APPS: &str = "<rect x='3' y='3' width='7' height='7' rx='1.5'/><rect x='14' y='3' width='7' height='7' rx='1.5'/><rect x='3' y='14' width='7' height='7' rx='1.5'/><rect x='14' y='14' width='7' height='7' rx='1.5'/>";
pub const ICON_RULES: &str = "<circle cx='6' cy='6' r='2.5'/><circle cx='18' cy='18' r='2.5'/><path d='M8.5 6h5a3 3 0 0 1 3 3v6.5'/>";
pub const ICON_SHIELD: &str = "<path d='M12 3l7 3v6c0 4.5-3 7.8-7 9-4-1.2-7-4.5-7-9V6l7-3z'/>";
pub const ICON_SHIELD_ALERT: &str = "<path d='M12 3l7 3v6c0 4.5-3 7.8-7 9-4-1.2-7-4.5-7-9V6l7-3z'/><line x1='12' y1='8' x2='12' y2='12'/><line x1='12' y1='16' x2='12.01' y2='16'/>";
pub const ICON_INFO: &str = "<circle cx='12' cy='12' r='9'/><line x1='12' y1='16' x2='12' y2='12'/><line x1='12' y1='8' x2='12.01' y2='8'/>";
pub const ICON_EXTERNAL_LINK: &str = "<path d='M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6'/><polyline points='15 3 21 3 21 9'/><line x1='10' y1='14' x2='21' y2='3'/>";
pub const ICON_COPY: &str = "<rect x='9' y='9' width='13' height='13' rx='2'/><path d='M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1'/>";
pub const ICON_CHECK_CIRCLE: &str = "<circle cx='12' cy='12' r='9'/><path d='M9 12l2 2 4-4'/>";
pub const ICON_CODE: &str =
    "<polyline points='8 6 2 12 8 18'/><polyline points='16 6 22 12 16 18'/>";
pub const ICON_MORE_HORIZONTAL: &str = "<circle cx='5' cy='12' r='1.3'/><circle cx='12' cy='12' r='1.3'/><circle cx='19' cy='12' r='1.3'/>";
