//! 循径线性图标。SVG 是静态几何，颜色由原生 tint token 响应式提供。
use nsh_base::theme;
use nsh_core::prelude::*;
use nsh_icon_lucide::{Lucide, icon as lucide_icon};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Overview,
    Sidebar,
    Subscription,
    Core,
    Rules,
    Code,
    Sliders,
    File,
    Activity,
    Logs,
    Backup,
    Appearance,
    Play,
    Stop,
    Check,
    Shield,
    Refresh,
    Port,
    More,
    Arrow,
    Plus,
    Warning,
    Clock,
    Chevron,
    Sun,
    Moon,
    Sparkles,
    Search,
    Copy,
    Trash,
    Layers,
    Download,
    Close,
    Proxies,
    Connections,
    Info,
    ExternalLink,
}

impl Icon {
    /// 全部循径线性图标，供组件画廊验收展示。
    pub const ALL: &'static [(Icon, &'static str)] = &[
        (Icon::Overview, "Overview"),
        (Icon::Sidebar, "Sidebar"),
        (Icon::Subscription, "Subscription"),
        (Icon::Core, "Core"),
        (Icon::Rules, "Rules"),
        (Icon::Code, "Code"),
        (Icon::Sliders, "Sliders"),
        (Icon::File, "File"),
        (Icon::Activity, "Activity"),
        (Icon::Logs, "Logs"),
        (Icon::Backup, "Backup"),
        (Icon::Appearance, "Appearance"),
        (Icon::Play, "Play"),
        (Icon::Stop, "Stop"),
        (Icon::Check, "Check"),
        (Icon::Shield, "Shield"),
        (Icon::Refresh, "Refresh"),
        (Icon::Port, "Port"),
        (Icon::More, "More"),
        (Icon::Arrow, "Arrow"),
        (Icon::Plus, "Plus"),
        (Icon::Warning, "Warning"),
        (Icon::Clock, "Clock"),
        (Icon::Chevron, "Chevron"),
        (Icon::Sun, "Sun"),
        (Icon::Moon, "Moon"),
        (Icon::Sparkles, "Sparkles"),
        (Icon::Search, "Search"),
        (Icon::Copy, "Copy"),
        (Icon::Trash, "Trash"),
        (Icon::Layers, "Layers"),
        (Icon::Download, "Download"),
        (Icon::Close, "Close"),
        (Icon::Proxies, "Proxies"),
        (Icon::Connections, "Connections"),
        (Icon::Info, "Info"),
        (Icon::ExternalLink, "ExternalLink"),
    ];
}

#[derive(Clone, Copy, Default)]
pub enum Tone {
    #[default]
    Muted,
    Foreground,
    Primary,
    OnPrimary,
    Success,
    Warning,
    Danger,
}

fn glyph(icon: Icon) -> nsh_icon_lucide::Icon {
    match icon {
        Icon::Overview => Lucide::LayoutDashboard,
        Icon::Sidebar => Lucide::PanelLeft,
        Icon::Subscription => Lucide::Files,
        Icon::Core => Lucide::Cpu,
        Icon::Rules => Lucide::GitBranch,
        Icon::Code => Lucide::CodeXml,
        Icon::Sliders => Lucide::SlidersHorizontal,
        Icon::File => Lucide::FileText,
        Icon::Activity => Lucide::Activity,
        Icon::Logs => Lucide::List,
        Icon::Backup => Lucide::Archive,
        Icon::Appearance => Lucide::SunMoon,
        Icon::Play => Lucide::Play,
        Icon::Stop => Lucide::Square,
        Icon::Check => Lucide::Check,
        Icon::Shield => Lucide::ShieldCheck,
        Icon::Refresh => Lucide::RefreshCw,
        Icon::Port => Lucide::EthernetPort,
        Icon::More => Lucide::Ellipsis,
        Icon::Arrow => Lucide::ArrowRight,
        Icon::Plus => Lucide::Plus,
        Icon::Warning => Lucide::TriangleAlert,
        Icon::Clock => Lucide::Clock,
        Icon::Chevron => Lucide::ChevronDown,
        Icon::Sun => Lucide::Sun,
        Icon::Moon => Lucide::Moon,
        Icon::Sparkles => Lucide::Sparkles,
        Icon::Search => Lucide::Search,
        Icon::Copy => Lucide::Copy,
        Icon::Trash => Lucide::Trash,
        Icon::Layers => Lucide::Layers,
        Icon::Download => Lucide::Download,
        Icon::Close => Lucide::X,
        Icon::Proxies => Lucide::Globe,
        Icon::Connections => Lucide::ArrowUpRight,
        Icon::Info => Lucide::Info,
        Icon::ExternalLink => Lucide::ExternalLink,
    }
}

pub fn icon(kind: Icon, tone: Tone) -> AnyElement {
    icon_sized(kind, tone, 18.0)
}

/// 按组件档位（sm 14 / md 16 / lg 18 pt）绘制线性图标。
pub fn icon_sized(kind: Icon, tone: Tone, size: f32) -> AnyElement {
    lucide_icon(glyph(kind))
        .size(px(size))
        .flex_none()
        .accessibility_elements_hidden(true)
        .text_color(move || {
            let t = theme();
            match tone {
                Tone::Muted => t.muted_foreground,
                Tone::Foreground => t.foreground,
                Tone::Primary => t.primary,
                Tone::OnPrimary => t.primary_foreground,
                Tone::Success => t.color("success").unwrap_or(t.primary),
                Tone::Warning => t.color("warning").unwrap_or(t.foreground),
                Tone::Danger => t.destructive,
            }
        })
        .into_element()
}

/// 状态含义改变时的一次性图形交换；不是持续装饰动画。
pub fn status_icon(kind: Icon, tone: Tone) -> AnyElement {
    let reduced = super::prefs::prefs().reduced;
    when(
        move || !reduced.get(),
        move || {
            let reveal = motion().entering(
                MotionSpec::new(
                    KeyframeTiming::new(super::motion::BASE_MS).easing(Easing::EaseOut),
                )
                .track(
                    MotionChannel::Opacity,
                    [Keyframe::new(0.0), Keyframe::new(1.0)],
                )
                .track(
                    MotionChannel::ScaleX,
                    [Keyframe::new(0.9), Keyframe::new(1.0)],
                )
                .track(
                    MotionChannel::ScaleY,
                    [Keyframe::new(0.9), Keyframe::new(1.0)],
                ),
            );
            view().bind_motion(&reveal).child(icon(kind, tone))
        },
    )
    .otherwise(move || icon(kind, tone))
    .into_element()
}
