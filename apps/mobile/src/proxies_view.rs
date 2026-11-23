//! 策略与节点页：实时 Clash API 模式切换、策略组切换、节点选择与并发延迟测速。

use std::collections::HashMap;

use lanpath_client::GroupView;
use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::app_state::{MobileState, MobileTab, VpnUiPhase};
use crate::proxies_service;
use crate::runtime::run_async_in;
use crate::ui::{
    Tone, card, pill, primary_button, secondary_button, segment_chip, show_toast, text_field,
};

#[derive(Clone, Copy)]
struct ProxiesPageState {
    owner: Owner,
    groups: Signal<Vec<GroupView>>,
    selected_group: Signal<String>,
    mode: Signal<String>,
    delays: Signal<HashMap<String, Option<u16>>>,
    search_query: Signal<String>,
    sort_by_delay: Signal<bool>,
    loading: Signal<bool>,
    testing_group: Signal<bool>,
}

pub fn proxies_page(app: MobileState) -> AnyElement {
    let page = ProxiesPageState {
        owner: Owner::current(),
        groups: signal(Vec::new()),
        selected_group: signal(String::new()),
        mode: signal("rule".to_owned()),
        delays: signal(HashMap::new()),
        search_query: signal(String::new()),
        sort_by_delay: signal(false),
        loading: signal(false),
        testing_group: signal(false),
    };

    effect(move || {
        if app.phase.get() == VpnUiPhase::Connected {
            refresh_proxies(app, page);
        }
    });

    view()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .px_4()
                .pt_4()
                .pb_2()
                .child(
                    text(|| t!("proxies.title"))
                        .text_size(px(22.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || theme().foreground),
                )
                .child(when(
                    move || app.phase.get() == VpnUiPhase::Connected,
                    move || {
                        secondary_button(
                            "mobile-proxies-refresh",
                            || t!("common.refresh"),
                            move || page.loading.get(),
                            move || refresh_proxies(app, page),
                        )
                    },
                )),
        )
        .child(when(
            move || app.phase.get() != VpnUiPhase::Connected,
            move || disconnected_placeholder(app),
        ))
        .child(when(
            move || app.phase.get() == VpnUiPhase::Connected,
            move || connected_body(app, page),
        ))
        .into_element()
}

fn disconnected_placeholder(app: MobileState) -> impl IntoElement {
    view().p_4().child(
        card()
            .test_id("mobile-proxies-disconnected")
            .child(
                text(|| t!("proxies.disconnected_title"))
                    .text_size(px(18.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || theme().foreground),
            )
            .child(
                text(|| t!("proxies.disconnected_hint"))
                    .text_size(px(14.5))
                    .text_color(move || theme().muted_foreground),
            )
            .child(primary_button(
                "mobile-proxies-go-overview",
                || t!("nav.overview"),
                || false,
                move || app.tab.set(MobileTab::Overview),
            )),
    )
}

fn connected_body(app: MobileState, page: ProxiesPageState) -> impl IntoElement {
    view()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .gap_3()
        .px_4()
        .pb_4()
        .child(mode_bar(app, page))
        .child(group_bar(app, page))
        .child(
            scroll()
                .flex_1()
                .min_h(px(0.0))
                .child(nodes_list(app, page)),
        )
}

fn mode_bar(app: MobileState, page: ProxiesPageState) -> impl IntoElement {
    view()
        .flex_row()
        .gap_2()
        .child(view().flex_1().child(segment_chip(
            "mobile-mode-rule",
            move || page.mode.get() == "rule",
            || t!("proxies.mode.rule"),
            move || switch_mode(app, page, "rule"),
        )))
        .child(view().flex_1().child(segment_chip(
            "mobile-mode-global",
            move || page.mode.get() == "global",
            || t!("proxies.mode.global"),
            move || switch_mode(app, page, "global"),
        )))
        .child(view().flex_1().child(segment_chip(
            "mobile-mode-direct",
            move || page.mode.get() == "direct",
            || t!("proxies.mode.direct"),
            move || switch_mode(app, page, "direct"),
        )))
}

fn group_bar(app: MobileState, page: ProxiesPageState) -> impl IntoElement {
    view()
        .flex_col()
        .gap_2()
        .child(
            scroll()
                .horizontal()
                .child(view().flex_row().gap_2().child(each(
                    page.groups,
                    |g| g.name.clone(),
                    move |group_sig, _| {
                        let name = group_sig.get().name;
                        let name_sel = name.clone();
                        let name_label = name.clone();
                        let name_click = name;
                        segment_chip(
                            "mobile-proxy-group-chip",
                            move || page.selected_group.get() == name_sel,
                            move || name_label.clone(),
                            move || page.selected_group.set(name_click.clone()),
                        )
                    },
                ))),
        )
        .child(when(
            move || !page.selected_group.get().is_empty(),
            move || {
                view()
                    .flex_col()
                    .gap_2()
                    .child(text_field(
                        "mobile-proxies-search",
                        page.search_query,
                        || t!("proxies.search_placeholder"),
                        false,
                    ))
                    .child(
                        view()
                            .flex_row()
                            .gap_2()
                            .child(view().flex_1().child(secondary_button(
                                "mobile-test-group-delay",
                                move || {
                                    if page.testing_group.get() {
                                        t!("proxies.testing")
                                    } else {
                                        t!("proxies.test_group")
                                    }
                                },
                                move || page.testing_group.get(),
                                move || test_current_group(app, page),
                            )))
                            .child(segment_chip(
                                "mobile-proxies-sort-delay",
                                move || page.sort_by_delay.get(),
                                || t!("proxies.sort_delay"),
                                move || {
                                    page.sort_by_delay.set(!page.sort_by_delay.get());
                                    haptic(Haptic::Selection);
                                },
                            )),
                    )
            },
        ))
}

fn nodes_list(app: MobileState, page: ProxiesPageState) -> impl IntoElement {
    let members = move || {
        let target = page.selected_group.get();
        let kw = page.search_query.get().trim().to_ascii_lowercase();
        let sort_delay = page.sort_by_delay.get();
        let delays = page.delays.get();
        let mut list = page
            .groups
            .get()
            .into_iter()
            .find(|g| g.name == target)
            .map(|g| {
                let current = g.now.clone();
                g.members
                    .into_iter()
                    .filter(|name| kw.is_empty() || name.to_ascii_lowercase().contains(&kw))
                    .map(|name| (target.clone(), name.clone(), name == current))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if sort_delay {
            list.sort_by_key(|(_, name, _)| match delays.get(name) {
                Some(Some(ms)) => (0u8, *ms),
                Some(None) => (2u8, u16::MAX),
                None => (1u8, u16::MAX),
            });
        }
        list
    };

    view()
        .flex_col()
        .gap_2()
        .pb(px(20.0))
        .child(when(
            move || page.groups.get().is_empty() && !page.loading.get(),
            || {
                text(|| t!("proxies.empty_groups"))
                    .text_size(px(14.5))
                    .text_color(move || theme().muted_foreground)
            },
        ))
        .child(each(
            members,
            |(group, name, _)| format!("{group}::{name}"),
            move |row_sig, _| {
                let (group, node, _) = row_sig.get();
                let node_for_delay = node.clone();
                let node_for_label = node.clone();
                let group_for_pick = group.clone();
                let node_for_pick = node.clone();
                let node_for_test = node;
                let is_selected = move || row_sig.get().2;

                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .min_h(px(54.0))
                    .px_3()
                    .py_2()
                    .rounded(px(12.0))
                    .bg(move || {
                        if is_selected() {
                            theme().accent
                        } else {
                            theme().card
                        }
                    })
                    .border(px(1.0))
                    .border_color(move || {
                        if is_selected() {
                            theme().primary
                        } else {
                            theme().border
                        }
                    })
                    .child(
                        button()
                            .flex_1()
                            .min_h(px(44.0))
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .on_press(move || {
                                select_member(
                                    app,
                                    page,
                                    group_for_pick.clone(),
                                    node_for_pick.clone(),
                                );
                            })
                            .child(
                                text(move || node_for_label.clone())
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .text_size(px(15.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(move || {
                                        if is_selected() {
                                            theme().accent_foreground
                                        } else {
                                            theme().foreground
                                        }
                                    }),
                            ),
                    )
                    .child(
                        button()
                            .min_h(px(40.0))
                            .px_2()
                            .on_press(move || {
                                test_single_node(app, page, node_for_test.clone());
                            })
                            .child(pill(Tone::Neutral, move || {
                                match page.delays.get().get(&node_for_delay) {
                                    Some(Some(ms)) => format!("{ms} ms"),
                                    Some(None) => t!("proxies.timeout"),
                                    None => "—".into(),
                                }
                            })),
                    )
            },
        ))
}

fn refresh_proxies(app: MobileState, page: ProxiesPageState) {
    if page.loading.get() {
        return;
    }
    page.loading.set(true);
    let root = app.data_dir();
    run_async_in(
        page.owner,
        async move { proxies_service::fetch_live_proxies(&root).await },
        move |res| {
            page.loading.set(false);
            match res {
                Ok(snapshot) => {
                    page.mode.set(snapshot.mode);
                    let mut delays = page.delays.get();
                    for node in &snapshot.nodes {
                        if node.delay_ms.is_some() {
                            delays.insert(node.name.clone(), node.delay_ms);
                        }
                    }
                    page.delays.set(delays);
                    let current = page.selected_group.get();
                    if (current.is_empty() || !snapshot.groups.iter().any(|g| g.name == current))
                        && let Some(first) = snapshot.groups.first()
                    {
                        page.selected_group.set(first.name.clone());
                    }
                    page.groups.set(snapshot.groups);
                }
                Err(err) => {
                    show_toast(err.to_string());
                }
            }
        },
    );
}

fn switch_mode(app: MobileState, page: ProxiesPageState, mode: &'static str) {
    let root = app.data_dir();
    run_async_in(
        page.owner,
        async move { proxies_service::set_rule_mode(&root, mode).await },
        move |res| match res {
            Ok(normalized) => {
                page.mode.set(normalized.clone());
                haptic(Haptic::Selection);
                show_toast(t!("proxies.toast.mode_changed", mode = normalized));
            }
            Err(err) => {
                haptic(Haptic::Notification(HapticNotification::Error));
                show_toast(err.to_string());
            }
        },
    );
}

fn select_member(app: MobileState, page: ProxiesPageState, group: String, member: String) {
    let root = app.data_dir();
    let g_toast = group.clone();
    let m_toast = member.clone();
    run_async_in(
        page.owner,
        async move { proxies_service::select_proxy(&root, &group, &member).await },
        move |res| match res {
            Ok(()) => {
                let mut groups = page.groups.get();
                for g in &mut groups {
                    if g.name == g_toast {
                        g.now.clone_from(&m_toast);
                    }
                }
                page.groups.set(groups);
                haptic(Haptic::Selection);
                show_toast(t!(
                    "proxies.toast.switched",
                    group = g_toast,
                    node = m_toast
                ));
            }
            Err(err) => {
                haptic(Haptic::Notification(HapticNotification::Error));
                show_toast(err.to_string());
            }
        },
    );
}

fn test_single_node(app: MobileState, page: ProxiesPageState, name: String) {
    let root = app.data_dir();
    let key = name.clone();
    run_async_in(
        page.owner,
        async move { proxies_service::test_node_delay(&root, &name).await },
        move |res| match res {
            Ok(ms) => {
                let mut map = page.delays.get();
                map.insert(key, ms);
                page.delays.set(map);
            }
            Err(err) => show_toast(err.to_string()),
        },
    );
}

fn test_current_group(app: MobileState, page: ProxiesPageState) {
    let group = page.selected_group.get();
    if group.is_empty() || page.testing_group.get() {
        return;
    }
    page.testing_group.set(true);
    let root = app.data_dir();
    let group_toast = group.clone();
    run_async_in(
        page.owner,
        async move { proxies_service::test_group_delay(&root, &group).await },
        move |res| {
            page.testing_group.set(false);
            match res {
                Ok(results) => {
                    let count = results.len();
                    let mut map = page.delays.get();
                    for item in results {
                        map.insert(item.name, item.delay_ms);
                    }
                    page.delays.set(map);
                    haptic(Haptic::Notification(HapticNotification::Success));
                    show_toast(t!(
                        "proxies.toast.group_tested",
                        group = group_toast,
                        count = count
                    ));
                }
                Err(err) => {
                    haptic(Haptic::Notification(HapticNotification::Error));
                    show_toast(err.to_string());
                }
            }
        },
    );
}
