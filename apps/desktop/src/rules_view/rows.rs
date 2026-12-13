use super::*;
use crate::ui::button::ButtonSize;
use crate::ui::icon::Icon;
use nsh_base::theme;
use nsh_core::prelude::*;

pub(super) fn rows(state: State, filtered: Memo<Vec<(usize, LocalRule)>>) -> impl IntoElement {
    let keys = filtered;
    nsh_core::element::list(
        move || filtered.with(Vec::len),
        move |at| {
            let entry = computed(move || filtered.with(|rows| rows.get(at.index()).cloned()));
            let row =
                computed(move || entry.with(|pair| pair.as_ref().map(|(_, rule)| rule.clone())));
            let priority =
                move || entry.with(|pair| pair.as_ref().map(|(i, _)| i + 1).unwrap_or_default());
            let all = state.rules;
            let sets = state.ruleset_items;
            let edit = state.clone();
            let toggle = state.clone();
            let up = state.clone();
            let down = state.clone();
            let remove = state.clone();
            let card = crate::ui::surface(crate::ui::SurfaceLevel::Card)
                .test_id("rule-card")
                .px_4()
                .py_2()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    view()
                        .flex_1()
                        .min_w(px(200.0))
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .child(
                            view()
                                .flex_none()
                                .min_w(px(34.0))
                                .px_2()
                                .py_1()
                                .items_center()
                                .rounded(move || theme().radius)
                                .bg(move || {
                                    if row.get().is_some_and(|r| r.enabled) {
                                        theme().accent
                                    } else {
                                        theme().muted
                                    }
                                })
                                .child(
                                    text(move || format!("#{}", priority()))
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(move || {
                                            if row.get().is_some_and(|r| r.enabled) {
                                                theme().accent_foreground
                                            } else {
                                                theme().muted_foreground
                                            }
                                        }),
                                ),
                        )
                        .child(
                            text(move || {
                                row.get()
                                    .map(|r| builtins::summary(&r, sets))
                                    .unwrap_or_default()
                            })
                            .text_size(px(13.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || {
                                if row.get().is_some_and(|r| r.enabled) {
                                    theme().foreground
                                } else {
                                    theme().muted_foreground
                                }
                            })
                            .selectable(true),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_1()
                        .child(
                            button(ButtonVariant::Ghost)
                                .size(ButtonSize::Sm)
                                .label(|| t!("rules.edit"))
                                .disabled(move || {
                                    row.get()
                                        .is_none_or(|r| !crate::rules::syntax::editable(&r))
                                })
                                .on_press(move || {
                                    if let Some(rule) = row.get() {
                                        edit.edit(&rule);
                                    }
                                }),
                        )
                        .child(
                            button(ButtonVariant::Ghost)
                                .size(ButtonSize::Sm)
                                .label(move || {
                                    row.get()
                                        .map(|r| {
                                            if r.enabled {
                                                t!("rules.disable")
                                            } else {
                                                t!("rules.enable")
                                            }
                                        })
                                        .unwrap_or_default()
                                })
                                .on_press(move || {
                                    if let Some(rule) = row.get() {
                                        toggle.apply(|s| s.toggle(&rule.id));
                                    }
                                }),
                        )
                        .child(
                            button(ButtonVariant::Ghost)
                                .size(ButtonSize::Sm)
                                .label(|| t!("rules.up"))
                                .disabled(move || priority() <= 1)
                                .on_press(move || {
                                    if let Some(rule) = row.get() {
                                        up.apply(|s| s.move_rule(&rule.id, -1));
                                    }
                                }),
                        )
                        .child(
                            button(ButtonVariant::Ghost)
                                .size(ButtonSize::Sm)
                                .label(|| t!("rules.down"))
                                .disabled(move || priority() >= all.with(Vec::len))
                                .on_press(move || {
                                    if let Some(rule) = row.get() {
                                        down.apply(|s| s.move_rule(&rule.id, 1));
                                    }
                                }),
                        )
                        .child(
                            button(ButtonVariant::Ghost)
                                .size(ButtonSize::Sm)
                                .test_id("rule-remove")
                                .disabled(move || {
                                    row.get().is_some_and(|r| {
                                        crate::rules::builtins::index(&r.id).is_some()
                                    })
                                })
                                .prefix(|| {
                                    crate::ui::icon::icon_sized(
                                        Icon::Trash,
                                        crate::ui::icon::Tone::Danger,
                                        14.0,
                                    )
                                })
                                .label(|| t!("rules.delete"))
                                .on_press(move || {
                                    if let Some(rule) = row.get() {
                                        remove.pending_remove.set(Some(rule));
                                    }
                                }),
                        ),
                );
            view().pb_2().child(card)
        },
    )
    .keys(move || keys.with(|rows| rows.iter().map(|(_, r)| r.id.clone()).collect::<Vec<_>>()))
    .estimated_item_size(px(66.0))
    .empty(crate::ui::empty_with_icon(
        Some(Icon::Rules),
        || t!("rules.list"),
        || t!("rules.empty"),
    ))
    .flex_1()
    .min_h(px(120.0))
}
