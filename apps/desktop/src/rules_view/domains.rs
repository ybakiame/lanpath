use super::*;
use crate::ui::{dialog::sized_form, input::textarea, select::tab_bar};

pub(super) fn refresh(state: &State) {
    if let Ok(snapshot) = RuleSetsService::open().and_then(|s| s.list_snapshot()) {
        state.ruleset_items.set(snapshot.items);
        state.ruleset_groups.set(snapshot.groups);
    }
}

pub(super) fn editor(state: State) -> impl IntoElement {
    let open = state.lists;
    when(
        move || open.get().is_some(),
        move || {
            let Some(service) = state.service.clone() else {
                open.set(None);
                return view().into_element();
            };
            let original = match service.domain_lists() {
                Ok(text) => text,
                Err(e) => {
                    state.error.set(Some(e.to_string()));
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
            let page = state.clone();
            let save = move || match service.save_domains(&original, drafts.map(|d| d.get())) {
                Ok(rows) => {
                    page.rules.set(rows);
                    page.search.set(String::new());
                    page.error.set(None);
                    refresh(&page);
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
                            ("domains-direct", "rules.domains.direct"),
                            ("domains-proxy", "rules.domains.proxy"),
                            ("domains-block", "rules.domains.block"),
                        ],
                        active,
                    ))
                    .child(
                        text(|| t!("rules.domains.hint"))
                            .text_color(move || theme().muted_foreground),
                    )
                    .children(drafts.into_iter().enumerate().map(move |(i, draft)| {
                        when(
                            move || active.get() == i,
                            move || {
                                textarea(draft)
                                    .test_id("domains-input")
                                    .accessible_name(|| t!("rules.domains.title"))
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
                        .test_id("domains-cancel")
                        .label(|| t!("common.cancel"))
                        .on_press(cancel.clone()),
                )
                .child(
                    button(ButtonVariant::Primary)
                        .test_id("domains-save")
                        .label(|| t!("common.save"))
                        .on_press(save),
                );
            view()
                .child(sized_form(
                    || t!("rules.domains.title"),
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
    let Some(i) = crate::rules::domains::index(&rule.id) else {
        return rule_line(rule);
    };
    let name = crate::rules::domains::LISTS[i].1;
    let count = items.with(|rows| {
        let entry = &rows.iter().find(|r| r.entry.id == rule.id)?.entry;
        let lanpath_client::rulesets::RuleSetSource::Manual { content } = &entry.source else {
            return None;
        };
        let json: serde_json::Value = serde_json::from_str(content).ok()?;
        Some(json["rules"][0]["domain_suffix"].as_array()?.len())
    });
    match count {
        Some(count) => t!("rules.domains.count", name = name, count = count),
        None => rule_line(rule),
    }
}
pub(super) fn matches(rule: &LocalRule, items: Signal<Vec<RuleSetRow>>, query: &str) -> bool {
    crate::rules::domains::index(&rule.id).is_some() && items.with(|rows|rows.iter().any(|r|r.entry.id==rule.id && matches!(&r.entry.source,lanpath_client::rulesets::RuleSetSource::Manual{content} if content.contains(query))))
}
