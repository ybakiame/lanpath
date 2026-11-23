//! 实时连接监控页：读取 Clash API `/connections`，支持搜索过滤、单条/全部断开与一键加规则。

use std::net::IpAddr;
use std::time::{SystemTime, UNIX_EPOCH};

use lanpath_client::rules::{
    LocalRule, RuleAction, RuleAdvancedOptions, RuleMatchType, load_rules, persist_rules,
};
use lanpath_client::{
    ConnectionView, clash_close_all_connections, clash_close_connection, clash_get_connections,
};
use nsh_base::theme;
use nsh_core::prelude::*;
use uuid::Uuid;

use crate::app_state::{MobileState, MobileTab, VpnUiPhase};
use crate::format::format_bytes;
use crate::runtime::run_async_in;
use crate::storage::load_config;
use crate::ui::{
    Tone, card, danger_button, pill, primary_button, secondary_button, show_toast, text_field,
};

#[derive(Clone, Copy)]
struct ConnectionsUiState {
    owner: Owner,
    items: Signal<Vec<ConnectionView>>,
    query: Signal<String>,
    loading: Signal<bool>,
}

pub fn connections_section(app: MobileState) -> AnyElement {
    let ui = ConnectionsUiState {
        owner: Owner::current(),
        items: signal(Vec::new()),
        query: signal(String::new()),
        loading: signal(false),
    };

    effect(move || {
        if app.phase.get() == VpnUiPhase::Connected {
            refresh_connections(app, ui);
        } else {
            ui.items.set(Vec::new());
        }
    });

    view()
        .flex_col()
        .gap_4()
        .child(when(
            move || app.phase.get() != VpnUiPhase::Connected,
            move || {
                card()
                    .test_id("mobile-connections-disconnected")
                    .child(
                        text(|| t!("more.connections.disconnected_title"))
                            .text_size(px(17.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(move || theme().foreground),
                    )
                    .child(
                        text(|| t!("more.connections.disconnected_hint"))
                            .text_size(px(14.0))
                            .text_color(move || theme().muted_foreground),
                    )
                    .child(primary_button(
                        "mobile-connections-go-overview",
                        || t!("nav.overview"),
                        || false,
                        move || app.tab.set(MobileTab::Overview),
                    ))
            },
        ))
        .child(when(
            move || app.phase.get() == VpnUiPhase::Connected,
            move || connected_body(app, ui),
        ))
        .into_element()
}

fn connected_body(app: MobileState, ui: ConnectionsUiState) -> impl IntoElement {
    let filtered = move || {
        let kw = ui.query.get().trim().to_ascii_lowercase();
        let mut list: Vec<ConnectionView> = ui
            .items
            .get()
            .into_iter()
            .filter(|c| {
                if kw.is_empty() {
                    return true;
                }
                c.host.to_ascii_lowercase().contains(&kw)
                    || c.chain.to_ascii_lowercase().contains(&kw)
                    || c.rule.to_ascii_lowercase().contains(&kw)
                    || c.outbound.to_ascii_lowercase().contains(&kw)
            })
            .collect();
        list.truncate(50);
        list
    };

    view()
        .flex_col()
        .gap_3()
        .child(
            card()
                .test_id("mobile-connections-summary")
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            text(|| t!("more.connections.title"))
                                .text_size(px(17.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().foreground),
                        )
                        .child(pill(Tone::Primary, move || {
                            t!(
                                "more.connections.active_count",
                                count = ui.items.get().len()
                            )
                        })),
                )
                .child(
                    text(move || {
                        let list = ui.items.get();
                        let up: u64 = list.iter().map(|c| c.upload).sum();
                        let down: u64 = list.iter().map(|c| c.download).sum();
                        format!("↑ {}  ·  ↓ {}", format_bytes(up), format_bytes(down))
                    })
                    .text_size(px(14.0))
                    .text_color(move || theme().muted_foreground),
                )
                .child(text_field(
                    "mobile-connections-search",
                    ui.query,
                    || t!("more.connections.search_placeholder"),
                    false,
                ))
                .child(
                    view()
                        .flex_row()
                        .gap_2()
                        .child(view().flex_1().child(secondary_button(
                            "mobile-connections-refresh",
                            || t!("common.refresh"),
                            move || ui.loading.get(),
                            move || refresh_connections(app, ui),
                        )))
                        .child(view().flex_1().child(danger_button(
                            "mobile-connections-close-all",
                            || t!("more.connections.close_all"),
                            move || ui.items.get().is_empty(),
                            move || close_all(app, ui),
                        ))),
                ),
        )
        .child(when(
            move || ui.items.get().is_empty() && !ui.loading.get(),
            || {
                card().child(
                    text(|| t!("more.connections.empty"))
                        .text_size(px(14.0))
                        .text_color(move || theme().muted_foreground),
                )
            },
        ))
        .child(each(
            filtered,
            |conn| conn.id.clone(),
            move |conn_sig, _| connection_card(app, ui, conn_sig),
        ))
}

fn connection_card(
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
                    move || quick_rule(app, &c_direct, RuleAction::Direct),
                )))
                .child(view().flex_1().child(secondary_button(
                    "mobile-conn-quick-proxy",
                    || t!("more.rules.action_proxy"),
                    || false,
                    move || quick_rule(app, &c_proxy, RuleAction::Proxy),
                )))
                .child(view().flex_1().child(secondary_button(
                    "mobile-conn-quick-reject",
                    || t!("more.rules.action_reject"),
                    || false,
                    move || quick_rule(app, &c_reject, RuleAction::Reject),
                )))
                .child(danger_button(
                    "mobile-conn-close",
                    || t!("more.connections.close_one"),
                    || false,
                    move || close_one(app, ui, id_close.clone()),
                )),
        )
}

fn refresh_connections(app: MobileState, ui: ConnectionsUiState) {
    if ui.loading.get() {
        return;
    }
    ui.loading.set(true);
    let root = app.data_dir();
    run_async_in(
        ui.owner,
        async move {
            let cfg = load_config(&root)?;
            clash_get_connections(cfg.clash_api_port, &cfg.clash_api_secret).await
        },
        move |res| {
            ui.loading.set(false);
            match res {
                Ok(list) => ui.items.set(list),
                Err(err) => show_toast(err.to_string()),
            }
        },
    );
}

fn close_one(app: MobileState, ui: ConnectionsUiState, id: String) {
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
                refresh_connections(app, ui);
            }
            Err(err) => {
                haptic(Haptic::Notification(HapticNotification::Error));
                show_toast(err.to_string());
            }
        },
    );
}

fn close_all(app: MobileState, ui: ConnectionsUiState) {
    let root = app.data_dir();
    run_async_in(
        ui.owner,
        async move {
            let cfg = load_config(&root)?;
            clash_close_all_connections(cfg.clash_api_port, &cfg.clash_api_secret).await
        },
        move |res| match res {
            Ok(()) => {
                ui.items.set(Vec::new());
                haptic(Haptic::Notification(HapticNotification::Success));
                show_toast(t!("more.connections.toast.closed_all"));
            }
            Err(err) => {
                haptic(Haptic::Notification(HapticNotification::Error));
                show_toast(err.to_string());
            }
        },
    );
}

fn quick_rule(app: MobileState, conn: &ConnectionView, action: RuleAction) {
    let raw_target = if !conn.target.is_empty() {
        conn.target.trim().to_owned()
    } else if !conn.destination_ip.is_empty() {
        conn.destination_ip.trim().to_owned()
    } else {
        conn.host.split(':').next().unwrap_or("").trim().to_owned()
    };
    if raw_target.is_empty() {
        show_toast(t!("more.rules.toast.invalid"));
        return;
    }
    let (match_type, target) = match raw_target.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => (RuleMatchType::IpCidr, format!("{ip}/32")),
        Ok(IpAddr::V6(ip)) => (RuleMatchType::IpCidr, format!("{ip}/128")),
        Err(_) => (RuleMatchType::Domain, raw_target),
    };
    let mut rules = load_rules(&app.data_dir()).unwrap_or_default();
    if rules
        .iter()
        .any(|r| r.match_type == match_type && r.target == target && r.action == action)
    {
        show_toast(t!("more.connections.toast.rule_exists", target = target));
        return;
    }
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let min_order = rules.iter().map(|r| r.sort_order).min().unwrap_or(0);
    rules.insert(
        0,
        LocalRule {
            id: Uuid::new_v4().to_string(),
            name: String::new(),
            enabled: true,
            match_type,
            target: target.clone(),
            action,
            advanced: RuleAdvancedOptions::default(),
            note: String::new(),
            created_at: now_secs,
            sort_order: min_order.saturating_sub(1),
            builtin: false,
        },
    );
    match persist_rules(&app.data_dir(), &rules) {
        Ok(()) => {
            haptic(Haptic::Notification(HapticNotification::Success));
            show_toast(t!("more.connections.toast.rule_added", target = target));
        }
        Err(err) => {
            haptic(Haptic::Notification(HapticNotification::Error));
            show_toast(err.to_string());
        }
    }
}
