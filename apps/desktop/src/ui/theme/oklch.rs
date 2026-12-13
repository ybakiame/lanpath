//! NSH 色彩与共享 sRGB 通道的边界。
use nsh_core::{Hsla, Rgba};
use nsh_ui_palette::{Color, oklch as math};

pub fn from_nsh(value: Hsla) -> Color {
    let Rgba { r, g, b, a } = value.into();
    Color { r, g, b, a }
}
pub fn to_nsh(Color { r, g, b, a }: Color) -> Hsla {
    Rgba { r, g, b, a }.into()
}
pub fn hsla_to_hex(value: Hsla) -> String {
    math::color_to_hex(from_nsh(value))
}
pub fn hsla_to_oklch(value: Hsla) -> math::Oklch {
    math::color_to_oklch(from_nsh(value))
}
#[cfg(test)]
pub fn contrast(a: Hsla, b: Hsla) -> f32 {
    math::contrast(from_nsh(a), from_nsh(b))
}
#[cfg(test)]
pub fn luminance(a: Hsla) -> f32 {
    math::luminance(from_nsh(a))
}
#[cfg(test)]
pub fn rgb_hex(v: u32) -> Hsla {
    to_nsh(math::rgb_hex(v))
}
#[cfg(test)]
pub fn oklch(l: f32, c: f32, h: f32) -> Hsla {
    to_nsh(math::oklch(l, c, h))
}
