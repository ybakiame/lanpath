//! 策略与节点页：分组切换、搜索、延迟测试和自适应节点网格。
use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::app_state::{MobileState, MobileTab, VpnUiPhase};
use crate::proxies_service::{
    self, ProxiesPageState, pick_fastest_node, refresh_proxies, select_member, test_current_group,
    test_single_node,
};
use crate::ui::{delay_pill, primary_button, text_field};
use crate::ui_compact::{compact_chip, empty_state, icon_button};
use crate::ui_motion::{ICON_BOLT, ICON_SEARCH, ICON_SIGNAL, ICON_SORT, INSTANT_MS, duration};

pub fn proxies_page(app: MobileState) -> AnyElement {
    let page = ProxiesPageState::init();

    effect(move || {
        if app.phase.get() == VpnUiPhase::Connected {
            refresh_proxies(app, page);
        }
    });

    view()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .child(top_bar(app, page))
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

fn top_bar(app: MobileState, page: ProxiesPageState) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .px_4()
        .pt_3()
        .pb_2()
        .child(
            text(|| t!("proxies.title"))
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(22.0))
                .font_weight(FontWeight::BOLD)
                .text_color(move || theme().foreground),
        )
        .child(when(
            move || app.phase.get() == VpnUiPhase::Connected,
            move || {
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(2.0))
                    .child(icon_button(
                        "mobile-proxies-search-toggle",
                        ICON_SEARCH,
                        || t!("proxies.search_placeholder"),
                        move || page.search_open.get() || !page.search_query.get().is_empty(),
                        move || {
                            let next = !page.search_open.get();
                            page.search_open.set(next);
                            if !next {
                                page.search_query.set(String::new());
                            }
                        },
                    ))
                    .child(icon_button(
                        "mobile-test-group-delay",
                        ICON_BOLT,
                        || t!("proxies.test_group"),
                        move || page.testing_group.get(),
                        move || test_current_group(app, page),
                    ))
                    .child(icon_button(
                        "mobile-proxies-sort-delay",
                        ICON_SORT,
                        || t!("proxies.sort_delay"),
                        move || page.sort_by_delay.get(),
                        move || {
                            page.sort_by_delay.set(!page.sort_by_delay.get());
                            haptic(Haptic::Selection);
                        },
                    ))
                    .child(crate::ui_compact::row_more_popover(
                        "mobile-proxies-more".into(),
                        "mobile-proxies-menu".into(),
                        vec![
                            crate::ui_compact::RowAction {
                                test_id: "mobile-proxies-pick-fastest".into(),
                                label: t!("proxies.pick_fastest"),
                                destructive: false,
                                disabled: false,
                                on_press: std::rc::Rc::new(move || pick_fastest_node(app, page)),
                            },
                            crate::ui_compact::RowAction {
                                test_id: "mobile-proxies-refresh".into(),
                                label: t!("common.refresh"),
                                destructive: false,
                                disabled: false,
                                on_press: std::rc::Rc::new(move || refresh_proxies(app, page)),
                            },
                        ],
                    ))
            },
        ))
}

fn disconnected_placeholder(app: MobileState) -> impl IntoElement {
    view()
        .flex_1()
        .flex_col()
        .items_center()
        .justify_center()
        .px_6()
        .pb(px(108.0))
        .child(empty_state(
            "mobile-proxies-disconnected",
            ICON_SIGNAL,
            || t!("proxies.disconnected_title"),
            Some(Box::new(|| t!("proxies.disconnected_hint"))),
        ))
        .child(view().w(px(180.0)).child(primary_button(
            "mobile-proxies-go-overview",
            || t!("nav.overview"),
            || false,
            move || app.tab.set(MobileTab::Overview),
        )))
}

fn connected_body(app: MobileState, page: ProxiesPageState) -> impl IntoElement {
    view()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .gap(px(10.0))
        .px_3()
        .child(when(
            move || page.search_open.get(),
            move || {
                text_field(
                    "mobile-proxies-search",
                    page.search_query,
                    || t!("proxies.search_placeholder"),
                    false,
                )
            },
        ))
        .child(mode_bar(app))
        .child(group_bar(page))
        .child(
            scroll()
                .flex_1()
                .min_h(px(0.0))
                .child(nodes_grid(app, page)),
        )
}

fn mode_bar(app: MobileState) -> impl IntoElement {
    view()
        .flex_row()
        .gap_2()
        .child(view().flex_1().child(compact_chip(
            "mobile-mode-rule",
            move || app.live_mode.get() == "rule",
            || t!("proxies.mode.rule"),
            move || app.switch_live_mode("rule"),
        )))
        .child(view().flex_1().child(compact_chip(
            "mobile-mode-global",
            move || app.live_mode.get() == "global",
            || t!("proxies.mode.global"),
            move || app.switch_live_mode("global"),
        )))
        .child(view().flex_1().child(compact_chip(
            "mobile-mode-direct",
            move || app.live_mode.get() == "direct",
            || t!("proxies.mode.direct"),
            move || app.switch_live_mode("direct"),
        )))
}

fn group_bar(page: ProxiesPageState) -> impl IntoElement {
    scroll()
        .horizontal()
        .child(view().flex_row().gap(px(6.0)).child(each(
            page.groups,
            |g| format!("{}:{}", g.name, g.now),
            move |group_sig, _| {
                let g = group_sig.get();
                let name = g.name;
                let name_sel = name.clone();
                let name_lbl = name.clone();
                let name_clk = name;
                compact_chip(
                    "mobile-proxy-group-chip",
                    move || page.selected_group.get() == name_sel,
                    move || name_lbl.clone(),
                    move || {
                        page.selected_group.set(name_clk.clone());
                        haptic(Haptic::Selection);
                    },
                )
            },
        )))
}

fn node_columns(width: f32, scale: f32) -> usize {
    if width < 360.0 || scale > 1.2 { 1 } else { 2 }
}

fn nodes_grid(app: MobileState, page: ProxiesPageState) -> impl IntoElement {
    let columns = move || node_columns(window().width.0, font_scale());
    let rows = computed(move || {
        let members = proxies_service::filter_and_sort_members(
            &page.groups.get(),
            &page.selected_group.get(),
            &page.search_query.get(),
            page.sort_by_delay.get(),
            &page.delays.get(),
        );
        members
            .chunks(columns())
            .map(|pair| (pair[0].clone(), pair.get(1).cloned()))
            .collect::<Vec<_>>()
    });

    view()
        .flex_col()
        .gap(px(8.0))
        .pb(move || px(108.0) + safe_area().bottom)
        .child(when(
            move || rows.with(Vec::is_empty) && !page.loading.get(),
            move || {
                empty_state(
                    "mobile-proxies-empty",
                    ICON_SIGNAL,
                    move || {
                        if page.search_query.get().trim().is_empty() {
                            t!("proxies.empty_groups")
                        } else {
                            t!("proxies.no_match")
                        }
                    },
                    None,
                )
            },
        ))
        .child(each(
            rows,
            |(left, right)| {
                let r_key = right
                    .as_ref()
                    .map(|(g, n, s)| format!("{g}::{n}::{s}"))
                    .unwrap_or_default();
                format!("{}::{}::{}|{r_key}", left.0, left.1, left.2)
            },
            move |pair_sig, _| {
                let (left, right) = pair_sig.get();
                let mut row_el = view()
                    .flex_row()
                    .gap(px(8.0))
                    .child(node_tile(app, page, left));
                row_el = match right {
                    Some(item) => row_el.child(node_tile(app, page, item)),
                    None => row_el.child(when(move || columns() == 2, || view().flex_1())),
                };
                row_el
            },
        ))
}

fn node_tile(
    app: MobileState,
    page: ProxiesPageState,
    entry: (String, String, bool),
) -> AnyElement {
    let (group, node, selected) = entry;
    let node_label = node.clone();
    let node_delay = node.clone();
    let node_test = node.clone();
    let group_pick = group;
    let node_pick = node;

    view()
        .flex_1()
        .min_w(px(0.0))
        .flex_col()
        .justify_between()
        .px(px(12.0))
        .rounded(move || {
            theme()
                .number("radius-lg")
                .map(px)
                .unwrap_or(theme().radius)
        })
        .role(AccessibilityRole::Group)
        .accessibility_state(move || AccessibilityState {
            selected,
            ..Default::default()
        })
        .bg(move || crate::ui::inventory_bg(app.prefs.get().style, selected))
        .border(px(1.0))
        .border_color(move || {
            if selected {
                theme().primary
            } else {
                theme().border
            }
        })
        .child(
            button()
                .test_id("mobile-node-select")
                .w_full()
                .min_h(px(48.0))
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .transition_colors()
                .duration(move || duration(INSTANT_MS))
                .on_press(move || {
                    select_member(app, page, group_pick.clone(), node_pick.clone());
                })
                .child(when(
                    move || selected,
                    || {
                        crate::ui_motion::vector_icon(
                            crate::ui_motion::ICON_CHECK_CIRCLE,
                            16.0,
                            move || theme().primary,
                        )
                    },
                ))
                .child(
                    text(move || node_label.clone())
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(13.5))
                        .font_weight(if selected {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(move || {
                            if selected {
                                theme().primary
                            } else {
                                theme().foreground
                            }
                        })
                        .truncate(),
                ),
        )
        .child(
            view().flex_row().items_center().justify_end().child(
                button()
                    .test_id("mobile-node-delay")
                    .min_h(px(48.0))
                    .w_full()
                    .flex_row()
                    .items_center()
                    .justify_end()
                    .on_press(move || {
                        test_single_node(app, page, node_test.clone());
                    })
                    .child(delay_pill(move || {
                        page.delays.with(|map| map.get(&node_delay).copied())
                    })),
            ),
        )
        .into_element()
}

#[test]
fn narrow_windows_and_large_text_give_nodes_the_full_row() {
    assert_eq!(node_columns(359.0, 1.0), 1);
    assert_eq!(node_columns(360.0, 1.0), 2);
    assert_eq!(node_columns(412.0, 1.3), 1);
}
