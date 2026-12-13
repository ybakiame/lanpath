//! 主题预览块：外观页网格与画廊共用的主题卡片。
use nsh_base::theme;
use nsh_core::prelude::*;

use super::theme::ThemeId;

/// 主题预览卡片。`applied` 响应式为真时显示勾选标记（选中主题同时
/// 有名称与勾选，不只靠边框——DESIGN 4.3）。
pub fn theme_preview(id: ThemeId, applied: impl Fn() -> bool + 'static) -> AnyElement {
    let applied = std::rc::Rc::new(applied);
    let applied_for_border = applied.clone();
    let applied_for_check = applied;
    let custom_sig = super::prefs::prefs().custom_palette;
    let mini_window = dynamic(move || {
        let tokens = if id == ThemeId::Custom {
            super::theme::custom_tokens(custom_sig.get())
        } else {
            super::theme::theme_tokens(id)
        };
        let tok = |name| tokens.color(name).unwrap_or(AdaptiveColor::TRANSPARENT);
        shared_ui::appearance::palette_card(
            tok("background"),
            tok("foreground"),
            [
                "primary",
                "success",
                "warning",
                "destructive",
                "muted-foreground",
            ]
            .map(tok),
        )
    });
    let label = id.id_name();
    view()
        .flex_col()
        .w_full()
        .gap_2()
        .p_2()
        .rounded(move || theme().radius)
        .bg(move || theme().card)
        .border(px(1.5))
        .border_color(move || {
            if applied_for_border() {
                theme().primary
            } else {
                theme().border
            }
        })
        .transition_colors()
        .duration(move || {
            super::motion::motion_duration(super::motion::INSTANT_MS, super::prefs().reduced.get())
        })
        .child(mini_window)
        .child(
            view()
                .flex_row()
                .gap_1()
                .items_center()
                .child(
                    text(label)
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().foreground)
                        .truncate()
                        .flex_1()
                        .min_w(px(0.0)),
                )
                .child(when(
                    move || applied_for_check(),
                    || {
                        view()
                            .test_id("theme-checkmark")
                            .child(crate::ui::icon::icon_sized(
                                crate::ui::icon::Icon::Check,
                                crate::ui::icon::Tone::Primary,
                                12.0,
                            ))
                    },
                )),
        )
        .into_element()
}

use nsh_ui_palette::Style as Look;
fn miniature(style: Look) -> AnyElement {
    dynamic(move || {
        shared_ui::appearance::miniature(
            nsh_ui_palette::VisualStyle::Styled(style),
            [
                theme().background,
                theme().sidebar,
                theme().primary,
                theme().muted_foreground,
            ],
        )
    })
    .into_element()
}

pub(super) fn style_sample(style: Look, name: &'static str) -> AnyElement {
    let prefs = super::prefs::prefs();
    view()
        .w_full()
        .flex_col()
        .items_center()
        .gap_1()
        .child(
            view()
                .w_full()
                .p(px(4.))
                .border(px(2.))
                .rounded(px(style.radii()[0]))
                .border_color(move || {
                    if prefs.style.get() == style {
                        theme().primary
                    } else {
                        theme().border
                    }
                })
                .child(miniature(style)),
        )
        .child(
            text(move || {
                if prefs.style.get() == style {
                    format!("✓ {name}")
                } else {
                    name.into()
                }
            })
            .text_size(px(13.))
            .text_color(move || theme().foreground),
        )
        .into_element()
}

pub(super) fn swatch(choice: Option<ThemeId>) -> AnyElement {
    let prefs = super::prefs::prefs();
    let selected = move || prefs.theme.get() == choice;
    let colors = computed(move || {
        let tok =
            super::theme::build_tokens_from(prefs.style.get(), choice, prefs.custom_palette.get());
        ["primary", "primary-foreground"]
            .map(|key| tok.color(key).unwrap_or(AdaptiveColor::TRANSPARENT))
    });
    view()
        .w_full()
        .flex_col()
        .items_center()
        .gap_1()
        .child(shared_ui::appearance::swatch(
            42.,
            selected,
            choice == Some(ThemeId::Custom),
            move || colors.get(),
        ))
        .child(
            text(move || match choice {
                None => t!("appearance.follow_style"),
                Some(ThemeId::Custom) => t!("appearance.custom_short"),
                Some(id) => id.id_name().to_owned(),
            })
            .text_size(px(13.))
            .text_color(move || theme().foreground),
        )
        .into_element()
}
