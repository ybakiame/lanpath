//! 更多页：规则管理、实时连接监控、加密备份、运行日志与配置预览、外观与网络设置。

use std::fs;
use std::path::Path;

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::app_state::{MobileState, MoreSection};
use crate::backup_section::{BackupUiState, backup_section};
use crate::connections_view::connections_section;
use crate::diagnostics_view::diagnostics_section;
use crate::overwrite_view::overwrite_section;
use crate::platform::current_platform;
use crate::rules_view::rules_section;
use crate::rulesets_view::rulesets_section;
use crate::settings_section::settings_section;
use crate::ui::{card, primary_button, secondary_button, segment_chip, show_toast};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LogPreviewTab {
    LibboxLog,
    ComposedConfig,
}

pub fn more_page(app: MobileState) -> AnyElement {
    let backup = BackupUiState::init();
    let logs_text = signal(read_libbox_log_tail(&app.data_dir()));
    let config_text = signal(read_last_start_config(&app.data_dir()));
    let log_tab = signal(LogPreviewTab::LibboxLog);

    view()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .child(
            view()
                .flex_col()
                .gap_3()
                .px_4()
                .pt_4()
                .pb_2()
                .child(
                    text(|| t!("more.title"))
                        .text_size(px(22.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || theme().foreground),
                )
                .child(
                    scroll().horizontal().child(
                        view()
                            .flex_row()
                            .gap_2()
                            .child(segment_chip(
                                "mobile-more-tab-rules",
                                move || app.more_section.get() == MoreSection::Rules,
                                || t!("more.tabs.rules"),
                                move || {
                                    app.more_section.set(MoreSection::Rules);
                                    haptic(Haptic::Selection);
                                },
                            ))
                            .child(segment_chip(
                                "mobile-more-tab-rulesets",
                                move || app.more_section.get() == MoreSection::RuleSets,
                                || t!("more.tabs.rulesets"),
                                move || {
                                    app.more_section.set(MoreSection::RuleSets);
                                    haptic(Haptic::Selection);
                                },
                            ))
                            .child(segment_chip(
                                "mobile-more-tab-connections",
                                move || app.more_section.get() == MoreSection::Connections,
                                || t!("more.tabs.connections"),
                                move || {
                                    app.more_section.set(MoreSection::Connections);
                                    haptic(Haptic::Selection);
                                },
                            ))
                            .child(segment_chip(
                                "mobile-more-tab-overwrite",
                                move || app.more_section.get() == MoreSection::Overwrite,
                                || t!("more.tabs.overwrite"),
                                move || {
                                    app.more_section.set(MoreSection::Overwrite);
                                    haptic(Haptic::Selection);
                                },
                            ))
                            .child(segment_chip(
                                "mobile-more-tab-diagnostics",
                                move || app.more_section.get() == MoreSection::Diagnostics,
                                || t!("more.tabs.diagnostics"),
                                move || {
                                    app.more_section.set(MoreSection::Diagnostics);
                                    haptic(Haptic::Selection);
                                },
                            ))
                            .child(segment_chip(
                                "mobile-more-tab-backup",
                                move || app.more_section.get() == MoreSection::Backup,
                                || t!("more.tabs.backup"),
                                move || {
                                    app.more_section.set(MoreSection::Backup);
                                    haptic(Haptic::Selection);
                                },
                            ))
                            .child(segment_chip(
                                "mobile-more-tab-logs",
                                move || app.more_section.get() == MoreSection::Logs,
                                || t!("more.tabs.logs"),
                                move || {
                                    logs_text.set(read_libbox_log_tail(&app.data_dir()));
                                    config_text.set(read_last_start_config(&app.data_dir()));
                                    app.more_section.set(MoreSection::Logs);
                                    haptic(Haptic::Selection);
                                },
                            ))
                            .child(segment_chip(
                                "mobile-more-tab-appearance",
                                move || app.more_section.get() == MoreSection::Appearance,
                                || t!("more.tabs.appearance"),
                                move || {
                                    app.more_section.set(MoreSection::Appearance);
                                    haptic(Haptic::Selection);
                                },
                            )),
                    ),
                ),
        )
        .child(
            scroll().flex_1().min_h(px(0.0)).child(
                view()
                    .flex_col()
                    .gap_4()
                    .p_4()
                    .pb(px(24.0))
                    .child(when(
                        move || app.more_section.get() == MoreSection::Rules,
                        move || rules_section(app),
                    ))
                    .child(when(
                        move || app.more_section.get() == MoreSection::RuleSets,
                        move || rulesets_section(app),
                    ))
                    .child(when(
                        move || app.more_section.get() == MoreSection::Connections,
                        move || connections_section(app),
                    ))
                    .child(when(
                        move || app.more_section.get() == MoreSection::Overwrite,
                        move || overwrite_section(app),
                    ))
                    .child(when(
                        move || app.more_section.get() == MoreSection::Diagnostics,
                        move || diagnostics_section(app),
                    ))
                    .child(when(
                        move || app.more_section.get() == MoreSection::Backup,
                        move || backup_section(app, backup),
                    ))
                    .child(when(
                        move || app.more_section.get() == MoreSection::Logs,
                        move || logs_section(app, logs_text, config_text, log_tab),
                    ))
                    .child(when(
                        move || app.more_section.get() == MoreSection::Appearance,
                        move || settings_section(app),
                    )),
            ),
        )
        .into_element()
}

fn logs_section(
    app: MobileState,
    logs_text: Signal<String>,
    config_text: Signal<String>,
    log_tab: Signal<LogPreviewTab>,
) -> impl IntoElement {
    card()
        .test_id("mobile-logs-card")
        .child(
            text(|| t!("more.logs.title"))
                .text_size(px(17.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            text(|| t!("more.logs.hint"))
                .text_size(px(14.0))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(segment_chip(
                    "mobile-logs-view-libbox",
                    move || log_tab.get() == LogPreviewTab::LibboxLog,
                    || t!("more.logs.tab_log"),
                    move || log_tab.set(LogPreviewTab::LibboxLog),
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-logs-view-config",
                    move || log_tab.get() == LogPreviewTab::ComposedConfig,
                    || t!("more.logs.tab_config"),
                    move || {
                        config_text.set(read_last_start_config(&app.data_dir()));
                        log_tab.set(LogPreviewTab::ComposedConfig);
                    },
                ))),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(secondary_button(
                    "mobile-logs-refresh",
                    || t!("common.refresh"),
                    || false,
                    move || {
                        logs_text.set(read_libbox_log_tail(&app.data_dir()));
                        config_text.set(read_last_start_config(&app.data_dir()));
                    },
                )))
                .child(view().flex_1().child(primary_button(
                    "mobile-logs-export",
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
        )
        .child(
            view()
                .p_3()
                .rounded(px(10.0))
                .bg(move || theme().background)
                .border(px(1.0))
                .border_color(move || theme().border)
                .child(
                    text(move || match log_tab.get() {
                        LogPreviewTab::LibboxLog => {
                            let content = logs_text.get();
                            if content.is_empty() {
                                t!("more.logs.empty")
                            } else {
                                content
                            }
                        }
                        LogPreviewTab::ComposedConfig => {
                            let content = config_text.get();
                            if content.is_empty() {
                                t!("more.logs.config_empty")
                            } else {
                                content
                            }
                        }
                    })
                    .text_size(px(12.0))
                    .text_color(move || theme().foreground),
                ),
        )
}

fn read_libbox_log_tail(root: &Path) -> String {
    let path = root.join("logs/libbox.log");
    let Ok(content) = fs::read_to_string(path) else {
        return String::new();
    };
    let lines: Vec<&str> = content.lines().collect();
    let start = lines.len().saturating_sub(120);
    strip_ansi_csi(&lines[start..].join("\n"))
}

fn read_last_start_config(root: &Path) -> String {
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
