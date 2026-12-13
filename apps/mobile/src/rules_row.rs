use super::*;
pub(super) fn rule_card(
    app: MobileState,
    ui: RulesUiState,
    row: ReadSignal<(usize, usize, LocalRule)>,
) -> impl IntoElement {
    let (idx, _, initial) = row.get();
    let group = builtins::index(&initial.id);
    let collapsed_query = signal(String::new());
    let expanded = move || {
        group.is_some()
            && !ui.sorting.get()
            && if ui.search.get().trim().is_empty() {
                ui.expanded.get() == group
            } else {
                collapsed_query.get() != ui.search.get()
            }
    };
    let limit = signal(16usize);
    let members = computed(move || {
        let Some(i) = group.filter(|_| expanded()) else {
            return Vec::new();
        };
        let kw = ui.search.get().trim().to_lowercase();
        let all = match_type_label(&row.get().2.match_type)
            .to_lowercase()
            .contains(&kw)
            || action_label(&row.get().2.action)
                .to_lowercase()
                .contains(&kw)
            || row.get().2.target.to_lowercase().contains(&kw);
        let mut items = ui.lists.with(|sets| {
            sets[i]
                .lines()
                .filter(|v| all || condition_matches(v, &kw))
                .map(str::to_owned)
                .collect::<Vec<_>>()
        });
        if let Some((index, key)) = ui.recent.get()
            && index == i
            && let Some(pos) = items.iter().position(|v| *v == key)
        {
            items[..=pos].rotate_right(1);
        }
        items
    });
    let visible = computed(move || {
        members.with(|rows| rows.iter().take(limit.get()).cloned().collect::<Vec<_>>())
    });
    card()
        .p(px(12.))
        .gap(px(4.))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(format!("{}", idx + 1))
                        .text_size(px(12.))
                        .text_color(move || theme().muted_foreground),
                )
                .child(
                    nsh_base::button()
                        .test_id(if group.is_some() {
                            "mobile-rule-expand"
                        } else {
                            "mobile-rule-edit"
                        })
                        .flex_1()
                        .min_w(px(0.))
                        .min_h(px(48.))
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .active(|s| s.bg(move || theme().accent))
                        .on_press(move || {
                            if ui.sorting.get() {
                                return;
                            }
                            if group.is_some() {
                                if ui.search.get().trim().is_empty() {
                                    ui.expanded.set(if expanded() { None } else { group });
                                } else {
                                    collapsed_query.set(if expanded() {
                                        ui.search.get()
                                    } else {
                                        String::new()
                                    });
                                }
                            } else {
                                crate::rules_edit::open(app, ui, Some((row.get().2, None)));
                            }
                        })
                        .child(pill(action_tone(&initial.action), move || {
                            action_label(&row.get().2.action)
                        }))
                        .child(
                            text(move || {
                                if let Some(i) = group {
                                    let n = ui.lists.with(|sets| sets[i].lines().count());
                                    t!("more.rules.count", n = n)
                                } else {
                                    row.get().2.target
                                }
                            })
                            .flex_1()
                            .min_w(px(0.))
                            .text_size(px(14.))
                            .text_color(move || theme().foreground),
                        )
                        .child(when(expanded, move || {
                            crate::ui_motion::vector_icon(
                                nsh_icon_lucide::Lucide::ChevronDown,
                                17.,
                                move || theme().muted_foreground,
                            )
                        }))
                        .child(when(
                            move || !expanded(),
                            move || {
                                crate::ui_motion::vector_icon(
                                    nsh_icon_lucide::Lucide::ChevronRight,
                                    17.,
                                    move || theme().muted_foreground,
                                )
                            },
                        )),
                )
                .child(mobile_switch(
                    "mobile-rule-toggle",
                    move || row.get().2.enabled,
                    move || row.get().2.target,
                    move |v| toggle_rule(app, ui, &row.get().2.id, v),
                )),
        )
        .child(when(
            move || ui.sorting.get(),
            move || {
                view()
                    .flex_row()
                    .gap_2()
                    .child(view().flex_1().child(crate::ui::secondary_button(
                        "mobile-rule-move-up",
                        || t!("more.rules.move_up"),
                        move || idx == 0,
                        move || move_rule(app, ui, &row.get().2.id, -1),
                    )))
                    .child(view().flex_1().child(crate::ui::secondary_button(
                        "mobile-rule-move-down",
                        || t!("more.rules.move_down"),
                        move || idx + 1 >= row.get().1,
                        move || move_rule(app, ui, &row.get().2.id, 1),
                    )))
            },
        ))
        .child(when(expanded, move || {
            crate::ui::secondary_button(
                "mobile-rule-add-member",
                move || {
                    t!(
                        "more.rules.add_member",
                        action = action_label(&row.get().2.action)
                    )
                },
                || false,
                move || {
                    crate::rules_edit::open(app, ui, None);
                    ui.draft_action.set(row.get().2.action);
                },
            )
        }))
        .child(each(
            visible,
            |v| v.clone(),
            move |line, _| {
                let value = line.get();
                let (kind, target) = value.split_once(' ').unwrap_or(("", &value));
                nsh_base::button()
                    .test_id("mobile-rule-edit")
                    .w_full()
                    .min_h(px(48.))
                    .flex_row()
                    .gap_2()
                    .items_center()
                    .active(|s| s.bg(move || theme().accent))
                    .on_press(move || {
                        crate::rules_edit::open(app, ui, Some((row.get().2, Some(line.get()))))
                    })
                    .child(
                        text(target.to_owned())
                            .flex_1()
                            .min_w(px(0.))
                            .text_size(px(14.))
                            .text_color(move || theme().foreground),
                    )
                    .child(
                        text(crate::rules_form::label(kind))
                            .text_size(px(12.))
                            .text_color(move || theme().muted_foreground),
                    )
                    .child(crate::ui_motion::vector_icon(
                        nsh_icon_lucide::Lucide::Pencil,
                        16.,
                        move || theme().muted_foreground,
                    ))
            },
        ))
        .child(when(
            move || members.with(|v| v.len() > limit.get()),
            move || {
                crate::ui::secondary_button(
                    "mobile-rule-more",
                    || t!("more.rules.more"),
                    || false,
                    move || limit.set(limit.get() + 16),
                )
            },
        ))
}
