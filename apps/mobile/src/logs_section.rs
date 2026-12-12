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
use crate::ui_compact::{compact_chip, icon_button};
use crate::ui_motion::{ICON_REFRESH, ICON_SHARE};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogPreviewTab {
    CoreLog,
    AppLog,
    ComposedConfig,
}

pub fn logs_section(
    app: MobileState,
    logs_text: Signal<String>,
    app_logs_text: Signal<String>,
    config_text: Signal<String>,
    log_tab: Signal<LogPreviewTab>,
) -> impl IntoElement {
    let query = signal(String::new());
    let preview = computed(move || {
        let content = match log_tab.get() {
            LogPreviewTab::CoreLog => logs_text,
            LogPreviewTab::AppLog => app_logs_text,
            LogPreviewTab::ComposedConfig => config_text,
        };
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
    view()
        .test_id("mobile-logs-card")
        .flex_col()
        .gap(px(10.0))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(compact_chip(
                            "mobile-logs-view-libbox",
                            move || log_tab.get() == LogPreviewTab::CoreLog,
                            || t!("more.logs.tab_core"),
                            move || {
                                logs_text.set(read_libbox_log_tail(&app.data_dir()));
                                query.set(String::new());
                                log_tab.set(LogPreviewTab::CoreLog);
                            },
                        ))
                        .child(compact_chip(
                            "mobile-logs-view-app",
                            move || log_tab.get() == LogPreviewTab::AppLog,
                            || t!("more.logs.tab_app"),
                            move || {
                                app_logs_text.set(read_app_log_tail(&app.data_dir()));
                                query.set(String::new());
                                log_tab.set(LogPreviewTab::AppLog);
                            },
                        ))
                        .child(compact_chip(
                            "mobile-logs-view-config",
                            move || log_tab.get() == LogPreviewTab::ComposedConfig,
                            || t!("more.logs.tab_config"),
                            move || {
                                config_text.set(read_last_start_config(&app.data_dir()));
                                query.set(String::new());
                                log_tab.set(LogPreviewTab::ComposedConfig);
                            },
                        )),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(2.0))
                        .child(icon_button(
                            "mobile-logs-refresh",
                            ICON_REFRESH,
                            || t!("common.refresh"),
                            || false,
                            move || {
                                let root = app.data_dir();
                                logs_text.set(read_libbox_log_tail(&root));
                                app_logs_text.set(read_app_log_tail(&root));
                                config_text.set(read_last_start_config(&root));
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
                ),
        )
        .child(crate::ui::text_field(
            "mobile-logs-search",
            query,
            || t!("more.logs.search"),
            false,
        ))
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
