//! 日志页内存分区：有界缓冲的真实展示，级别筛选、显示条数、暂停/刷新、
//! 详情查看与清空内存（确认）。采集在分区外持续进行，清空只影响缓冲。

use std::sync::Arc;
use std::time::Duration;

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::log_buffer::{LOG_CAPACITY, LogSourceFilter};
use crate::log_service::LogService;
use crate::ui::icon::{Icon, Tone, icon_sized};
use crate::ui::layout::{AlertTone, SurfaceLevel, alert_banner, surface};

/// 级别下限选项：与 `log_buffer::level_rank` 的秩一致，默认“信息”。
const LEVELS: [(u8, &str); 5] = [
    (0, "全部"),
    (1, "调试"),
    (2, "信息"),
    (3, "警告"),
    (4, "错误"),
];
const LIMITS: [usize; 3] = [200, 500, 1000];
const POLL_PERIOD: Duration = Duration::from_secs(2);

const SOURCES: [(LogSourceFilter, &str, &str); 3] = [
    (LogSourceFilter::All, "logs-source-all", "logs.source.all"),
    (
        LogSourceFilter::Core,
        "logs-source-core",
        "logs.source.core",
    ),
    (LogSourceFilter::App, "logs-source-app", "logs.source.app"),
];

#[derive(Clone, PartialEq)]
struct MemoryRow {
    id: u64,
    line: Arc<str>,
}

#[derive(Clone)]
struct MemoryState {
    service: Arc<LogService>,
    source_filter: Signal<LogSourceFilter>,
    min_rank: Signal<u8>,
    limit: Signal<usize>,
    paused: Signal<bool>,
    rows: Signal<Vec<MemoryRow>>,
    revision: Signal<Option<u64>>,
    detail: Signal<Option<MemoryRow>>,
    confirm_clear: Signal<bool>,
    status: Signal<String>,
    disk_warning: Signal<Option<String>>,
}

impl MemoryState {
    /// 增量拉取缓冲快照；revision 未变时不触碰任何 signal。
    fn refresh(&self) {
        self.disk_warning.set(self.service.disk_error());
        let Some(snapshot) = self.service.buffer().snapshot_filtered(
            self.revision.get(),
            self.source_filter.get(),
            self.min_rank.get(),
            self.limit.get(),
        ) else {
            return;
        };
        self.revision.set(Some(snapshot.revision));
        self.rows.set(
            snapshot
                .rows
                .iter()
                .map(|row| MemoryRow {
                    id: row.id,
                    line: row.line.clone(),
                })
                .collect(),
        );
        self.status.set(format!(
            "显示 {} 条 · 缓冲 {}/{} · 已淘汰 {} 条",
            snapshot.rows.len(),
            snapshot.total,
            LOG_CAPACITY,
            snapshot.evicted
        ));
    }
}

pub(super) fn memory_logs(service: Arc<LogService>) -> impl IntoElement {
    let state = MemoryState {
        service,
        source_filter: signal(LogSourceFilter::All),
        min_rank: signal(2),
        limit: signal(200),
        paused: signal(false),
        rows: signal(Vec::new()),
        revision: signal(None),
        detail: signal(None),
        confirm_clear: signal(false),
        status: signal(String::new()),
        disk_warning: signal(None),
    };
    let ticker: Stored<Option<Spawned<()>>> = stored(None);
    ticker.with(|slot| {
        let poll = state.clone();
        slot.replace(set_interval(POLL_PERIOD, move || {
            if !poll.paused.get() {
                poll.refresh();
            }
        }));
    });
    state.refresh();

    let toolbar = state.clone();
    let pause = state.clone();
    let pause_label = state.clone();
    let refresh = state.clone();
    let warning = state.clone();
    let warning_banner = state.clone();
    let query = signal(String::new());
    let source = state.rows;
    let visible = computed(move || {
        let key = query.get().trim().to_lowercase();
        source.with(|rows| {
            rows.iter()
                .filter(|row| key.is_empty() || row.line.to_lowercase().contains(&key))
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let status = state.clone();
    let rows = state.clone();
    let empty_source = state.clone();
    let empty = state.clone();
    let detail = state;
    view()
        .flex_1()
        .flex_col()
        .gap_3()
        .min_h(px(0.0))
        .child(
            surface(SurfaceLevel::Card)
                .p_3()
                .flex_col()
                .gap_2()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .flex_wrap()
                        .child(source_filter_bar(toolbar.clone()))
                        .child(view().flex_1())
                        .child(
                            crate::ui::button(crate::ui::ButtonVariant::Outline)
                                .size(crate::ui::ButtonSize::Sm)
                                .on_press(move || {
                                    let paused = !pause.paused.get();
                                    pause.paused.set(paused);
                                    if !paused {
                                        pause.refresh();
                                    }
                                })
                                .label(move || {
                                    if pause_label.paused.get() {
                                        "继续".to_owned()
                                    } else {
                                        "暂停".to_owned()
                                    }
                                }),
                        )
                        .child(
                            crate::ui::button(crate::ui::ButtonVariant::Outline)
                                .size(crate::ui::ButtonSize::Sm)
                                .prefix(|| icon_sized(Icon::Refresh, Tone::Muted, 13.0))
                                .on_press(move || refresh.refresh())
                                .label(|| t!("product.action.refresh")),
                        )
                        .child(
                            crate::ui::button(crate::ui::ButtonVariant::Outline)
                                .size(crate::ui::ButtonSize::Sm)
                                .on_press(move || warning.confirm_clear.set(true))
                                .label(|| t!("product.action.clear_logs")),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .flex_wrap()
                        .child(level_filter(toolbar.clone()))
                        .child(limit_filter(toolbar)),
                )
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(
                            view().flex_1().min_w(px(180.0)).child(
                                crate::ui::input(query)
                                    .test_id("logs-memory-search")
                                    .accessible_name(|| t!("logs.search"))
                                    .placeholder(|| t!("logs.search"))
                                    .on_change(move |value| {
                                        query.set(value);
                                        status.detail.set(None);
                                    }),
                            ),
                        )
                        .child(
                            text(move || {
                                if query.get().trim().is_empty() {
                                    status.status.get()
                                } else {
                                    t!(
                                        "logs.matches",
                                        count = visible.with(Vec::len),
                                        total = source.with(Vec::len)
                                    )
                                }
                            })
                            .test_id("logs-memory-status")
                            .text_size(px(12.0))
                            .text_color(move || theme().muted_foreground),
                        ),
                ),
        )
        .child(when(
            move || warning_banner.disk_warning.get().is_some(),
            move || {
                let warn = warning_banner.disk_warning;
                alert_banner(
                    AlertTone::Danger,
                    text(move || {
                        warn.get()
                            .map(|error| format!("磁盘日志写入失败：{error}"))
                            .unwrap_or_default()
                    })
                    .text_size(px(12.5))
                    .text_color(move || theme().destructive),
                )
            },
        ))
        .child(
            surface(SurfaceLevel::Card)
                .flex_1()
                .min_h(px(140.0))
                .p_2()
                .child(
                    scroll().flex_1().child(
                        view()
                            .flex_col()
                            .gap_1()
                            .child(when(
                                move || visible.with(Vec::is_empty),
                                move || {
                                    let empty_source = empty_source.clone();
                                    crate::ui::empty_with_icon(
                                        Some(Icon::Logs),
                                        || t!("nav.logs"),
                                        move || {
                                            if !query.get().trim().is_empty() {
                                                t!("logs.no_match")
                                            } else if empty_source.source_filter.get()
                                                == LogSourceFilter::Core
                                            {
                                                t!("product.logs.core_empty")
                                            } else {
                                                t!("product.logs.empty")
                                            }
                                        },
                                    )
                                },
                            ))
                            .child(each(
                                visible,
                                |row: &MemoryRow| row.id,
                                move |item, _index| memory_row(rows.clone(), item),
                            )),
                    ),
                ),
        )
        .child(when(
            move || empty.detail.get().is_some(),
            move || {
                let panel = empty.clone();
                let close = empty.clone();
                surface(SurfaceLevel::Card)
                    .p_3()
                    .flex_col()
                    .gap_2()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                text(|| t!("product.logs.detail"))
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(move || theme().muted_foreground),
                            )
                            .child(
                                crate::ui::button(crate::ui::ButtonVariant::Ghost)
                                    .size(crate::ui::ButtonSize::Sm)
                                    .prefix(|| icon_sized(Icon::Close, Tone::Muted, 13.0))
                                    .label(|| t!("common.close"))
                                    .on_press(move || close.detail.set(None)),
                            ),
                    )
                    .child(
                        scroll().max_h(px(160.0)).child(
                            text(move || {
                                panel
                                    .detail
                                    .get()
                                    .map(|row| row.line.to_string())
                                    .unwrap_or_default()
                            })
                            .selectable(true)
                            .text_size(px(12.5)),
                        ),
                    )
            },
        ))
        .child(clear_dialog(detail))
}

fn source_filter_bar(state: MemoryState) -> impl IntoElement {
    view()
        .flex_row()
        .gap_1()
        .children(SOURCES.map(|(target, test_id, key)| {
            let filter = state.clone();
            let selected = move || filter.source_filter.get() == target;
            crate::ui::button(crate::ui::ButtonVariant::Ghost)
                .selected(selected)
                .size(crate::ui::ButtonSize::Sm)
                .test_id(test_id)
                .on_press(move || {
                    filter.source_filter.set(target);
                    filter.revision.set(None);
                    filter.refresh();
                })
                .label(move || t!(key))
        }))
}

fn level_filter(state: MemoryState) -> impl IntoElement {
    view()
        .flex_row()
        .gap_1()
        .children(LEVELS.map(|(rank, label)| {
            let filter = state.clone();
            let selected = move || filter.min_rank.get() == rank;
            crate::ui::button(crate::ui::ButtonVariant::Ghost)
                .selected(selected)
                .size(crate::ui::ButtonSize::Sm)
                .on_press(move || {
                    filter.min_rank.set(rank);
                    filter.revision.set(None);
                    filter.refresh();
                })
                .label(move || label.to_owned())
        }))
}

fn limit_filter(state: MemoryState) -> impl IntoElement {
    view().flex_row().gap_1().children(LIMITS.map(|limit| {
        let filter = state.clone();
        let selected = move || filter.limit.get() == limit;
        crate::ui::button(crate::ui::ButtonVariant::Ghost)
            .selected(selected)
            .size(crate::ui::ButtonSize::Sm)
            .on_press(move || {
                filter.limit.set(limit);
                filter.revision.set(None);
                filter.refresh();
            })
            .label(move || format!("最近 {limit} 条"))
    }))
}

fn memory_row(state: MemoryState, item: ReadSignal<MemoryRow>) -> impl IntoElement {
    let select = state.clone();
    let highlight = state;
    let test_id = format!("log-row-{}", item.get().id);
    crate::ui::button(crate::ui::ButtonVariant::Ghost)
        .full_width()
        .selected(move || {
            highlight
                .detail
                .get()
                .is_some_and(|selected| selected.id == item.get().id)
        })
        .size(crate::ui::ButtonSize::Sm)
        .on_press(move || select.detail.set(Some(item.get())))
        .test_id(&test_id)
        .label(move || item.get().line.to_string())
}

fn clear_dialog(state: MemoryState) -> AnyElement {
    let open = state.confirm_clear;
    let cancel = state.clone();
    let confirm = state;
    crate::ui::confirm_dialog(move || open.get())
        .destructive()
        .title(|| t!("product.logs.clear_title"))
        .description(|| t!("product.logs.clear_hint"))
        .cancel_label(|| t!("product.action.cancel"))
        .confirm_label(|| t!("product.action.confirm_clear"))
        .on_cancel(move || cancel.confirm_clear.set(false))
        .on_confirm(move || {
            confirm.confirm_clear.set(false);
            confirm.service.buffer().clear();
            confirm.revision.set(None);
            confirm.detail.set(None);
            confirm.refresh();
        })
        .into_element()
}
