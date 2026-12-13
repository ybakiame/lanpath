mod picker;
use crate::{
    app_state::MobileState,
    theme::seeded_tokens,
    ui::{primary_button, secondary_button, text_field},
};
use nsh_base::{button, theme};
use nsh_core::prelude::*;
use nsh_ui_palette::{CustomPalette, Style as Look, ThemeId, oklch::parse_hex};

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
                            .child(shared_ui::appearance::swatch(
                                34.,
                                active,
                                choice == Some(ThemeId::Custom),
                                move || swatch.get(),
                            ))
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
        accent: if fields[1].get().is_empty() {
            None
        } else {
            Some(accent?)
        },
        background: background?,
        foreground: foreground?,
    })
}

fn editor(app: MobileState, editing: Signal<bool>) -> AnyElement {
    let active_slot = signal(None::<&'static str>);
    let initial = CustomPalette::deserialize(&app.prefs.get_untracked().custom_theme);
    let fields = [
        initial.primary,
        initial.accent.unwrap_or(initial.primary),
        initial.background,
        initial.foreground,
    ]
    .map(|c| signal(nsh_ui_palette::oklch::color_to_hex(c)));
    if initial.accent.is_none() {
        fields[1].set(String::new());
    }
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
                let auto = move || id == "mobile-custom-accent" && field.get().is_empty();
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
                                                field_color(if auto() { fields[0] } else { field })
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
                                                move || !auto() && field_color(field).is_none(),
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
                                move || {
                                    if id == "mobile-custom-accent" {
                                        t!("more.appearance.auto_support").to_string()
                                    } else {
                                        "#RRGGBB".to_owned()
                                    }
                                },
                                false,
                            ))),
                    )
                    .child(when(open, move || picker::editor(field)))
            }),
        )
        .child(secondary_button(
            "mobile-support-auto",
            || t!("more.appearance.auto_support"),
            move || fields[1].get().is_empty(),
            move || fields[1].set(String::new()),
        ))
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
