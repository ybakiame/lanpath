//! 实时与历史连接监控页：紧凑单行遥测条 + 纯图标工具栏（搜索/暂停/排序/清空断开）+
//! 横向胶囊筛选条 + 居中极简空态 + 高密度连接明细卡片。

use std::time::Duration;

use lanpath_client::ConnectionView;
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::app_state::{MobileState, VpnUiPhase};
use crate::connections_cards::{
    clear_history, close_all, close_filtered, connection_card, refresh_snapshot,
};
use crate::connections_logic::{ConnSort, ConnTab, distinct_outbounds, filter_and_sort};
use crate::format::{format_bytes, format_rate};
use crate::ui::text_field;
use crate::ui_compact::{compact_chip, empty_state, icon_button};
use crate::ui_motion::{ICON_PAUSE, ICON_PLAY, ICON_SEARCH, ICON_SORT, ICON_SWAP, ICON_TRASH};

#[derive(Clone, Copy)]
pub struct ConnectionsUiState {
    pub owner: Owner,
    pub tab: Signal<ConnTab>,
    pub sort: Signal<ConnSort>,
    pub paused: Signal<bool>,
    pub search_open: Signal<bool>,
    pub query: Signal<String>,
    pub outbound_filter: Signal<String>,
    pub active: Signal<Vec<ConnectionView>>,
    pub closed: Signal<Vec<ConnectionView>>,
    pub upload_total: Signal<u64>,
    pub download_total: Signal<u64>,
    pub loading: Signal<bool>,
    pub initialized: Signal<bool>,
}

pub fn connections_section(app: MobileState) -> AnyElement {
    let ui = ConnectionsUiState {
        owner: Owner::current(),
        tab: signal(ConnTab::Active),
        sort: signal(ConnSort::Time),
        paused: signal(false),
        search_open: signal(false),
        query: signal(String::new()),
        outbound_filter: signal(String::new()),
        active: signal(Vec::new()),
        closed: signal(Vec::new()),
        upload_total: signal(0),
        download_total: signal(0),
        loading: signal(false),
        initialized: signal(false),
    };

    effect(move || {
        let _phase = app.phase.get();
        refresh_snapshot(app, ui);
    });
    set_interval(Duration::from_millis(1600), move || {
        if app.phase.get() == VpnUiPhase::Connected && !ui.paused.get() {
            refresh_snapshot(app, ui);
        }
    });

    let limit = signal(60usize);
    let filtered = computed(move || {
        let source = match ui.tab.get() {
            ConnTab::Active => ui.active,
            ConnTab::Closed => ui.closed,
        };
        source.with(|rows| {
            filter_and_sort(
                rows,
                &ui.query.get(),
                &ui.outbound_filter.get(),
                ui.sort.get(),
                limit.get() + 1,
            )
        })
    });

    view()
        .flex_col()
        .gap(px(10.0))
        .child(telemetry_toolbar(app, ui))
        .child(when(
            move || ui.search_open.get(),
            move || {
                text_field(
                    "mobile-connections-search",
                    ui.query,
                    || t!("more.connections.search_placeholder"),
                    false,
                )
            },
        ))
        .child(filter_pill_strip(ui))
        .child(when(
            move || ui.initialized.get() && filtered.with(Vec::is_empty),
            move || {
                empty_state(
                    "mobile-connections-empty",
                    ICON_SWAP,
                    move || {
                        if ui.tab.get() == ConnTab::Active
                            && app.phase.get() != VpnUiPhase::Connected
                        {
                            t!("more.connections.disconnected_hint")
                        } else if !ui.query.get().trim().is_empty()
                            || !ui.outbound_filter.get().is_empty()
                        {
                            t!("more.connections.no_match")
                        } else {
                            t!("more.connections.empty")
                        }
                    },
                    None,
                )
            },
        ))
        .child(each(
            move || filtered.with(|v| v.iter().take(limit.get()).cloned().collect::<Vec<_>>()),
            |conn| conn.id.clone(),
            move |conn_sig, _| connection_card(app, ui, conn_sig),
        ))
        .child(when(
            move || filtered.with(Vec::len) > limit.get(),
            move || {
                crate::ui::secondary_button(
                    "mobile-connections-more",
                    || t!("common.show_more"),
                    || false,
                    move || limit.update(|v| *v += 60),
                )
            },
        ))
        .into_element()
}

fn telemetry_toolbar(app: MobileState, ui: ConnectionsUiState) -> impl IntoElement {
    let has_filter =
        move || !ui.query.get().trim().is_empty() || !ui.outbound_filter.get().is_empty();
    view()
        .test_id("mobile-connections-controls")
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .px(px(12.0))
        .py(px(8.0))
        .rounded(move || {
            theme()
                .number("radius-lg")
                .map(px)
                .unwrap_or(theme().radius)
        })
        .bg(move || theme().card)
        .border(px(1.0))
        .border_color(move || theme().border.opacity(0.28_f32))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_col()
                .gap(px(2.0))
                .child(
                    text(move || {
                        let snap = app.traffic.get();
                        format!(
                            "↓ {} · ↑ {}",
                            format_rate(snap.down_bps),
                            format_rate(snap.up_bps)
                        )
                    })
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || theme().foreground)
                    .truncate(),
                )
                .child(
                    text(move || {
                        let session = ui
                            .upload_total
                            .get()
                            .saturating_add(ui.download_total.get());
                        format!("{} · {}", format_bytes(session), sort_label(ui.sort.get()))
                    })
                    .text_size(px(11.5))
                    .text_color(move || theme().muted_foreground)
                    .truncate(),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(2.0))
                .child(icon_button(
                    "mobile-connections-search-toggle",
                    ICON_SEARCH,
                    || t!("more.connections.search_placeholder"),
                    move || ui.search_open.get() || !ui.query.get().is_empty(),
                    move || {
                        let next = !ui.search_open.get();
                        ui.search_open.set(next);
                        if !next {
                            ui.query.set(String::new());
                        }
                    },
                ))
                .child(when(
                    move || ui.paused.get(),
                    move || {
                        icon_button(
                            "mobile-connections-pause",
                            ICON_PLAY,
                            || t!("more.connections.resume"),
                            || true,
                            move || {
                                ui.paused.set(false);
                                haptic(Haptic::Selection);
                                refresh_snapshot(app, ui);
                            },
                        )
                    },
                ))
                .child(when(
                    move || !ui.paused.get(),
                    move || {
                        icon_button(
                            "mobile-connections-pause",
                            ICON_PAUSE,
                            || t!("more.connections.pause"),
                            || false,
                            move || {
                                ui.paused.set(true);
                                haptic(Haptic::Selection);
                            },
                        )
                    },
                ))
                .child(icon_button(
                    "mobile-connections-sort-cycle",
                    ICON_SORT,
                    move || sort_label(ui.sort.get()),
                    move || ui.sort.get() != ConnSort::Time,
                    move || {
                        let next = match ui.sort.get() {
                            ConnSort::Time => ConnSort::Total,
                            ConnSort::Total => ConnSort::Download,
                            ConnSort::Download => ConnSort::Upload,
                            ConnSort::Upload => ConnSort::Time,
                        };
                        ui.sort.set(next);
                        haptic(Haptic::Selection);
                    },
                ))
                .child(icon_button(
                    "mobile-connections-close-all",
                    ICON_TRASH,
                    move || {
                        if ui.tab.get() == ConnTab::Closed {
                            t!("more.connections.clear_history")
                        } else if has_filter() {
                            t!("more.connections.close_filtered")
                        } else {
                            t!("more.connections.close_all")
                        }
                    },
                    || false,
                    move || {
                        if ui.tab.get() == ConnTab::Closed {
                            clear_history(app, ui);
                        } else if has_filter() {
                            close_filtered(app, ui);
                        } else {
                            close_all(app, ui);
                        }
                    },
                )),
        )
}

fn filter_pill_strip(ui: ConnectionsUiState) -> impl IntoElement {
    let tags = move || {
        let src = match ui.tab.get() {
            ConnTab::Active => ui.active.get(),
            ConnTab::Closed => ui.closed.get(),
        };
        distinct_outbounds(&src)
    };

    scroll().horizontal().child(
        view()
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .child(compact_chip(
                "mobile-conn-tab-active",
                move || ui.tab.get() == ConnTab::Active,
                move || t!("more.connections.tab_active", count = ui.active.get().len()),
                move || {
                    ui.tab.set(ConnTab::Active);
                    ui.outbound_filter.set(String::new());
                    haptic(Haptic::Selection);
                },
            ))
            .child(compact_chip(
                "mobile-conn-tab-closed",
                move || ui.tab.get() == ConnTab::Closed,
                move || t!("more.connections.tab_closed", count = ui.closed.get().len()),
                move || {
                    ui.tab.set(ConnTab::Closed);
                    ui.outbound_filter.set(String::new());
                    haptic(Haptic::Selection);
                },
            ))
            .child(when(
                move || !tags().is_empty(),
                move || {
                    compact_chip(
                        "mobile-conn-outbound-all",
                        move || ui.outbound_filter.get().is_empty(),
                        || t!("more.connections.outbound_all"),
                        move || ui.outbound_filter.set(String::new()),
                    )
                },
            ))
            .child(each(
                tags,
                |tag| tag.clone(),
                move |tag_sig, _| {
                    let tag = tag_sig.get();
                    let t_sel = tag.clone();
                    let t_lbl = tag.clone();
                    let t_clk = tag;
                    compact_chip(
                        "mobile-conn-outbound-chip",
                        move || ui.outbound_filter.get() == t_sel,
                        move || t_lbl.clone(),
                        move || ui.outbound_filter.set(t_clk.clone()),
                    )
                },
            )),
    )
}

fn sort_label(sort: ConnSort) -> String {
    match sort {
        ConnSort::Time => t!("more.connections.sort_time"),
        ConnSort::Total => t!("more.connections.sort_total"),
        ConnSort::Download => t!("more.connections.sort_down"),
        ConnSort::Upload => t!("more.connections.sort_up"),
    }
}
