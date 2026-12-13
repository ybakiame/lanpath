//! 连接监控页的卡片组件与异步关闭/清理动作。

use lanpath_client::rules::RuleAction;
use lanpath_client::{ConnectionView, clash_close_all_connections, clash_close_connection};
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::app_state::{MobileState, VpnUiPhase};
use crate::connections_logic::{ConnTab, filter_and_sort, quick_add_rule};
use crate::connections_view::ConnectionsUiState;
use crate::format::format_bytes;
use crate::runtime::run_async_in;
use crate::storage::load_config;
use crate::telemetry;
use crate::ui::{Tone, card, pill, show_toast};
use crate::ui_compact::compact_action;

pub fn connection_card(
    app: MobileState,
    ui: ConnectionsUiState,
    conn_sig: ReadSignal<ConnectionView>,
) -> impl IntoElement {
    let expanded = signal(false);
    card()
        .p(px(12.0))
        .gap(px(8.0))
        .child(
            nsh_base::button()
                .test_id("mobile-conn-details")
                .flex_col()
                .gap_1()
                .w_full()
                .min_h(px(48.))
                .active(|s| s.bg(move || theme().accent))
                .on_press(move || expanded.set(!expanded.get()))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            text(move || {
                                let cur = conn_sig.get();
                                if cur.host.is_empty() {
                                    cur.destination_ip
                                } else {
                                    cur.host
                                }
                            })
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(move || theme().foreground)
                            .truncate(),
                        )
                        .child(pill(Tone::Neutral, move || {
                            conn_sig.get().network.to_ascii_uppercase()
                        })),
                )
                .child(
                    text(move || {
                        conn_sig.with(|c| {
                            let route = if c.chain.is_empty() {
                                &c.outbound
                            } else {
                                &c.chain
                            };
                            [route.as_str(), c.rule.as_str()]
                                .into_iter()
                                .filter(|v| !v.is_empty())
                                .collect::<Vec<_>>()
                                .join(" · ")
                        })
                    })
                    .text_size(px(13.0))
                    .text_color(move || theme().muted_foreground)
                    .truncate(),
                )
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            text(move || {
                                conn_sig.with(|c| {
                                    format!(
                                        "↓ {}   ↑ {}",
                                        format_bytes(c.download),
                                        format_bytes(c.upload)
                                    )
                                })
                            })
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(
                            text(move || {
                                if expanded.get() {
                                    t!("more.connections.collapse")
                                } else {
                                    t!("more.connections.details")
                                }
                            })
                            .text_color(move || theme().primary)
                            .text_size(px(13.)),
                        ),
                ),
        )
        .child(when(
            move || expanded.get(),
            move || {
                view()
                    .p_2()
                    .rounded(move || theme().radius)
                    .bg(move || theme().muted)
                    .child(
                        text(move || conn_sig.with(connection_details))
                            .selectable(true)
                            .text_size(px(13.0)),
                    )
            },
        ))
        .child(when(
            move || expanded.get(),
            move || {
                view()
                    .flex_col()
                    .gap_2()
                    .child(
                        text(|| t!("more.connections.add_rule"))
                            .text_color(move || theme().muted_foreground)
                            .text_size(px(12.)),
                    )
                    .child(
                        view()
                            .flex_row()
                            .gap(px(6.0))
                            .child(view().flex_1().child(compact_action(
                                "mobile-conn-quick-direct",
                                Tone::Neutral,
                                || t!("more.rules.action_direct"),
                                || false,
                                move || run_quick_rule(app, &conn_sig.get(), RuleAction::Direct),
                            )))
                            .child(view().flex_1().child(compact_action(
                                "mobile-conn-quick-proxy",
                                Tone::Neutral,
                                || t!("more.rules.action_proxy"),
                                || false,
                                move || run_quick_rule(app, &conn_sig.get(), RuleAction::Proxy),
                            )))
                            .child(view().flex_1().child(compact_action(
                                "mobile-conn-quick-reject",
                                Tone::Neutral,
                                || t!("more.rules.action_reject"),
                                || false,
                                move || run_quick_rule(app, &conn_sig.get(), RuleAction::Reject),
                            ))),
                    )
                    .child(when(
                        move || ui.tab.get() == ConnTab::Active,
                        move || {
                            compact_action(
                                "mobile-conn-close",
                                Tone::Danger,
                                || t!("more.connections.close_one"),
                                || false,
                                move || close_one(app, ui, conn_sig.get().id),
                            )
                        },
                    ))
            },
        ))
}

fn connection_details(c: &ConnectionView) -> String {
    let mut fields = Vec::new();
    if !c.host.is_empty() {
        fields.push(c.host.clone());
    }
    if !c.destination_ip.is_empty() && c.destination_ip != c.host {
        fields.push(format!("IP  {}", c.destination_ip));
    }
    if !c.process.is_empty() {
        fields.push(t!("more.connections.process", value = c.process));
    }
    let path = if c.chain.is_empty() {
        &c.outbound
    } else {
        &c.chain
    };
    if !path.is_empty() {
        fields.push(t!("more.connections.path", value = path));
    }
    let rule = [c.rule.as_str(), c.rule_payload.as_str()]
        .into_iter()
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    if !rule.is_empty() {
        fields.push(t!("more.connections.rule", value = rule));
    }
    fields.join("\n")
}

pub fn refresh_snapshot(app: MobileState, ui: ConnectionsUiState) {
    if ui.loading.get() {
        return;
    }
    ui.loading.set(true);
    let root = app.data_dir();
    let running = app.phase.get() == VpnUiPhase::Connected;
    run_async_in(
        ui.owner,
        async move { telemetry::connections_snapshot(&root, running).await },
        move |snap| {
            ui.loading.set(false);
            ui.initialized.set(true);
            ui.active.set(snap.active);
            ui.closed.set(snap.closed);
            ui.upload_total.set(snap.upload_total);
            ui.download_total.set(snap.download_total);
        },
    );
}

pub fn close_one(app: MobileState, ui: ConnectionsUiState, id: String) {
    let root = app.data_dir();
    run_async_in(
        ui.owner,
        async move {
            let cfg = load_config(&root)?;
            clash_close_connection(cfg.clash_api_port, &cfg.clash_api_secret, &id).await
        },
        move |res| match res {
            Ok(()) => {
                haptic(Haptic::Selection);
                refresh_snapshot(app, ui);
            }
            Err(err) => {
                haptic(Haptic::Notification(HapticNotification::Error));
                show_toast(err.to_string());
            }
        },
    );
}

pub fn close_filtered(app: MobileState, ui: ConnectionsUiState) {
    let targets: Vec<String> = filter_and_sort(
        &ui.active.get(),
        &ui.query.get(),
        &ui.outbound_filter.get(),
        ui.sort.get(),
        usize::MAX,
    )
    .into_iter()
    .map(|c| c.id)
    .collect();
    let total = targets.len();
    if targets.is_empty() {
        return;
    }
    let root = app.data_dir();
    run_async_in(
        ui.owner,
        async move {
            let cfg = load_config(&root)?;
            let mut closed = 0usize;
            for id in targets.into_iter().take(200) {
                if clash_close_connection(cfg.clash_api_port, &cfg.clash_api_secret, &id)
                    .await
                    .is_ok()
                {
                    closed += 1;
                }
            }
            Ok::<usize, lanpath_common::LanpathError>(closed)
        },
        move |res| match res {
            Ok(count) => {
                if count == total {
                    haptic(Haptic::Selection);
                } else {
                    haptic(Haptic::Notification(HapticNotification::Warning));
                    show_toast(t!(
                        "more.connections.toast.closed_filtered",
                        count = count,
                        total = total
                    ));
                }
                refresh_snapshot(app, ui);
            }
            Err(err) => {
                haptic(Haptic::Notification(HapticNotification::Error));
                show_toast(err.to_string());
            }
        },
    );
}

pub fn close_all(app: MobileState, ui: ConnectionsUiState) {
    let root = app.data_dir();
    run_async_in(
        ui.owner,
        async move {
            let cfg = load_config(&root)?;
            clash_close_all_connections(cfg.clash_api_port, &cfg.clash_api_secret).await
        },
        move |res| match res {
            Ok(()) => {
                ui.active.set(Vec::new());
                haptic(Haptic::Notification(HapticNotification::Success));
                refresh_snapshot(app, ui);
            }
            Err(err) => {
                haptic(Haptic::Notification(HapticNotification::Error));
                show_toast(err.to_string());
            }
        },
    );
}

pub fn clear_history(app: MobileState, ui: ConnectionsUiState) {
    let root = app.data_dir();
    run_async_in(
        ui.owner,
        async move { telemetry::clear_history(&root).await },
        move |res| match res {
            Ok(()) => {
                ui.closed.set(Vec::new());
                app.refresh_traffic_db();
                haptic(Haptic::Notification(HapticNotification::Success));
            }
            Err(err) => {
                haptic(Haptic::Notification(HapticNotification::Error));
                show_toast(err.to_string());
            }
        },
    );
}

fn run_quick_rule(app: MobileState, conn: &ConnectionView, action: RuleAction) {
    match quick_add_rule(&app.data_dir(), conn, action) {
        Ok((target, true)) => {
            show_toast(t!("more.connections.toast.rule_exists", target = target));
        }
        Ok((target, false)) => {
            haptic(Haptic::Notification(HapticNotification::Success));
            show_toast(t!("more.connections.toast.rule_added", target = target));
        }
        Err(err) => {
            haptic(Haptic::Notification(HapticNotification::Error));
            show_toast(err.to_string());
        }
    }
}
