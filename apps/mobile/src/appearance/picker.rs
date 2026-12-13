//! 拖动只更新草稿，点击应用后才保存。
use nsh_base::{ColorPickerEvent, theme};
use nsh_core::prelude::*;
use shared_ui::picker::{self, Label};

pub(super) fn editor(field: Signal<String>) -> AnyElement {
    picker::picker()
        .test_id("mobile-custom-picker")
        .w_full()
        .value(move || super::field_color(field).map(crate::theme::to_nsh))
        .on_change(move |ev: &ColorPickerEvent| {
            let color = match ev {
                ColorPickerEvent::Change(color, _) | ColorPickerEvent::ChangeEnd(color, _) => {
                    *color
                }
            };
            let rgb = nsh_core::Color::from(color).0 >> 8;
            let next = format!("#{rgb:06x}");
            if field.get_untracked() != next {
                field.set(next);
            }
        })
        .child(picker::controls(
            |label| match label {
                Label::Area => t!("more.appearance.area").into(),
                Label::Lightness => t!("more.appearance.lightness").into(),
                Label::Chroma => t!("more.appearance.chroma").into(),
                Label::Hue => t!("more.appearance.hue").into(),
            },
            || {
                let p = theme();
                picker::Colors {
                    raised: p.card,
                    muted: p.muted_foreground,
                    border: p.border,
                }
            },
            || theme().radius.into(),
            || px(12.).into(),
            (72., 48.),
        ))
        .into_element()
}
