//! 双端共享的 sRGB 色板和感知色彩计算。
mod assemble;
mod custom;
pub mod oklch;
mod presets;
pub use custom::CustomPalette;
pub use presets::preset_seed;

/// 非预乘 sRGB，通道范围 0..=1。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}
impl Color {
    fn alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }
}
/// 命名主题 ID（3 套精选预设 + 自定义；`Lanpath` 为默认首位）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThemeId {
    Lanpath,
    Ocean,
    Teal,
    Custom,
}

impl ThemeId {
    /// 全部内置精选预设（不含 `Custom`，供预设导入与缓存构建使用）。
    pub const PRESETS: [ThemeId; 3] = [ThemeId::Lanpath, ThemeId::Ocean, ThemeId::Teal];

    /// 全部主题（3 预设 + 1 自定义），网格与校验顺序。
    pub const ALL: [ThemeId; 4] = [
        ThemeId::Lanpath,
        ThemeId::Ocean,
        ThemeId::Teal,
        ThemeId::Custom,
    ];

    /// 稳定存储/配置用 ID（小写连字符；不随语言变化）。
    pub fn id_name(self) -> &'static str {
        match self {
            ThemeId::Lanpath => "lanpath",
            ThemeId::Ocean => "ocean",
            ThemeId::Teal => "teal",
            ThemeId::Custom => "custom",
        }
    }

    /// 存储值对应的主题；未知/历史已下线主题回退默认 `lanpath`。
    pub fn from_id_name(name: &str) -> Self {
        ThemeId::ALL
            .into_iter()
            .find(|id| id.id_name() == name)
            .unwrap_or(ThemeId::Lanpath)
    }
}

pub fn palette(id: ThemeId, seed: CustomPalette, dark: bool) -> Vec<(&'static str, Color)> {
    match id {
        ThemeId::Custom => custom::derive_custom_palette(seed, dark),
        _ => assemble::assemble_palette(presets::preset_spec(id, dark), dark),
    }
}

/// 明暗两套颜色来自同一份语义角色表，平台只负责转换通道。
pub fn color_pairs(
    id: ThemeId,
    seed: CustomPalette,
) -> impl Iterator<Item = (&'static str, Color, Color)> {
    palette(id, seed, false)
        .into_iter()
        .zip(palette(id, seed, true))
        .map(|((key, light), (other, dark))| {
            debug_assert_eq!(key, other);
            (key, light, dark)
        })
}
