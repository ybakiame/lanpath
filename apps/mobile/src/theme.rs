//! 移动端 OKLCH 主题与外观偏好（与桌面端 `lanpath` / `ocean` / `teal` 保持品牌一致）。

use std::path::Path;

use lanpath_client::settings;
use nsh_core::Hsla;
use nsh_core::element::{AdaptiveColor, Appearance, Tokens, set_color_scheme, set_tokens};
use nsh_core::i18n::set_locale;
use nsh_core::platform::Locale;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeId {
    Lanpath,
    Ocean,
    Teal,
}

impl ThemeId {
    pub const ALL: [ThemeId; 3] = [ThemeId::Lanpath, ThemeId::Ocean, ThemeId::Teal];

    pub fn id_name(self) -> &'static str {
        match self {
            ThemeId::Lanpath => "lanpath",
            ThemeId::Ocean => "ocean",
            ThemeId::Teal => "teal",
        }
    }

    pub fn from_id_name(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ocean" => ThemeId::Ocean,
            "teal" => ThemeId::Teal,
            _ => ThemeId::Lanpath,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppearanceMode {
    System,
    Light,
    Dark,
}

impl AppearanceMode {
    pub fn id_name(self) -> &'static str {
        match self {
            AppearanceMode::System => "system",
            AppearanceMode::Light => "light",
            AppearanceMode::Dark => "dark",
        }
    }

    pub fn from_id_name(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "light" => AppearanceMode::Light,
            "dark" => AppearanceMode::Dark,
            _ => AppearanceMode::System,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppLanguage {
    ZhCn,
    En,
}

impl AppLanguage {
    pub fn id_name(self) -> &'static str {
        match self {
            AppLanguage::ZhCn => "zh-CN",
            AppLanguage::En => "en",
        }
    }

    pub fn from_id_name(raw: &str) -> Self {
        if raw.trim().to_ascii_lowercase().starts_with("en") {
            AppLanguage::En
        } else {
            AppLanguage::ZhCn
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiPrefs {
    pub theme: ThemeId,
    pub mode: AppearanceMode,
    pub language: AppLanguage,
}

impl Default for UiPrefs {
    fn default() -> Self {
        Self {
            theme: ThemeId::Lanpath,
            mode: AppearanceMode::System,
            language: AppLanguage::ZhCn,
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct StoredUiSection {
    #[serde(default)]
    theme: Option<String>,
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    language: Option<String>,
}

pub fn load_prefs(root: &Path) -> UiPrefs {
    let section = settings::load_app_section::<StoredUiSection>(root, "ui")
        .ok()
        .flatten()
        .unwrap_or_default();
    UiPrefs {
        theme: section
            .theme
            .as_deref()
            .map(ThemeId::from_id_name)
            .unwrap_or(ThemeId::Lanpath),
        mode: section
            .mode
            .as_deref()
            .map(AppearanceMode::from_id_name)
            .unwrap_or(AppearanceMode::System),
        language: section
            .language
            .as_deref()
            .map(AppLanguage::from_id_name)
            .unwrap_or(AppLanguage::ZhCn),
    }
}

pub fn save_prefs(root: &Path, prefs: &UiPrefs) {
    let section = StoredUiSection {
        theme: Some(prefs.theme.id_name().to_owned()),
        mode: Some(prefs.mode.id_name().to_owned()),
        language: Some(prefs.language.id_name().to_owned()),
    };
    let _ = settings::persist_app_section(&settings::app_settings_path(root), "ui", &section);
}

pub fn apply_prefs(prefs: &UiPrefs) {
    set_tokens(theme_tokens(prefs.theme));
    set_color_scheme(match prefs.mode {
        AppearanceMode::System => Appearance::System,
        AppearanceMode::Light => Appearance::Light,
        AppearanceMode::Dark => Appearance::Dark,
    });
    let locale = Locale::parse(prefs.language.id_name()).unwrap_or(Locale::EN_US);
    set_locale(Some(locale));
}

fn hex(v: u32) -> Hsla {
    nsh_core::color::rgb(v).into()
}

struct Spec {
    bg: Hsla,
    card: Hsla,
    popover: Hsla,
    fg: Hsla,
    muted: Hsla,
    muted_fg: Hsla,
    border: Hsla,
    input: Hsla,
    primary: Hsla,
    primary_fg: Hsla,
    secondary: Hsla,
    secondary_fg: Hsla,
    accent: Hsla,
    accent_fg: Hsla,
    destructive: Hsla,
    destructive_fg: Hsla,
    success: Hsla,
    success_fg: Hsla,
    warning: Hsla,
    warning_fg: Hsla,
}

fn spec(id: ThemeId, dark: bool) -> Spec {
    let (destructive, destructive_fg, success, success_fg, warning, warning_fg) = if dark {
        (
            hex(0xe56b6f),
            hex(0x1f0a0b),
            hex(0x4ade80),
            hex(0x062413),
            hex(0xfbbf24),
            hex(0x241905),
        )
    } else {
        (
            hex(0xc9353f),
            hex(0xffffff),
            hex(0x15803d),
            hex(0xffffff),
            hex(0xb45309),
            hex(0xffffff),
        )
    };
    match (id, dark) {
        (ThemeId::Lanpath, false) => Spec {
            bg: hex(0xf4f5fb),
            card: hex(0xfffffe),
            popover: hex(0xfffffe),
            fg: hex(0x232946),
            muted: hex(0xe9ecf7),
            muted_fg: hex(0x4a5275),
            border: hex(0xd0d5ea),
            input: hex(0x6a73a0),
            primary: hex(0x292d63),
            primary_fg: hex(0xfffffe),
            secondary: hex(0xe6e9f8),
            secondary_fg: hex(0x232946),
            accent: hex(0xdfe4fa),
            accent_fg: hex(0x292d63),
            destructive,
            destructive_fg,
            success,
            success_fg,
            warning,
            warning_fg,
        },
        (ThemeId::Lanpath, true) => Spec {
            bg: hex(0x1b2038),
            card: hex(0x252b4a),
            popover: hex(0x2e355c),
            fg: hex(0xfffffe),
            muted: hex(0x2b3254),
            muted_fg: hex(0xb8c1ec),
            border: hex(0x3f4875),
            input: hex(0x8b95c9),
            primary: hex(0xa8b4f4),
            primary_fg: hex(0x171c38),
            secondary: hex(0x313961),
            secondary_fg: hex(0xe4e8fc),
            accent: hex(0x364070),
            accent_fg: hex(0xdce2ff),
            destructive,
            destructive_fg,
            success,
            success_fg,
            warning,
            warning_fg,
        },
        (ThemeId::Ocean, false) => Spec {
            bg: hex(0xf4f6f8),
            card: hex(0xffffff),
            popover: hex(0xffffff),
            fg: hex(0x202936),
            muted: hex(0xe9eef4),
            muted_fg: hex(0x566579),
            border: hex(0xd2dae3),
            input: hex(0x7b899b),
            primary: hex(0x245db5),
            primary_fg: hex(0xffffff),
            secondary: hex(0xe7eef8),
            secondary_fg: hex(0x203a60),
            accent: hex(0xe3edfc),
            accent_fg: hex(0x204f91),
            destructive,
            destructive_fg,
            success,
            success_fg,
            warning,
            warning_fg,
        },
        (ThemeId::Ocean, true) => Spec {
            bg: hex(0x15191e),
            card: hex(0x1c2229),
            popover: hex(0x242c35),
            fg: hex(0xe7edf5),
            muted: hex(0x222a33),
            muted_fg: hex(0xa0adbc),
            border: hex(0x35414e),
            input: hex(0x718197),
            primary: hex(0xa9ccff),
            primary_fg: hex(0x132742),
            secondary: hex(0x24303e),
            secondary_fg: hex(0xdce8f8),
            accent: hex(0x2b3d54),
            accent_fg: hex(0xc3dcff),
            destructive,
            destructive_fg,
            success,
            success_fg,
            warning,
            warning_fg,
        },
        (ThemeId::Teal, false) => Spec {
            bg: hex(0xf3f8f8),
            card: hex(0xffffff),
            popover: hex(0xffffff),
            fg: hex(0x162b2b),
            muted: hex(0xe5f0ef),
            muted_fg: hex(0x456161),
            border: hex(0xc7dedc),
            input: hex(0x5a8582),
            primary: hex(0x0f766e),
            primary_fg: hex(0xffffff),
            secondary: hex(0xe1f2f0),
            secondary_fg: hex(0x124743),
            accent: hex(0xd6f0ec),
            accent_fg: hex(0x0b524c),
            destructive,
            destructive_fg,
            success,
            success_fg,
            warning,
            warning_fg,
        },
        (ThemeId::Teal, true) => Spec {
            bg: hex(0x10191a),
            card: hex(0x162324),
            popover: hex(0x1d2e30),
            fg: hex(0xe6f2f2),
            muted: hex(0x1b2c2d),
            muted_fg: hex(0x94b3b3),
            border: hex(0x2a4244),
            input: hex(0x5a8e8d),
            primary: hex(0x0f766e),
            primary_fg: hex(0xffffff),
            secondary: hex(0x193234),
            secondary_fg: hex(0xd2f0ed),
            accent: hex(0x173b3a),
            accent_fg: hex(0x99ebe1),
            destructive,
            destructive_fg,
            success,
            success_fg,
            warning,
            warning_fg,
        },
    }
}

pub fn theme_tokens(id: ThemeId) -> Tokens {
    let l = spec(id, false);
    let d = spec(id, true);
    let mut tokens = nsh_base::Theme::default().into_tokens();
    let mut put = |k: &str, light: Hsla, dark: Hsla| {
        tokens.set_color(k, AdaptiveColor { light, dark });
    };
    put("background", l.bg, d.bg);
    put("card", l.card, d.card);
    put("card-foreground", l.fg, d.fg);
    put("popover", l.popover, d.popover);
    put("popover-foreground", l.fg, d.fg);
    put("foreground", l.fg, d.fg);
    put("muted", l.muted, d.muted);
    put("muted-foreground", l.muted_fg, d.muted_fg);
    put("border", l.border, d.border);
    put("input", l.input, d.input);
    put("ring", l.primary, d.primary);
    put("primary", l.primary, d.primary);
    put("primary-foreground", l.primary_fg, d.primary_fg);
    put("secondary", l.secondary, d.secondary);
    put("secondary-foreground", l.secondary_fg, d.secondary_fg);
    put("accent", l.accent, d.accent);
    put("accent-foreground", l.accent_fg, d.accent_fg);
    put("destructive", l.destructive, d.destructive);
    put("destructive-foreground", l.destructive_fg, d.destructive_fg);
    put("success", l.success, d.success);
    put("success-foreground", l.success_fg, d.success_fg);
    put("warning", l.warning, d.warning);
    put("warning-foreground", l.warning_fg, d.warning_fg);
    tokens
}
