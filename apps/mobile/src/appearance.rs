mod picker;
use crate::{
    app_state::MobileState,
    theme::{seeded_tokens, theme_tokens},
    ui::{primary_button, secondary_button, text_field},
};
use nsh_base::{button, theme};
use nsh_core::prelude::*;
use nsh_ui_palette::{CustomPalette, Style as Look, ThemeId, oklch::parse_hex};

fn miniature(style: Look) -> AnyElement {
    let tokens = theme_tokens(style, None);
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
        .h(px(58.))
        .rounded(px(style.radii()[1]))
        .overflow_hidden()
        .flex_row()
        .bg(ink("background"))
        .child(
            view()
                .w(px(19.))
                .h_full()
                .p(px(4.))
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
                .gap(px(4.))
                .justify_center()
                .child(view().h(px(5.)).rounded_full().bg(primary.opacity(0.65)))
                .child(
                    view()
                        .w(px(16.))
                        .h(px(3.))
                        .rounded_full()
                        .bg(muted.opacity(0.4)),
                )
                .child(
                    view()
                        .h(px(13.))
                        .rounded(px(style.radii()[1]))
                        .bg(primary.opacity(0.16)),
                ),
        )
        .into_element()
}

// Account for page insets and card padding before sizing text-bearing controls.
fn available_width() -> f32 {
    (window().width.0 - 56.0) / font_scale().max(1.0)
}

pub(super) fn option_grid(count: u16) -> View {
    view()
        .grid()
        .w_full()
        .grid_cols(move || {
            if available_width() < 96. * f32::from(count) {
                1u16
            } else {
                count
            }
        })
        .gap_2()
}

pub(super) fn choices(app: MobileState) -> AnyElement {
    let editing = signal(false);
    view()
        .flex_col()
        .gap_3()
        .child(text(|| t!("more.appearance.style_label")).font_weight(FontWeight::SEMIBOLD))
        .child(
            view()
                .grid()
                .w_full()
                .grid_cols(|| if available_width() < 258. { 1u16 } else { 3 })
                .gap_2()
                .children(
                    [
                        (Look::Lanpath, "mobile-style-lanpath", "Lanpath"),
                        (Look::Midnight, "mobile-style-midnight", "Midnight"),
                        (Look::Minimal, "mobile-style-minimal", "Minimal"),
                    ]
                    .into_iter()
                    .map(move |(style, id, name)| {
                        let active = move || app.prefs.get().style == style;
                        button()
                            .test_id(id)
                            .selected(active)
                            .on_press(move || {
                                let mut p = app.prefs.get();
                                p.style = style;
                                app.update_prefs(p);
                            })
                            .w_full()
                            .flex_col()
                            .items_center()
                            .gap_1()
                            .child(
                                view()
                                    .w_full()
                                    .p(px(3.))
                                    .rounded(crate::theme::small_radius)
                                    .border(px(2.))
                                    .border_color(move || {
                                        if active() {
                                            theme().primary
                                        } else {
                                            theme().border
                                        }
                                    })
                                    .child(miniature(style)),
                            )
                            .child(
                                text(move || {
                                    if active() {
                                        format!("✓ {name}")
                                    } else {
                                        name.to_owned()
                                    }
                                })
                                .text_size(px(12.))
                                .text_color(move || theme().foreground),
                            )
                    }),
                ),
        )
        .child(view().h(px(1.)).bg(move || theme().border))
        .child(text(|| t!("more.appearance.theme_label")).font_weight(FontWeight::SEMIBOLD))
        .child(
            view()
                .grid()
                .w_full()
                .grid_cols(|| match available_width() {
                    w if w >= 306. => 5u16,
                    w if w >= 198. => 3,
                    _ => 2,
                })
                .gap_1()
                .children(
                    [
                        (None, "mobile-theme-auto", "more.appearance.auto_short"),
                        (
                            Some(ThemeId::Lanpath),
                            "mobile-theme-lanpath",
                            "more.appearance.theme_lanpath",
                        ),
                        (
                            Some(ThemeId::Ocean),
                            "mobile-theme-ocean",
                            "more.appearance.theme_ocean",
                        ),
                        (
                            Some(ThemeId::Teal),
                            "mobile-theme-teal",
                            "more.appearance.theme_teal",
                        ),
                        (
                            Some(ThemeId::Custom),
                            "mobile-theme-custom",
                            "more.appearance.custom",
                        ),
                    ]
                    .into_iter()
                    .map(move |(choice, id, key)| {
                        let active = move || app.prefs.get().theme == choice;
                        let swatch = computed(move || {
                            let prefs = app.prefs.get();
                            let tokens = seeded_tokens(
                                prefs.style,
                                choice,
                                CustomPalette::deserialize(&prefs.custom_theme),
                            );
                            ["primary", "primary-foreground"]
                                .map(|k| tokens.color(k).unwrap_or(AdaptiveColor::TRANSPARENT))
                        });
                        button()
                            .test_id(id)
                            .selected(active)
                            .on_press(move || {
                                if choice == Some(ThemeId::Custom) {
                                    editing.set(true);
                                    return;
                                }
                                editing.set(false);
                                let mut prefs = app.prefs.get();
                                prefs.theme = choice;
                                app.update_prefs(prefs);
                            })
                            .w_full()
                            .flex_col()
                            .items_center()
                            .gap_1()
                            .min_h(px(52.))
                            .child(
                                view()
                                    .size(px(34.))
                                    .rounded_full()
                                    .p(px(2.))
                                    .border(px(2.))
                                    .border_color(move || {
                                        if active() {
                                            theme().primary
                                        } else {
                                            theme().card
                                        }
                                    })
                                    .child(
                                        view()
                                            .flex_1()
                                            .w_full()
                                            .rounded_full()
                                            .bg(move || swatch.get()[0])
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                text(move || {
                                                    if active() {
                                                        "✓"
                                                    } else if choice == Some(ThemeId::Custom) {
                                                        "+"
                                                    } else {
                                                        ""
                                                    }
                                                })
                                                .text_color(move || swatch.get()[1]),
                                            ),
                                    ),
                            )
                            .child(
                                text(move || t!(key))
                                    .text_size(px(12.))
                                    .text_color(move || theme().foreground),
                            )
                    }),
                ),
        )
        .child(when(move || editing.get(), move || editor(app, editing)))
        .child(view().h(px(1.)).bg(move || theme().border))
        .into_element()
}

fn field_color(field: Signal<String>) -> Option<nsh_ui_palette::Color> {
    parse_hex(&field.get())
}

fn draft(fields: [Signal<String>; 4]) -> Option<CustomPalette> {
    let [primary, accent, background, foreground] = fields.map(field_color);
    Some(CustomPalette {
        primary: primary?,
        accent: accent?,
        background: background?,
        foreground: foreground?,
    })
}

fn editor(app: MobileState, editing: Signal<bool>) -> AnyElement {
    let active_slot = signal(None::<&'static str>);
    let initial = CustomPalette::deserialize(&app.prefs.get_untracked().custom_theme);
    let fields = [
        initial.primary,
        initial.accent,
        initial.background,
        initial.foreground,
    ]
    .map(|c| signal(nsh_ui_palette::oklch::color_to_hex(c)));
    let preview = computed(move || {
        let tokens = seeded_tokens(
            app.prefs.get().style,
            Some(ThemeId::Custom),
            draft(fields).unwrap_or(initial),
        );
        [
            "background",
            "foreground",
            "primary",
            "primary-foreground",
            "accent",
        ]
        .map(|k| tokens.color(k).unwrap_or(AdaptiveColor::TRANSPARENT))
    });
    view()
        .flex_col()
        .gap_2()
        .child(
            view()
                .rounded(crate::theme::small_radius)
                .p_3()
                .flex_row()
                .items_center()
                .gap_2()
                .bg(move || preview.get()[0])
                .child(
                    text("Lanpath")
                        .flex_1()
                        .text_color(move || preview.get()[1]),
                )
                .child(
                    view()
                        .size(px(18.))
                        .rounded_full()
                        .bg(move || preview.get()[4]),
                )
                .child(
                    view()
                        .px_3()
                        .py_2()
                        .rounded(move || theme().radius)
                        .bg(move || preview.get()[2])
                        .child(text("Aa").text_color(move || preview.get()[3])),
                ),
        )
        .children(
            [
                (
                    "mobile-custom-primary",
                    "mobile-pick-primary",
                    "more.appearance.primary",
                ),
                (
                    "mobile-custom-accent",
                    "mobile-pick-accent",
                    "more.appearance.accent",
                ),
                (
                    "mobile-custom-background",
                    "mobile-pick-background",
                    "more.appearance.background",
                ),
                (
                    "mobile-custom-foreground",
                    "mobile-pick-foreground",
                    "more.appearance.foreground",
                ),
            ]
            .into_iter()
            .zip(fields)
            .map(|((id, trigger, key), field)| {
                let open = move || active_slot.get() == Some(trigger);
                view()
                    .w_full()
                    .gap_2()
                    .child(
                        view()
                            .grid()
                            .w_full()
                            .grid_cols(|| if available_width() < 248. { 1u16 } else { 2 })
                            .gap_2()
                            .items_center()
                            .child(
                                button()
                                    .test_id(trigger)
                                    .accessibility_label(move || Some(t!(key).into()))
                                    .selected(open)
                                    .on_press(move || {
                                        active_slot.set(if open() { None } else { Some(trigger) })
                                    })
                                    .min_h(px(48.))
                                    .w_full()
                                    .flex_row()
                                    .gap_2()
                                    .items_center()
                                    .child(
                                        view()
                                            .size(px(20.))
                                            .rounded_full()
                                            .border(px(1.))
                                            .border_color(move || theme().input)
                                            .bg(move || {
                                                field_color(field)
                                                    .map(|c| {
                                                        let color = crate::theme::to_nsh(c);
                                                        AdaptiveColor {
                                                            light: color,
                                                            dark: color,
                                                        }
                                                    })
                                                    .unwrap_or(theme().card)
                                            })
                                            .items_center()
                                            .justify_center()
                                            .child(when(
                                                move || field_color(field).is_none(),
                                                || {
                                                    text("!")
                                                        .text_color(move || theme().destructive)
                                                },
                                            )),
                                    )
                                    .child(
                                        text(move || if open() { "−" } else { "+" })
                                            .text_color(move || theme().muted_foreground),
                                    )
                                    .child(
                                        text(move || t!(key))
                                            .flex_1()
                                            .text_color(move || theme().foreground),
                                    ),
                            )
                            .child(view().w_full().child(text_field(
                                id,
                                field,
                                || "#RRGGBB".to_owned(),
                                false,
                            ))),
                    )
                    .child(when(open, move || picker::editor(field)))
            }),
        )
        .child(when(
            move || draft(fields).is_none(),
            || text(|| t!("more.appearance.invalid_hex")).text_color(move || theme().destructive),
        ))
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(secondary_button(
                    "mobile-custom-cancel",
                    || t!("more.appearance.cancel_colors"),
                    || false,
                    move || editing.set(false),
                )))
                .child(view().flex_1().child(primary_button(
                    "mobile-custom-apply",
                    || t!("more.appearance.apply_colors"),
                    move || draft(fields).is_none(),
                    move || {
                        if let Some(seed) = draft(fields) {
                            let mut p = app.prefs.get();
                            p.theme = Some(ThemeId::Custom);
                            p.custom_theme = seed.serialize();
                            app.update_prefs(p.clone());
                            if app.prefs.get_untracked() == p {
                                editing.set(false);
                            }
                        }
                    },
                ))),
        )
        .into_element()
}
