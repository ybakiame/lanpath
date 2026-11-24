//! 实时与历史连接监控页（对齐桌面端 `connections_view/mod.rs`）：
//! 2×2 KPI 指标、自动轮询与暂停/恢复、活跃/已关闭分页、多维搜索、出站快捷筛选芯片与四维排序。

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
use crate::ui::{card, danger_button, secondary_button, segment_chip, text_field};

#[derive(Clone, Copy)]
pub struct ConnectionsUiState {
    pub owner: Owner,
    pub tab: Signal<ConnTab>,
    pub sort: Signal<ConnSort>,
    pub paused: Signal<bool>,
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
    set_interval(Duration::from_millis(1200), move || {
        if app.phase.get() == VpnUiPhase::Connected && !ui.paused.get() {
            refresh_snapshot(app, ui);
        }
    });

    let filtered = move || {
        let source = match ui.tab.get() {
            ConnTab::Active => ui.active.get(),
            ConnTab::Closed => ui.closed.get(),
        };
        filter_and_sort(
            &source,
            &ui.query.get(),
            &ui.outbound_filter.get(),
            ui.sort.get(),
            60,
        )
    };

    view()
        .flex_col()
        .gap_3()
        .child(kpi_grid(app, ui))
        .child(controls_card(app, ui))
        .child(when(
            move || ui.initialized.get() && filtered().is_empty(),
            move || {
                card().test_id("mobile-connections-empty").child(
                    text(move || {
                        if ui.tab.get() == ConnTab::Active
                            && app.phase.get() != VpnUiPhase::Connected
                        {
                            t!("more.connections.disconnected_hint")
                        } else {
                            t!("more.connections.empty")
                        }
                    })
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
        .into_element()
}

fn kpi_grid(app: MobileState, ui: ConnectionsUiState) -> impl IntoElement {
    view()
        .test_id("mobile-connections-kpi")
        .flex_col()
        .gap_2()
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(kpi_tile(
                    || t!("more.connections.kpi_active"),
                    move || ui.active.get().len().to_string(),
                    move || {
                        t!(
                            "more.connections.kpi_today_conns",
                            count = app.traffic.get().today.connection_count
                        )
                    },
                ))
                .child(kpi_tile(
                    || t!("more.connections.kpi_speed"),
                    move || format!("↓ {}", format_rate(app.traffic.get().down_bps)),
                    move || format!("↑ {}", format_rate(app.traffic.get().up_bps)),
                )),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(kpi_tile(
                    || t!("more.connections.kpi_session"),
                    move || {
                        format_bytes(
                            ui.upload_total
                                .get()
                                .saturating_add(ui.download_total.get()),
                        )
                    },
                    move || {
                        format!(
                            "↑ {} · ↓ {}",
                            format_bytes(ui.upload_total.get()),
                            format_bytes(ui.download_total.get())
                        )
                    },
                ))
                .child(kpi_tile(
                    || t!("more.connections.kpi_ratio"),
                    move || {
                        let s = app.traffic.get().today;
                        let total = s.upload_bytes.saturating_add(s.download_bytes).max(0) as u64;
                        let proxied = s
                            .proxied_upload_bytes
                            .saturating_add(s.proxied_download_bytes)
                            .max(0) as u64;
                        match proxied.saturating_mul(100).checked_div(total) {
                            Some(pct) => format!("{pct}%"),
                            None => "—".into(),
                        }
                    },
                    move || {
                        let s = app.traffic.get().today;
                        let total = s.upload_bytes.saturating_add(s.download_bytes).max(0) as u64;
                        t!(
                            "more.connections.kpi_today_total",
                            size = format_bytes(total)
                        )
                    },
                )),
        )
}

fn kpi_tile(
    title: impl Fn() -> String + 'static,
    primary: impl Fn() -> String + 'static,
    secondary: impl Fn() -> String + 'static,
) -> impl IntoElement {
    card()
        .flex_1()
        .min_w(px(0.0))
        .p_3()
        .gap_1()
        .child(
            text(title)
                .text_size(px(12.0))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            text(primary)
                .text_size(px(17.0))
                .font_weight(FontWeight::BOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            text(secondary)
                .text_size(px(11.5))
                .text_color(move || theme().muted_foreground),
        )
}

fn controls_card(app: MobileState, ui: ConnectionsUiState) -> impl IntoElement {
    let has_filter =
        move || !ui.query.get().trim().is_empty() || !ui.outbound_filter.get().is_empty();
    card()
        .test_id("mobile-connections-controls")
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(segment_chip(
                    "mobile-conn-tab-active",
                    move || ui.tab.get() == ConnTab::Active,
                    move || t!("more.connections.tab_active", count = ui.active.get().len()),
                    move || {
                        ui.tab.set(ConnTab::Active);
                        ui.outbound_filter.set(String::new());
                    },
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-conn-tab-closed",
                    move || ui.tab.get() == ConnTab::Closed,
                    move || t!("more.connections.tab_closed", count = ui.closed.get().len()),
                    move || {
                        ui.tab.set(ConnTab::Closed);
                        ui.outbound_filter.set(String::new());
                    },
                ))),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(segment_chip(
                    "mobile-conn-sort-time",
                    move || ui.sort.get() == ConnSort::Time,
                    || t!("more.connections.sort_time"),
                    move || ui.sort.set(ConnSort::Time),
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-conn-sort-total",
                    move || ui.sort.get() == ConnSort::Total,
                    || t!("more.connections.sort_total"),
                    move || ui.sort.set(ConnSort::Total),
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-conn-sort-down",
                    move || ui.sort.get() == ConnSort::Download,
                    || t!("more.connections.sort_down"),
                    move || ui.sort.set(ConnSort::Download),
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-conn-sort-up",
                    move || ui.sort.get() == ConnSort::Upload,
                    || t!("more.connections.sort_up"),
                    move || ui.sort.set(ConnSort::Upload),
                ))),
        )
        .child(text_field(
            "mobile-connections-search",
            ui.query,
            || t!("more.connections.search_placeholder"),
            false,
        ))
        .child(outbound_chips(ui))
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(secondary_button(
                    "mobile-connections-pause",
                    move || {
                        if ui.paused.get() {
                            t!("more.connections.resume")
                        } else {
                            t!("more.connections.pause")
                        }
                    },
                    || false,
                    move || {
                        let next = !ui.paused.get();
                        ui.paused.set(next);
                        haptic(Haptic::Selection);
                        if !next {
                            refresh_snapshot(app, ui);
                        }
                    },
                )))
                .child(view().flex_1().child(danger_button(
                    "mobile-connections-close-all",
                    move || {
                        if ui.tab.get() == ConnTab::Active && has_filter() {
                            t!("more.connections.close_filtered")
                        } else {
                            t!("more.connections.close_all")
                        }
                    },
                    move || app.phase.get() != VpnUiPhase::Connected || ui.active.get().is_empty(),
                    move || {
                        if ui.tab.get() == ConnTab::Active && has_filter() {
                            close_filtered(app, ui);
                        } else {
                            close_all(app, ui);
                        }
                    },
                )))
                .child(secondary_button(
                    "mobile-connections-clear-history",
                    || t!("more.connections.clear_history"),
                    || false,
                    move || clear_history(app, ui),
                )),
        )
}

fn outbound_chips(ui: ConnectionsUiState) -> impl IntoElement {
    let tags = move || {
        let src = match ui.tab.get() {
            ConnTab::Active => ui.active.get(),
            ConnTab::Closed => ui.closed.get(),
        };
        distinct_outbounds(&src)
    };
    when(
        move || !tags().is_empty(),
        move || {
            scroll().horizontal().child(
                view()
                    .flex_row()
                    .gap_2()
                    .child(segment_chip(
                        "mobile-conn-outbound-all",
                        move || ui.outbound_filter.get().is_empty(),
                        || t!("more.connections.outbound_all"),
                        move || ui.outbound_filter.set(String::new()),
                    ))
                    .child(each(
                        tags,
                        |tag| tag.clone(),
                        move |tag_sig, _| {
                            let tag = tag_sig.get();
                            let t_sel = tag.clone();
                            let t_lbl = tag.clone();
                            let t_clk = tag;
                            segment_chip(
                                "mobile-conn-outbound-chip",
                                move || ui.outbound_filter.get() == t_sel,
                                move || t_lbl.clone(),
                                move || ui.outbound_filter.set(t_clk.clone()),
                            )
                        },
                    )),
            )
        },
    )
}
