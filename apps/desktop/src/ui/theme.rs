//! 主题注册（OKLCH 感知均匀色彩体系）：
//! 3 组精选命名预设（默认品牌 `lanpath`，清澈海蓝 `ocean`，深海青绿 `teal`）
//! 与 1 组用户自定义 4 色板（`custom`），每组完整浅色/深色配对并经 `set_tokens` 运行时热切换。
//! 正文/按钮对比度 ≥4.5:1、聚焦环与输入边界 ≥3:1，由构建器与单测逐项保证。

pub mod oklch;
pub use lanpath_theme::{CustomPalette, ThemeId, preset_seed};
use nsh_core::element::{AdaptiveColor, Tokens, set_tokens};
use oklch::to_nsh;
use std::sync::{LazyLock, RwLock};

static CUSTOM_SEED: LazyLock<RwLock<CustomPalette>> =
    LazyLock::new(|| RwLock::new(CustomPalette::default()));

/// 读取当前全局自定义 4 色种子。
pub fn current_custom_palette() -> CustomPalette {
    CUSTOM_SEED
        .read()
        .map(|g| *g)
        .unwrap_or_else(|_| CustomPalette::default())
}

/// 更新全局自定义 4 色种子（用于启动恢复或自定义配色器预览/保存）。
pub fn set_custom_palette(seed: CustomPalette) {
    if let Ok(mut guard) = CUSTOM_SEED.write() {
        *guard = seed;
    }
}

fn build_tokens_from(id: ThemeId, seed: CustomPalette) -> Tokens {
    let mut tokens = nsh_base::Theme::default().into_tokens();
    for (name, light, dark) in lanpath_theme::color_pairs(id, seed) {
        tokens.set_color(
            name,
            AdaptiveColor {
                light: to_nsh(light),
                dark: to_nsh(dark),
            },
        );
    }
    tokens.set_number("radius", 6.0);
    tokens.set_number("radius-sm", 4.0);
    tokens.set_number("radius-lg", 8.0);
    tokens
}

pub fn custom_tokens(seed: CustomPalette) -> Tokens {
    build_tokens_from(ThemeId::Custom, seed)
}

static PRESET_TOKENS: LazyLock<Vec<Tokens>> = LazyLock::new(|| {
    ThemeId::PRESETS
        .iter()
        .map(|id| build_tokens_from(*id, Default::default()))
        .collect()
});

/// 主题的完整 token（预设命中构建期缓存；`Custom` 按当前自定义种子实时派生）。
pub fn theme_tokens(id: ThemeId) -> Tokens {
    if id == ThemeId::Custom {
        return custom_tokens(current_custom_palette());
    }
    PRESET_TOKENS[id as usize].clone()
}

/// 运行时切换主题：所有 `theme()`/`tokens()` 读取方收到新 token，
/// 组件树不重挂、业务运行状态不重建。
pub fn apply(id: ThemeId) {
    set_tokens(theme_tokens(id));
}

/// 实时应用自定义 4 色板（同时更新全局自定义种子与运行时 token）。
pub fn apply_custom(seed: CustomPalette) {
    set_custom_palette(seed);
    set_tokens(custom_tokens(seed));
}

#[cfg(test)]
#[path = "theme_tests.rs"]
mod tests;
