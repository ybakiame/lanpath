//! Saved policy is an estimate. Live traffic is shown separately.
use crate::{
    app_state::MobileState,
    policy,
    runtime::run_async_in,
    ui::{card, primary_button, text_field},
};
use lanpath_client::rules::{
    syntax::normalize_domain,
    trace::{Decision, RuleTrace},
};
use nsh_base::theme;
use nsh_core::prelude::*;

fn decision(d: &Decision) -> String {
    let via = if d.via.is_empty() {
        t!("more.diagnostics.unknown")
    } else {
        d.via.clone()
    };
    let source = if let Some(n) = d.index {
        format!("#{n} · {}", d.matched)
    } else if d.matched.is_empty() {
        t!("more.diagnostics.fallback")
    } else {
        d.matched.clone()
    };
    let note = if d.uncertain > 0 {
        t!("more.diagnostics.uncertain", n = d.uncertain)
    } else {
        String::new()
    };
    format!("{via} · {source}{note}")
}
fn summary(trace: RuleTrace) -> String {
    let mut lines = vec![
        t!(
            "more.diagnostics.route_estimate",
            via = decision(&trace.route)
        ),
        t!("more.diagnostics.dns_estimate", via = decision(&trace.dns)),
    ];
    if !trace.dns_address.is_empty() {
        lines.push(
            [trace.dns_address, trace.dns_detour]
                .into_iter()
                .filter(|v| !v.is_empty())
                .collect::<Vec<_>>()
                .join(" · "),
        );
    }
    if let Some(live) = trace.live {
        lines.push(t!("more.diagnostics.live", via = live));
    }
    for (first, later, same) in trace.warnings {
        lines.push(if same {
            t!("more.diagnostics.duplicate", a = first, b = later)
        } else {
            t!("more.diagnostics.conflict", a = first, b = later)
        });
    }
    if !trace.unavailable.is_empty() {
        lines.push(t!(
            "more.diagnostics.unavailable",
            tags = trace.unavailable.join(", ")
        ))
    }
    if !trace.unused.is_empty() {
        lines.push(t!(
            "more.diagnostics.unused",
            tags = trace.unused.join(", ")
        ))
    }
    if trace.skipped_groups > 0 {
        lines.push(t!("more.diagnostics.skipped", n = trace.skipped_groups))
    }
    lines.join("\n")
}
pub(crate) fn card_for(app: MobileState) -> AnyElement {
    let owner = Owner::current();
    let input = signal(String::new());
    let busy = signal(false);
    let result = signal(None::<(String, String)>);
    let visible =
        computed(move || result.with(|r| r.as_ref().is_some_and(|(key, _)| *key == input.get())));
    card()
        .gap_2()
        .child(
            text(|| t!("more.diagnostics.domain"))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(text_field(
            "mobile-domain-target",
            input,
            || "www.example.com".to_string(),
            false,
        ))
        .child(primary_button(
            "mobile-domain-check",
            move || {
                if busy.get() {
                    t!("common.loading")
                } else {
                    t!("more.diagnostics.check_domain")
                }
            },
            move || busy.get() || input.with(|s| s.trim().is_empty()),
            move || {
                let key = input.get();
                let Ok(target) = normalize_domain(&key) else {
                    result.set(Some((key, t!("more.diagnostics.invalid_domain"))));
                    return;
                };
                busy.set(true);
                result.set(None);
                run_async_in(owner, policy::inspect(app.data_dir(), target), move |res| {
                    busy.set(false);
                    result.set(Some((
                        key,
                        res.map(summary).unwrap_or_else(|e| e.to_string()),
                    )));
                })
            },
        ))
        .child(when(
            move || visible.get(),
            move || {
                text(move || {
                    result.with(|r| r.as_ref().map(|(_, s)| s.clone()).unwrap_or_default())
                })
                .test_id("mobile-domain-result")
                .selectable(true)
                .text_size(px(13.0))
                .text_color(move || theme().foreground)
            },
        ))
        .into_element()
}
