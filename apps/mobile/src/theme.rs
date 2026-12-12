//! 移动端 OKLCH 主题与外观偏好（与桌面端 `lanpath` / `ocean` / `teal` 保持品牌一致）。

use std::path::Path;

use lanpath_client::settings;
use lanpath_common::LanpathResult;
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
    #[serde(flatten)]
    extra: std::collections::BTreeMap<String, serde_json::Value>,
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

pub fn save_prefs(root: &Path, prefs: &UiPrefs) -> LanpathResult<()> {
    let mut section =
        settings::load_app_section::<StoredUiSection>(root, "ui")?.unwrap_or_default();
    section.theme = Some(prefs.theme.id_name().to_owned());
    section.mode = Some(prefs.mode.id_name().to_owned());
    section.language = Some(prefs.language.id_name().to_owned());
    settings::persist_app_section(root, "ui", &section)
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

fn to_nsh(lanpath_theme::Color { r, g, b, a }: lanpath_theme::Color) -> Hsla {
    nsh_core::Rgba { r, g, b, a }.into()
}

pub fn theme_tokens(id: ThemeId) -> Tokens {
    let mut tokens = nsh_base::Theme::default().into_tokens();
    let preset = match id {
        ThemeId::Lanpath => lanpath_theme::ThemeId::Lanpath,
        ThemeId::Ocean => lanpath_theme::ThemeId::Ocean,
        ThemeId::Teal => lanpath_theme::ThemeId::Teal,
    };
    for (name, light, dark) in lanpath_theme::color_pairs(preset, Default::default()) {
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
        assert_eq!(prefs.theme, ThemeId::Ocean);
        prefs.theme = ThemeId::Teal;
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
    fn failed_save_does_not_replace_invalid_config() {
        let dir = tempfile::tempdir().unwrap();
        let path = settings::app_settings_path(dir.path());
        std::fs::write(&path, "[ui").unwrap();
        assert!(save_prefs(dir.path(), &UiPrefs::default()).is_err());
        assert_eq!(std::fs::read_to_string(path).unwrap(), "[ui");
    }
}
