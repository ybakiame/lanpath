//! 移动端动效 token、矢量图标徽章、品牌标识与概览 WGSL 氛围光效。

use std::sync::OnceLock;

use nsh_base::theme;
use nsh_core::element::{AdaptiveColor, ImageSrc};
use nsh_core::prelude::*;
use nsh_core::shader::Shader;
use nsh_icon_lucide::{Icon, Lucide};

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

/// 渲染随主题着色的 Lucide 图标。
pub fn vector_icon(
    glyph: Icon,
    size: f32,
    tint: impl Fn() -> AdaptiveColor + 'static,
) -> AnyElement {
    nsh_icon_lucide::icon(glyph)
        .size(px(size))
        .text_color(tint)
        .into_element()
}

/// 渲染带柔和主色底衬的图标徽章（`circular = true` 用于设置分组行，`false` 用于覆写分类大卡）。
pub fn icon_badge(glyph: Icon, circular: bool) -> AnyElement {
    let box_size = if circular { 40.0 } else { 44.0 };
    let mut container = view()
        .size(px(box_size))
        .flex_none()
        .items_center()
        .justify_center()
        .bg(move || theme().primary.opacity(0.14_f32))
        .child(vector_icon(glyph, 20.0, move || theme().primary));
    container = if circular {
        container.rounded_full()
    } else {
        container.rounded(px(13.0))
    };
    container.into_element()
}

/// Lanpath 官方品牌几何标志（复用 `assets/brand/lanpath.svg` 路径）。
pub fn brand_logo_badge(size: f32) -> AnyElement {
    let src = ImageSrc::svg_markup(include_str!("../../../assets/brand/lanpath.svg"));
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

// ── Lucide 图标 ──
pub const ICON_CHEVRON_LEFT: Icon = Lucide::ChevronLeft;
pub const ICON_CLOSE: Icon = Lucide::X;
pub const ICON_SEARCH: Icon = Lucide::Search;
pub const ICON_TRASH: Icon = Lucide::Trash;
pub const ICON_SORT: Icon = Lucide::ArrowDownWideNarrow;
pub const ICON_REFRESH: Icon = Lucide::RefreshCw;
pub const ICON_BOLT: Icon = Lucide::Zap;
pub const ICON_PAUSE: Icon = Lucide::Pause;
pub const ICON_POWER: Icon = Lucide::Power;
pub const ICON_SHARE: Icon = Lucide::Share2;
pub const ICON_SWAP: Icon = Lucide::ArrowDownUp;
pub const ICON_SPARK: Icon = Lucide::Sparkles;
pub const ICON_PLAY: Icon = Lucide::Play;
pub const ICON_STOP: Icon = Lucide::Square;
pub const ICON_SIGNAL: Icon = Lucide::Signal;
pub const ICON_GLOBE: Icon = Lucide::Globe;
pub const ICON_ARROWS: Icon = Lucide::ArrowLeftRight;
pub const ICON_MAP: Icon = Lucide::Map;
pub const ICON_FILE_TEXT: Icon = Lucide::FileText;
pub const ICON_DATABASE: Icon = Lucide::Database;
pub const ICON_PALETTE: Icon = Lucide::Palette;
pub const ICON_ARCHIVE: Icon = Lucide::Archive;
pub const ICON_ACTIVITY: Icon = Lucide::Activity;
pub const ICON_APPS: Icon = Lucide::LayoutGrid;
pub const ICON_RULES: Icon = Lucide::GitBranch;
pub const ICON_SHIELD: Icon = Lucide::Shield;
pub const ICON_SHIELD_ALERT: Icon = Lucide::ShieldAlert;
pub const ICON_INFO: Icon = Lucide::Info;
pub const ICON_EXTERNAL_LINK: Icon = Lucide::ExternalLink;
pub const ICON_COPY: Icon = Lucide::Copy;
pub const ICON_CHECK_CIRCLE: Icon = Lucide::CircleCheck;
pub const ICON_CODE: Icon = Lucide::CodeXml;
pub const ICON_MORE_HORIZONTAL: Icon = Lucide::Ellipsis;
