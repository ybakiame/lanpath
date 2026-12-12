use super::*;
use crate::ui::{dialog::sized_form, input::textarea, select::tab_bar};

pub(super) fn refresh(state: &State) {
    if let Ok(snapshot) = RuleSetsService::open().and_then(|s| s.list_snapshot()) {
        state.ruleset_items.set(snapshot.items);
        state.ruleset_groups.set(snapshot.groups);
    }
}

pub(super) fn editor(state: State) -> impl IntoElement {
    dialog(state.lists, state.error, move |rows| {
        state.rules.set(rows);
        state.search.set(String::new());
        refresh(&state);
    })
}
pub(crate) fn dialog(
    open: Signal<Option<usize>>,
    page_error: Signal<Option<String>>,
    on_save: impl Fn(Vec<LocalRule>) + Clone + 'static,
) -> impl IntoElement {
    when(
        move || open.get().is_some(),
        move || {
            let Ok(service) = Rules::open() else {
                page_error.set(Some(t!("subscription.root_unavailable")));
                open.set(None);
                return view().into_element();
            };
            let original = match service.builtin_lists() {
                Ok(text) => text,
                Err(e) => {
                    page_error.set(Some(e.to_string()));
                    open.set(None);
                    return view().into_element();
                }
            };
            let active = signal(open.get().unwrap_or_default());
            let drafts = original.clone().map(signal);
            let error = signal(None::<String>);
            let confirm = signal(false);
            let close = move || open.set(None);
            let before = original.clone();
            let cancel = move || {
                if drafts.map(|d| d.get()) == before {
                    close()
                } else {
                    confirm.set(true)
                }
            };
            let saved = on_save.clone();
            let save = move || match service.save_builtins(&original, drafts.map(|d| d.get())) {
                Ok(rows) => {
                    page_error.set(None);
                    saved(rows);
                    close();
                    show_toast(t!("rules.saved"));
                }
                Err(e) => error.set(Some(e.to_string())),
            };
            let body = scroll().flex_1().min_h(px(0.)).child(
                view()
                    .flex_col()
                    .gap_3()
                    .child(tab_bar(
                        vec![
                            ("builtins-direct", "rules.builtins.direct"),
                            ("builtins-proxy", "rules.builtins.proxy"),
                            ("builtins-block", "rules.builtins.block"),
                        ],
                        active,
                    ))
                    .child(
                        text(|| t!("rules.builtins.hint"))
                            .text_color(move || theme().muted_foreground),
                    )
                    .children(drafts.into_iter().enumerate().map(move |(i, draft)| {
                        when(
                            move || active.get() == i,
                            move || {
                                textarea(draft)
                                    .test_id("builtins-input")
                                    .accessible_name(|| t!("rules.builtins.title"))
                                    .on_change(move |v| draft.set(v))
                            },
                        )
                    }))
                    .child(when(
                        move || error.get().is_some(),
                        move || {
                            text(move || error.get().unwrap_or_default())
                                .text_color(move || theme().destructive)
                        },
                    )),
            );
            let footer = view()
                .flex_row()
                .justify_end()
                .gap_2()
                .child(
                    button(ButtonVariant::Outline)
                        .test_id("builtins-cancel")
                        .label(|| t!("common.cancel"))
                        .on_press(cancel.clone()),
                )
                .child(
                    button(ButtonVariant::Primary)
                        .test_id("builtins-save")
                        .label(|| t!("common.save"))
                        .on_press(save),
                );
            view()
                .child(sized_form(
                    || t!("rules.builtins.title"),
                    (530., 450.),
                    element_ref(),
                    cancel,
                    body,
                    footer,
                ))
                .child(
                    crate::ui::confirm_dialog(move || confirm.get())
                        .title(|| t!("subscription.discard_title"))
                        .description(|| t!("subscription.discard_description"))
                        .destructive()
                        .confirm_label(|| t!("subscription.discard_confirm"))
                        .cancel_label(|| t!("subscription.discard_cancel"))
                        .on_cancel(move || confirm.set(false))
                        .on_confirm(close),
                )
                .into_element()
        },
    )
}

pub(super) fn summary(rule: &LocalRule, items: Signal<Vec<RuleSetRow>>) -> String {
    let Some(i) = crate::rules::builtins::index(&rule.id) else {
        return rule_line(rule);
    };
    let name = crate::rules::builtins::LISTS[i].1;
    let count = items.with(|rows| {
        let entry = &rows.iter().find(|r| r.entry.id == rule.id)?.entry;
        Some(
            crate::rules::builtins::describe(entry)
                .ok()?
                .lines()
                .count(),
        )
    });
    match count {
        Some(count) => t!("rules.builtins.count", name = name, count = count),
        None => rule_line(rule),
    }
}
pub(super) fn matches(rule: &LocalRule, items: Signal<Vec<RuleSetRow>>, query: &str) -> bool {
    crate::rules::builtins::index(&rule.id).is_some()
        && items.with(|rows| {
            rows.iter().any(|r| {
                r.entry.id == rule.id
                    && crate::rules::builtins::describe(&r.entry)
                        .is_ok_and(|text| text.to_lowercase().contains(query))
            })
        })
}
