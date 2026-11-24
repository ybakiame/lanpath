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
use crate::ui::{Tone, card, danger_button, pill, secondary_button, show_toast};

pub fn connection_card(
    app: MobileState,
    ui: ConnectionsUiState,
    conn_sig: ReadSignal<ConnectionView>,
) -> impl IntoElement {
    let c = conn_sig.get();
    let id_close = c.id.clone();
    let c_direct = c.clone();
    let c_proxy = c.clone();
    let c_reject = c;

    card()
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
                    .text_size(px(15.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || theme().foreground),
                )
                .child(pill(Tone::Neutral, move || {
                    conn_sig.get().network.to_ascii_uppercase()
                })),
        )
        .child(
            text(move || {
                let cur = conn_sig.get();
                let rule_part = if cur.rule_payload.is_empty() {
                    cur.rule
                } else {
                    format!("{}({})", cur.rule, cur.rule_payload)
                };
                format!(
                    "{} · {} · ↑{} ↓{}",
                    cur.chain,
                    rule_part,
                    format_bytes(cur.upload),
                    format_bytes(cur.download)
                )
            })
            .text_size(px(12.5))
            .text_color(move || theme().muted_foreground),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(secondary_button(
                    "mobile-conn-quick-direct",
                    || t!("more.rules.action_direct"),
                    || false,
                    move || run_quick_rule(app, &c_direct, RuleAction::Direct),
                )))
                .child(view().flex_1().child(secondary_button(
                    "mobile-conn-quick-proxy",
                    || t!("more.rules.action_proxy"),
                    || false,
                    move || run_quick_rule(app, &c_proxy, RuleAction::Proxy),
                )))
                .child(view().flex_1().child(secondary_button(
                    "mobile-conn-quick-reject",
                    || t!("more.rules.action_reject"),
                    || false,
                    move || run_quick_rule(app, &c_reject, RuleAction::Reject),
                )))
                .child(when(
                    move || ui.tab.get() == ConnTab::Active,
                    move || {
                        let id = id_close.clone();
                        danger_button(
                            "mobile-conn-close",
                            || t!("more.connections.close_one"),
                            || false,
                            move || close_one(app, ui, id.clone()),
                        )
                    },
                )),
        )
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
        200,
    )
    .into_iter()
    .map(|c| c.id)
    .collect();
    if targets.is_empty() {
        return;
    }
    let root = app.data_dir();
    run_async_in(
        ui.owner,
        async move {
            let cfg = load_config(&root)?;
            let mut closed = 0usize;
            for id in targets {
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
                haptic(Haptic::Notification(HapticNotification::Success));
                show_toast(t!("more.connections.toast.closed_filtered", count = count));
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
                show_toast(t!("more.connections.toast.closed_all"));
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
                show_toast(t!("more.connections.toast.cleared"));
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
