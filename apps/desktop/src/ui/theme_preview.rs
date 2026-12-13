//! 主题预览块：外观页网格与画廊共用的主题卡片。
//! 参考 Doona 缩略窗口色卡，在真实语义 token 上绘制微缩应用骨架（侧栏、卡片、
//! 正文条、主色胶囊与状态点），选中态同时提供边框强调、主题名与勾选标记。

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
    let tok = move |name: &'static str| {
        let tokens = if id == ThemeId::Custom {
            super::theme::custom_tokens(custom_sig.get())
        } else {
            super::theme::theme_tokens(id)
        };
        tokens.color(name).unwrap_or(AdaptiveColor::TRANSPARENT)
    };

    let dot = |name: &'static str| -> AnyElement {
        view()
            .size(px(7.0))
            .rounded_full()
            .border(px(1.0))
            .border_color(move || theme().border)
            .bg(move || tok(name))
            .into_element()
    };

    let mini_window = view()
        .w_full()
        .h(px(46.0))
        .flex_row()
        .overflow_hidden()
        .rounded(move || theme().number("radius-sm").map(px).unwrap_or(px(4.0)))
        .border(px(1.0))
        .border_color(move || tok("border"))
        .bg(move || tok("background"))
        .child(
            view()
                .w(px(24.0))
                .h_full()
                .flex_none()
                .flex_col()
                .gap(px(3.0))
                .p(px(4.0))
                .bg(move || tok("sidebar"))
                .border_r(px(1.0))
                .border_color(move || tok("border"))
                .child(
                    view()
                        .w_full()
                        .h(px(5.0))
                        .rounded_full()
                        .bg(move || tok("primary")),
                )
                .child(
                    view()
                        .w_full()
                        .h(px(4.0))
                        .rounded(px(2.0))
                        .bg(move || tok("accent")),
                )
                .child(
                    view()
                        .w(px(12.0))
                        .h(px(3.0))
                        .rounded(px(2.0))
                        .bg(move || tok("border")),
                ),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .h_full()
                .flex_col()
                .justify_between()
                .p(px(5.0))
                .gap(px(4.0))
                .child(
                    view()
                        .w_full()
                        .flex_col()
                        .gap(px(3.0))
                        .p(px(4.0))
                        .rounded(px(3.0))
                        .border(px(1.0))
                        .border_color(move || tok("border"))
                        .bg(move || tok("card"))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(3.0))
                                .child(
                                    view()
                                        .w(px(32.0))
                                        .h(px(3.0))
                                        .rounded_full()
                                        .bg(move || tok("foreground")),
                                )
                                .child(
                                    view()
                                        .size(px(5.0))
                                        .rounded_full()
                                        .bg(move || tok("success")),
                                ),
                        )
                        .child(
                            view()
                                .w(px(22.0))
                                .h(px(2.5))
                                .rounded_full()
                                .bg(move || tok("muted-foreground")),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(4.0))
                        .child(
                            view()
                                .w(px(20.0))
                                .h(px(6.0))
                                .rounded_full()
                                .bg(move || tok("primary")),
                        )
                        .child(
                            view()
                                .w(px(14.0))
                                .h(px(6.0))
                                .rounded_full()
                                .bg(move || tok("accent")),
                        ),
                ),
        );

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
                .child(
                    view()
                        .flex_row()
                        .gap(px(3.0))
                        .items_center()
                        .child(dot("primary"))
                        .child(dot("accent")),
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
    let tokens = super::theme::build_tokens_from(style, None, Default::default());
    let ink = |key| {
        let pair = tokens.color(key).unwrap_or(AdaptiveColor::TRANSPARENT);
        if style == Look::Midnight {
            pair.dark
        } else {
            pair.light
        }
    };
    let primary = ink("primary");
    let muted = ink("muted-foreground");
    view()
        .w_full()
        .h(px(86.))
        .rounded(px(style.radii()[1]))
        .overflow_hidden()
        .flex_row()
        .bg(ink("background"))
        .child(
            view()
                .w(px(38.))
                .h_full()
                .p(px(7.))
                .flex_col()
                .gap(px(5.))
                .bg(ink("sidebar"))
                .child(view().size(px(7.)).rounded(px(2.)).bg(primary))
                .children((0..4).map(move |n| {
                    view().h(px(3.)).rounded_full().bg(if n == 0 {
                        primary
                    } else {
                        muted.opacity(0.3)
                    })
                })),
        )
        .child(
            view()
                .flex_1()
                .p(px(6.))
                .flex_col()
                .gap(px(7.))
                .justify_center()
                .child(view().h(px(5.)).rounded_full().bg(primary.opacity(0.65)))
                .child(
                    view()
                        .w(px(46.))
                        .h(px(3.))
                        .rounded_full()
                        .bg(muted.opacity(0.4)),
                )
                .child(
                    view()
                        .h(px(22.))
                        .rounded(px(style.radii()[1]))
                        .bg(primary.opacity(0.16)),
                ),
        )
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
        .child(
            view()
                .size(px(42.))
                .p(px(3.))
                .rounded_full()
                .border(px(2.))
                .border_color(move || {
                    if selected() {
                        theme().primary
                    } else {
                        theme().card
                    }
                })
                .child(
                    view()
                        .w_full()
                        .flex_1()
                        .rounded_full()
                        .items_center()
                        .justify_center()
                        .bg(move || colors.get()[0])
                        .child(when(selected, move || {
                            view()
                                .test_id("theme-checkmark")
                                .child(text("✓").text_color(move || colors.get()[1]))
                        }))
                        .child(when(
                            move || !selected() && choice == Some(ThemeId::Custom),
                            move || text("+").text_color(move || colors.get()[1]),
                        )),
                ),
        )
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
