//! 移动端诊断自检页：检查订阅缓存、规则与规则集、覆写切片、配置合成、VPN 与 Clash API 连通性。

use std::path::Path;

use lanpath_client::rules::load_rules;
use lanpath_client::rulesets::RuleSetStore;
use lanpath_client::singbox_overwrite::{SingboxOverwriteStore, SingboxSliceKind};
use lanpath_client::{SubscriptionStore, clash_get_proxies};
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::app_state::MobileState;
use crate::platform::{VpnStatus, current_platform};
use crate::runtime::run_async_in;
use crate::storage::load_config;
use crate::ui::{Tone, card, pill, primary_button, secondary_button, show_toast};
use crate::vpn_service;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CheckTitle {
    Sub,
    Rules,
    Overwrite,
    Compose,
    Vpn,
    Notify,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum BadgeKind {
    Ok,
    Warn,
    Fail,
    Disconnected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum DetailKind {
    Plain(String),
    Subscription(String, usize),
    Rules(usize, usize, usize),
    Customized(String),
    Composed(usize, usize, u16),
    Connected(String, usize, u16),
    Stopped(String),
    NoSubscription,
    OverwriteDefault,
    NotifyGranted,
    NotifyHint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CheckItem {
    id: &'static str,
    title: CheckTitle,
    detail: DetailKind,
    badge: BadgeKind,
}

#[derive(Clone, Copy)]
struct DiagUiState {
    owner: Owner,
    items: Signal<Vec<CheckItem>>,
    running: Signal<bool>,
}

pub fn diagnostics_section(app: MobileState) -> AnyElement {
    let ui = DiagUiState {
        owner: Owner::current(),
        items: signal(Vec::new()),
        running: signal(false),
    };

    effect(move || {
        if ui.items.get().is_empty() && !ui.running.get() {
            run_self_check(app, ui);
        }
    });

    let expanded = signal(false);
    let visible = computed(move || {
        let mut items = ui.items.get();
        items.retain(|i| expanded.get() || i.badge != BadgeKind::Ok);
        items.sort_by_key(|i| match i.badge {
            BadgeKind::Fail => 0,
            BadgeKind::Warn => 1,
            BadgeKind::Disconnected => 2,
            BadgeKind::Ok => 3,
        });
        items
    });
    let counts = computed(move || {
        ui.items.with(|items| {
            let mut result = [0usize; 4];
            for item in items {
                result[match item.badge {
                    BadgeKind::Ok => 0,
                    BadgeKind::Warn => 1,
                    BadgeKind::Fail => 2,
                    BadgeKind::Disconnected => 3,
                }] += 1;
            }
            result
        })
    });
    view()
        .flex_col()
        .gap_3()
        .child(
            card()
                .test_id("mobile-diagnostics-header")
                .child(
                    text(|| t!("more.diagnostics.title"))
                        .text_size(px(17.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(move || {
                        if ui.running.get() || ui.items.with(Vec::is_empty) {
                            return t!("more.diagnostics.hint");
                        }
                        let [ok, warn, fail, offline] = counts.get();
                        t!(
                            "more.diagnostics.summary",
                            ok = ok,
                            warn = warn,
                            fail = fail,
                            offline = offline
                        )
                    })
                    .test_id("mobile-diag-summary")
                    .text_size(px(13.5))
                    .text_color(move || theme().muted_foreground),
                )
                .child(
                    view()
                        .flex_row()
                        .gap_2()
                        .child(view().flex_1().child(primary_button(
                            "mobile-diag-run",
                            move || {
                                if ui.running.get() {
                                    t!("common.loading")
                                } else {
                                    t!("more.diagnostics.run")
                                }
                            },
                            move || ui.running.get(),
                            move || run_self_check(app, ui),
                        )))
                        .child(view().flex_1().child(secondary_button(
                            "mobile-diag-export",
                            || t!("more.logs.export"),
                            || false,
                            || match current_platform().export_logs() {
                                Ok(path) => {
                                    haptic(Haptic::Notification(HapticNotification::Success));
                                    show_toast(t!("more.logs.toast.exported", path = path));
                                }
                                Err(err) => {
                                    haptic(Haptic::Notification(HapticNotification::Error));
                                    show_toast(err.to_string());
                                }
                            },
                        ))),
                ),
        )
        .child(when(
            move || counts.get()[0] > 0,
            move || {
                secondary_button(
                    "mobile-diag-toggle",
                    move || {
                        if expanded.get() {
                            t!("more.diagnostics.hide_ok")
                        } else {
                            t!("more.diagnostics.show_ok", count = counts.get()[0])
                        }
                    },
                    || false,
                    move || expanded.set(!expanded.get()),
                )
            },
        ))
        .child(each(
            visible,
            |item| (item.id, item.badge),
            |item_sig, _| {
                let tone = match item_sig.get().badge {
                    BadgeKind::Ok => Tone::Success,
                    BadgeKind::Warn => Tone::Warning,
                    BadgeKind::Fail => Tone::Danger,
                    BadgeKind::Disconnected => Tone::Neutral,
                };
                card()
                    .when(tone == Tone::Danger, |card| {
                        card.border_color(move || theme().destructive.opacity(0.6))
                    })
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                text(move || title_text(item_sig.get().title))
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .text_size(px(15.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(move || theme().foreground),
                            )
                            .child(pill(tone, move || badge_text(item_sig.get().badge))),
                    )
                    .child(
                        text(move || detail_text(&item_sig.get().detail))
                            .selectable(true)
                            .text_size(px(13.0))
                            .text_color(move || theme().muted_foreground),
                    )
            },
        ))
        .child(crate::domain_check::card_for(app))
        .into_element()
}

fn run_self_check(app: MobileState, ui: DiagUiState) {
    if ui.running.get() {
        return;
    }
    ui.running.set(true);
    let root = app.data_dir();
    let status = current_platform().vpn_status();
    run_async_in(
        ui.owner,
        async move { collect_checks(&root, status).await },
        move |results| {
            ui.running.set(false);
            ui.items.set(results);
            haptic(Haptic::Selection);
        },
    );
}

/// 仅采集纯数据，不在 tokio 后台线程调用依赖 NSH 线程局部状态的 `t!()`。
async fn collect_checks(root: &Path, status: VpnStatus) -> Vec<CheckItem> {
    let mut out = Vec::with_capacity(6);

    // 1. 订阅与节点缓存
    let cfg = load_config(root).unwrap_or_default();
    let sub_store = SubscriptionStore::new(root.to_path_buf());
    let subs = sub_store.load().unwrap_or_default();
    let active_sub = cfg
        .active_subscription_id
        .and_then(|id| subs.iter().find(|s| s.id == id))
        .or_else(|| subs.iter().find(|s| s.enabled));
    match active_sub {
        Some(sub) => {
            let nodes = sub_store
                .load_cached_content(sub.id)
                .map_or(0, |c| c.singbox_nodes.len());
            out.push(CheckItem {
                id: "sub",
                title: CheckTitle::Sub,
                detail: DetailKind::Subscription(sub.name.clone(), nodes),
                badge: if nodes > 0 {
                    BadgeKind::Ok
                } else {
                    BadgeKind::Warn
                },
            });
        }
        None => out.push(CheckItem {
            id: "sub",
            title: CheckTitle::Sub,
            detail: DetailKind::NoSubscription,
            badge: BadgeKind::Warn,
        }),
    }

    // 2. 规则与规则集
    let rules_count = load_rules(root)
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.enabled)
        .count();
    let rs_store = RuleSetStore::new(root.to_path_buf());
    let rs_items = rs_store.load().unwrap_or_default();
    let rs_cached = rs_items
        .iter()
        .filter(|e| rs_store.has_backing_file(e))
        .count();
    out.push(CheckItem {
        id: "rules",
        title: CheckTitle::Rules,
        detail: DetailKind::Rules(rules_count, rs_cached, rs_items.len()),
        badge: if rs_items.len() == rs_cached {
            BadgeKind::Ok
        } else {
            BadgeKind::Warn
        },
    });

    // 3. 覆写切片状态
    let ow_store = SingboxOverwriteStore::new(root.to_path_buf());
    let bundle = ow_store.load_bundle_resilient();
    let customized: Vec<&str> = SingboxSliceKind::ALL
        .into_iter()
        .filter(|k| bundle.is_slice_customized(*k))
        .map(SingboxSliceKind::id)
        .collect();
    out.push(CheckItem {
        id: "overwrite",
        title: CheckTitle::Overwrite,
        detail: if !bundle.warnings.is_empty() {
            DetailKind::Plain(bundle.warnings.join("; "))
        } else if customized.is_empty() {
            DetailKind::OverwriteDefault
        } else {
            DetailKind::Customized(customized.join(", "))
        },
        badge: if bundle.warnings.is_empty() {
            BadgeKind::Ok
        } else {
            BadgeKind::Warn
        },
    });

    // 4. 配置合成实测
    match vpn_service::compose_active_singbox_config(root).await {
        Ok(composed) => out.push(CheckItem {
            id: "compose",
            title: CheckTitle::Compose,
            detail: DetailKind::Composed(
                composed.config_json.len(),
                composed.node_count,
                composed.clash_api_port,
            ),
            badge: BadgeKind::Ok,
        }),
        Err(err) => out.push(CheckItem {
            id: "compose",
            title: CheckTitle::Compose,
            detail: DetailKind::Plain(err.to_string()),
            badge: BadgeKind::Fail,
        }),
    }

    // 5. VPN 与 Clash API
    if status.running {
        match clash_get_proxies(cfg.clash_api_port, &cfg.clash_api_secret).await {
            Ok(snap) => out.push(CheckItem {
                id: "vpn",
                title: CheckTitle::Vpn,
                detail: DetailKind::Connected(
                    status.core_version,
                    snap.groups.len(),
                    cfg.clash_api_port,
                ),
                badge: BadgeKind::Ok,
            }),
            Err(err) => out.push(CheckItem {
                id: "vpn",
                title: CheckTitle::Vpn,
                detail: DetailKind::Plain(err.to_string()),
                badge: BadgeKind::Warn,
            }),
        }
    } else {
        out.push(CheckItem {
            id: "vpn",
            title: CheckTitle::Vpn,
            detail: status
                .last_error
                .map(DetailKind::Plain)
                .unwrap_or(DetailKind::Stopped(status.core_version)),
            badge: BadgeKind::Disconnected,
        });
    }

    // 6. 通知权限
    out.push(CheckItem {
        id: "notify",
        title: CheckTitle::Notify,
        detail: if status.notification_granted {
            DetailKind::NotifyGranted
        } else {
            DetailKind::NotifyHint
        },
        badge: if status.notification_granted {
            BadgeKind::Ok
        } else {
            BadgeKind::Warn
        },
    });

    out
}

fn title_text(title: CheckTitle) -> String {
    match title {
        CheckTitle::Sub => t!("more.diagnostics.check_sub"),
        CheckTitle::Rules => t!("more.diagnostics.check_rules"),
        CheckTitle::Overwrite => t!("more.diagnostics.check_overwrite"),
        CheckTitle::Compose => t!("more.diagnostics.check_compose"),
        CheckTitle::Vpn => t!("more.diagnostics.check_vpn"),
        CheckTitle::Notify => t!("more.diagnostics.check_notify"),
    }
}

fn badge_text(badge: BadgeKind) -> String {
    match badge {
        BadgeKind::Ok => t!("more.diagnostics.ok"),
        BadgeKind::Warn => t!("more.diagnostics.warn"),
        BadgeKind::Fail => t!("more.diagnostics.fail"),
        BadgeKind::Disconnected => t!("overview.status.disconnected"),
    }
}

fn detail_text(detail: &DetailKind) -> String {
    match detail {
        DetailKind::Plain(text) => text.clone(),
        DetailKind::Subscription(name, nodes) => {
            t!("more.diagnostics.subscription", name = name, nodes = nodes)
        }
        DetailKind::Rules(rules, cached, total) => t!(
            "more.diagnostics.rules",
            rules = rules,
            cached = cached,
            total = total
        ),
        DetailKind::Customized(names) => t!("more.diagnostics.customized", names = names),
        DetailKind::Composed(bytes, nodes, port) => t!(
            "more.diagnostics.composed",
            bytes = bytes,
            nodes = nodes,
            port = port
        ),
        DetailKind::Connected(version, groups, port) => t!(
            "more.diagnostics.connected",
            version = version,
            groups = groups,
            port = port
        ),
        DetailKind::Stopped(version) => t!("more.diagnostics.stopped", version = version),
        DetailKind::NoSubscription => t!("overview.active_sub.none"),
        DetailKind::OverwriteDefault => t!("more.overwrite.default"),
        DetailKind::NotifyGranted => t!("more.diagnostics.notify_ok"),
        DetailKind::NotifyHint => t!("overview.notification.hint"),
    }
}
