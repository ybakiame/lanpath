//! 日志与合成配置预览页区：区分查看核心日志（清洗后的 `libbox.log`）、应用日志
//! （`app.log`）与最近一次启动配置快照，并支持一键打包导出。

use std::fs;
use std::path::Path;

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::app_log::read_app_log_tail;
use crate::app_state::MobileState;
use crate::platform::current_platform;
use crate::ui::{card, show_toast};
use crate::ui_compact::icon_button;
use crate::ui_motion::{ICON_REFRESH, ICON_SHARE};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogPreviewTab {
    CoreLog,
    AppLog,
    ComposedConfig,
}

fn read_tab(root: &Path, tab: LogPreviewTab) -> String {
    match tab {
        LogPreviewTab::CoreLog => read_libbox_log_tail(root),
        LogPreviewTab::AppLog => read_app_log_tail(root),
        LogPreviewTab::ComposedConfig => read_last_start_config(root),
    }
}
pub fn logs_section(app: MobileState) -> impl IntoElement {
    let query = signal(String::new());
    let log_tab = signal(LogPreviewTab::CoreLog);
    let content = signal(read_tab(&app.data_dir(), log_tab.get()));
    let preview = computed(move || {
        let key = query.get().trim().to_lowercase();
        if key.is_empty() {
            return content.get();
        }
        content.with(|text| {
            text.lines()
                .filter(|line| line.to_lowercase().contains(&key))
                .collect::<Vec<_>>()
                .join("\n")
        })
    });
    let mut tabs = view().flex_row().gap_1();
    for (id, tab) in [
        ("mobile-logs-view-libbox", LogPreviewTab::CoreLog),
        ("mobile-logs-view-app", LogPreviewTab::AppLog),
        ("mobile-logs-view-config", LogPreviewTab::ComposedConfig),
    ] {
        tabs = tabs.child(view().flex_1().child(crate::ui::segment_chip(
            id,
            move || log_tab.get() == tab,
            move || match tab {
                LogPreviewTab::CoreLog => t!("more.logs.tab_core"),
                LogPreviewTab::AppLog => t!("more.logs.tab_app"),
                LogPreviewTab::ComposedConfig => t!("more.logs.tab_config"),
            },
            move || {
                if log_tab.get() != tab {
                    query.set(String::new());
                    content.set(read_tab(&app.data_dir(), tab));
                    log_tab.set(tab);
                }
            },
        )));
    }
    view()
        .test_id("mobile-logs-card")
        .flex_col()
        .flex_1()
        .min_h(px(0.))
        .p_3()
        .pb(move || safe_area().bottom + px(12.))
        .gap_2()
        .child(tabs)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .child(view().flex_1().min_w(px(0.)).child(crate::ui::text_field(
                    "mobile-logs-search",
                    query,
                    || t!("more.logs.search"),
                    false,
                )))
                .child(icon_button(
                    "mobile-logs-refresh",
                    ICON_REFRESH,
                    || t!("common.refresh"),
                    || false,
                    move || {
                        content.set(read_tab(&app.data_dir(), log_tab.get()));
                    },
                ))
                .child(icon_button(
                    "mobile-logs-export",
                    ICON_SHARE,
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
                )),
        )
        .child(
            scroll()
                .test_id("mobile-logs-body")
                .flex_1()
                .min_h(px(0.))
                .child(
                    card().p_3().child(
                        text(move || {
                            let body = preview.get();
                            if !body.is_empty() {
                                return body;
                            }
                            if !query.get().trim().is_empty() {
                                return t!("more.logs.no_match");
                            }
                            match log_tab.get() {
                                LogPreviewTab::CoreLog => t!("more.logs.empty"),
                                LogPreviewTab::AppLog => t!("more.logs.app_empty"),
                                LogPreviewTab::ComposedConfig => t!("more.logs.config_empty"),
                            }
                        })
                        .selectable(true)
                        .text_size(px(13.0))
                        .text_color(move || theme().foreground),
                    ),
                ),
        )
}

pub fn read_libbox_log_tail(root: &Path) -> String {
    let path = root.join("logs/libbox.log");
    let Ok(content) = fs::read_to_string(path) else {
        return String::new();
    };
    let lines: Vec<&str> = content.lines().collect();
    let start = lines.len().saturating_sub(120);
    strip_ansi_csi(&lines[start..].join("\n"))
}

pub fn read_last_start_config(root: &Path) -> String {
    let path = root.join("logs/last_start_config.json");
    let Ok(content) = fs::read_to_string(path) else {
        return String::new();
    };
    let lines: Vec<&str> = content.lines().collect();
    if lines.len() > 260 {
        format!(
            "{}\n… ({} lines total)",
            lines[..260].join("\n"),
            lines.len()
        )
    } else {
        content
    }
}

fn strip_ansi_csi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
            continue;
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::strip_ansi_csi;

    #[test]
    fn strip_ansi_csi_removes_sgr_sequences() {
        let raw = "[2026-11-23] \x1b[36mINFO\x1b[0m[0000] \x1b[38;5;101m123\x1b[0m ok";
        assert_eq!(strip_ansi_csi(raw), "[2026-11-23] INFO[0000] 123 ok");
    }
}
