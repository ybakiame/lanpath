//! 移动端 OKLCH 主题与外观偏好（与桌面端 `lanpath` / `ocean` / `teal` 保持品牌一致）。

use std::path::Path;

use lanpath_client::settings;
use lanpath_common::LanpathResult;
use nsh_core::Hsla;
use nsh_core::element::{AdaptiveColor, Appearance, Tokens, set_color_scheme, set_tokens};
use nsh_core::i18n::set_locale;
use nsh_core::platform::Locale;
use serde::{Deserialize, Serialize};

pub use nsh_ui_palette::{Style, ThemeId};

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
    pub style: Style,
    pub theme: Option<ThemeId>,
    pub custom_theme: String,
    pub mode: AppearanceMode,
    pub language: AppLanguage,
}

impl Default for UiPrefs {
    fn default() -> Self {
        Self {
            style: Style::default(),
            theme: None,
            custom_theme: String::new(),
            mode: AppearanceMode::System,
            language: AppLanguage::ZhCn,
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct StoredUiSection {
    style: Option<String>,
    #[serde(default)]
    theme: Option<String>,
    custom_theme: Option<String>,
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    language: Option<String>,
    #[serde(flatten)]
    extra: std::collections::BTreeMap<String, serde_json::Value>,
}

pub fn load_prefs(root: &Path) -> UiPrefs {
    let section = settings::load_app_section::<StoredUiSection>(root, "ui")
        .ok()
        .flatten()
        .unwrap_or_default();
    UiPrefs {
        custom_theme: section.custom_theme.unwrap_or_default(),
        style: Style::from_id_name(section.style.as_deref().unwrap_or_default()),
        theme: section
            .theme
            .map(|v| v.trim().to_ascii_lowercase())
            .filter(|v| v != "auto")
            .map(|v| ThemeId::from_id_name(&v)),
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

pub fn save_prefs(root: &Path, prefs: &UiPrefs) -> LanpathResult<()> {
    let mut section =
        settings::load_app_section::<StoredUiSection>(root, "ui")?.unwrap_or_default();
    section.style = Some(prefs.style.id_name().to_owned());
    section.theme = Some(prefs.theme.map_or("auto", ThemeId::id_name).to_owned());
    section.custom_theme = (!prefs.custom_theme.is_empty()).then(|| prefs.custom_theme.clone());
    section.mode = Some(prefs.mode.id_name().to_owned());
    section.language = Some(prefs.language.id_name().to_owned());
    settings::persist_app_section(root, "ui", &section)
}

pub fn apply_prefs(prefs: &UiPrefs) {
    set_tokens(seeded_tokens(
        prefs.style,
        prefs.theme,
        nsh_ui_palette::CustomPalette::deserialize(&prefs.custom_theme),
    ));
    set_color_scheme(match prefs.mode {
        AppearanceMode::System => Appearance::System,
        AppearanceMode::Light => Appearance::Light,
        AppearanceMode::Dark => Appearance::Dark,
    });
    let locale = Locale::parse(prefs.language.id_name()).unwrap_or(Locale::EN_US);
    set_locale(Some(locale));
}

pub(crate) fn to_nsh(nsh_ui_palette::Color { r, g, b, a }: nsh_ui_palette::Color) -> Hsla {
    nsh_core::Rgba { r, g, b, a }.into()
}

pub(crate) fn panel_radius() -> nsh_core::Points {
    let theme = nsh_base::theme();
    theme
        .number("radius-lg")
        .map(nsh_core::Points)
        .unwrap_or(theme.radius)
}

pub(crate) fn small_radius() -> nsh_core::Points {
    let theme = nsh_base::theme();
    theme
        .number("radius-sm")
        .map(nsh_core::Points)
        .unwrap_or(theme.radius)
}

pub fn theme_tokens(style: Style, choice: Option<ThemeId>) -> Tokens {
    seeded_tokens(style, choice, Default::default())
}

pub(crate) fn seeded_tokens(
    style: Style,
    choice: Option<ThemeId>,
    seed: nsh_ui_palette::CustomPalette,
) -> Tokens {
    let mut tokens = nsh_base::Theme::default().into_tokens();
    let [radius, small, large] = style.radii();
    tokens.set_number("radius", radius);
    tokens.set_number("radius-sm", small);
    tokens.set_number("radius-lg", large);
    for (name, light, dark) in nsh_ui_palette::resolve(style, choice, seed) {
        tokens.set_color(
            name,
            AdaptiveColor {
                light: to_nsh(light),
                dark: to_nsh(dark),
            },
        );
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_geometry_and_both_color_schemes_survive_token_conversion() {
        for style in Style::ALL {
            for choice in [
                None,
                Some(ThemeId::Lanpath),
                Some(ThemeId::Ocean),
                Some(ThemeId::Teal),
                Some(ThemeId::Custom),
            ] {
                let tokens = theme_tokens(style, choice);
                let [control, small, panel] = style.radii();
                assert_eq!(tokens.number("radius"), Some(control));
                assert_eq!(tokens.number("radius-sm"), Some(small));
                assert_eq!(tokens.number("radius-lg"), Some(panel));
                for (name, light, dark) in
                    nsh_ui_palette::resolve(style, choice, Default::default())
                {
                    let pair = tokens.color(name).unwrap();
                    assert_eq!(
                        pair.light,
                        to_nsh(light),
                        "{style:?}/{choice:?}/{name} light"
                    );
                    assert_eq!(pair.dark, to_nsh(dark), "{style:?}/{choice:?}/{name} dark");
                }
            }
        }
    }

    #[test]
    fn preferences_survive_restart_without_overwriting_other_settings() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let path = settings::app_settings_path(root);
        std::fs::write(
            &path,
            "[ui]\ntheme='ocean'\nextra=42\n[client]\nport=1234\n",
        )
        .unwrap();
        let mut prefs = load_prefs(root);
        assert_eq!(prefs.theme, Some(ThemeId::Ocean));
        assert_eq!(prefs.style, Style::Lanpath);
        prefs.style = Style::Minimal;
        prefs.theme = Some(ThemeId::Teal);
        prefs.mode = AppearanceMode::Dark;
        save_prefs(root, &prefs).unwrap();
        assert_eq!(load_prefs(root), prefs);
        let section = |key| {
            settings::load_app_section::<serde_json::Value>(root, key)
                .unwrap()
                .unwrap()
        };
        assert_eq!(section("ui")["extra"], 42);
        assert_eq!(section("client")["port"], 1234);
    }

    #[test]
    fn custom_palette_survives_restart_and_changes_both_schemes() {
        let dir = tempfile::tempdir().unwrap();
        let prefs = UiPrefs {
            theme: Some(ThemeId::Custom),
            custom_theme: "#aa3377,#5588ff,#ffffee,#121223".into(),
            ..Default::default()
        };
        save_prefs(dir.path(), &prefs).unwrap();
        let loaded = load_prefs(dir.path());
        assert_eq!(prefs, loaded);
        let seed = nsh_ui_palette::CustomPalette::deserialize(&loaded.custom_theme);
        let colors = seeded_tokens(loaded.style, loaded.theme, seed)
            .color("primary")
            .unwrap();
        let base = theme_tokens(loaded.style, loaded.theme)
            .color("primary")
            .unwrap();
        assert_ne!(colors.light, base.light);
        assert_ne!(colors.dark, base.dark);
    }

    #[test]
    fn failed_save_does_not_replace_invalid_config() {
        let dir = tempfile::tempdir().unwrap();
        let path = settings::app_settings_path(dir.path());
        std::fs::write(&path, "[ui").unwrap();
        assert!(save_prefs(dir.path(), &UiPrefs::default()).is_err());
        assert_eq!(std::fs::read_to_string(path).unwrap(), "[ui");
    }

    #[test]
    fn fresh_settings_follow_style_and_keep_explicit_palette() {
        let dir = tempfile::tempdir().unwrap();
        let mut prefs = load_prefs(dir.path());
        assert_eq!(prefs.theme, None);
        prefs.style = Style::Midnight;
        save_prefs(dir.path(), &prefs).unwrap();
        assert_eq!(load_prefs(dir.path()), prefs);
        let section = settings::load_app_section::<serde_json::Value>(dir.path(), "ui")
            .unwrap()
            .unwrap();
        assert_eq!(section["theme"], "auto");
        assert_eq!(section["style"], "midnight");
        let fixed = |s| theme_tokens(s, Some(ThemeId::Ocean)).color("primary");
        assert_eq!(fixed(Style::Minimal), fixed(Style::Midnight));
    }
}
