use super::*;

pub(super) fn inspect(state: State) {
    if state.busy.get() {
        return;
    }
    state.trace.set(None);
    state.error.set(None);
    let request = crate::diagnostics::normalize_target(&state.target.get())
        .and_then(|target| Ok((Rules::open()?, target)));
    let (service, target) = match request {
        Ok(pair) => pair,
        Err(err) => {
            state.error.set(Some(err.to_string()));
            return;
        }
    };
    state.tracing.set(true);
    state.busy.set(true);
    let done = state.clone();
    state.task.with(|slot| {
        slot.replace(spawn(async move {
            let result = background(async move { service.inspect(target).await }).await;
            done.busy.set(false);
            done.tracing.set(false);
            match result {
                Ok(Ok(trace)) => done.trace.set(Some(trace)),
                Ok(Err(error)) => done.error.set(Some(error.to_string())),
                Err(error) => done.error.set(Some(error.to_string())),
            }
        }))
    });
}

fn origin(index: usize, local: usize) -> String {
    if index <= local {
        t!("rules.title")
    } else {
        t!("overwrite.slice.route")
    }
}

fn line(label: String, value: String) -> AnyElement {
    view()
        .flex_row()
        .flex_wrap()
        .gap_2()
        .child(
            text(label)
                .text_size(px(12.5))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            text(value)
                .text_size(px(13.))
                .selectable(true)
                .flex_1()
                .min_w(px(180.)),
        )
        .into_element()
}

pub(super) fn card(result: RuleTrace) -> AnyElement {
    let expanded = signal(false);
    let local = result.local_count;
    let route = &result.route;
    let dns = &result.dns;
    let fallback = t!("diagnostics.fallback");
    let source = match route.index {
        Some(i) => format!("#{i} · {} · {}", origin(i, local), route.matched),
        None if !route.matched.is_empty() => route.matched.clone(),
        None => fallback.clone(),
    };
    let dns_match = dns
        .index
        .map(|i| format!("#{i} · {}", dns.matched))
        .unwrap_or_else(|| fallback.clone());
    let detour = if result.dns_detour.is_empty() {
        String::new()
    } else {
        t!("diagnostics.detour", tag = result.dns_detour)
    };
    let path = [dns.via.clone(), result.dns_address, detour]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let uncertain = route.uncertain + dns.uncertain;
    let mut details = vec![];
    if result.skipped_groups > 0 {
        details.push(t!(
            "diagnostics.skipped_groups",
            count = result.skipped_groups.to_string()
        ));
    }
    if uncertain > 0 {
        details.push(t!("diagnostics.uncertain", count = uncertain.to_string()));
    }
    if !result.unavailable.is_empty() {
        details.push(t!(
            "diagnostics.unavailable",
            tags = result.unavailable.join(", ")
        ));
    }
    for (first, later, same) in result.warnings {
        let kind = if same {
            t!("diagnostics.duplicate")
        } else {
            t!("diagnostics.shadowed")
        };
        details.push(format!("#{later} {kind} #{first}"));
    }
    if !result.unused.is_empty() {
        details.push(t!("diagnostics.unused", tags = result.unused.join(", ")));
    }
    let order = result
        .order
        .into_iter()
        .enumerate()
        .map(|(i, label)| format!("#{} · {} · {label}", i + 1, origin(i + 1, local)))
        .collect::<Vec<_>>()
        .join("\n");
    let has_order = !order.is_empty();
    let order = format!("{order}\n{fallback} → {}", result.fallback);
    surface(SurfaceLevel::Card)
        .test_id("diagnostics-routing")
        .p_4()
        .flex_col()
        .gap_3()
        .child(section_title(|| t!("diagnostics.local_title")))
        .child(
            text(t!(
                "diagnostics.local_result",
                outbound = if route.via.is_empty() {
                    t!("diagnostics.no_match")
                } else {
                    route.via.clone()
                }
            ))
            .text_size(px(14.))
            .font_weight(FontWeight::MEDIUM),
        )
        .child(line(
            t!("diagnostics.source"),
            format!("{} · {} · {source}", result.target, result.mode),
        ))
        .child(line(
            t!("diagnostics.dns_path"),
            format!("{path} · {dns_match}"),
        ))
        .child(line(
            t!("diagnostics.live"),
            result.live.unwrap_or_else(|| t!("diagnostics.no_live")),
        ))
        .children(
            details
                .into_iter()
                .map(|v| {
                    text(v)
                        .text_size(px(12.5))
                        .text_color(move || theme().foreground)
                        .selectable(true)
                        .into_element()
                })
                .collect::<Vec<_>>(),
        )
        .child(when(
            move || has_order,
            move || {
                button(ButtonVariant::Outline)
                    .size(ButtonSize::Sm)
                    .test_id("diagnostics-order")
                    .label(move || {
                        if expanded.get() {
                            t!("diagnostics.hide_order")
                        } else {
                            t!("diagnostics.show_order")
                        }
                    })
                    .on_press(move || expanded.set(!expanded.get()))
            },
        ))
        .child(when(
            move || expanded.get(),
            move || {
                text(order.clone())
                    .test_id("diagnostics-order-list")
                    .text_size(px(12.5))
                    .selectable(true)
            },
        ))
        .child(
            text(|| t!("diagnostics.local_hint"))
                .text_size(px(12.))
                .text_color(move || theme().muted_foreground),
        )
        .into_element()
}
