//! 更多页：面向日常用户的分组功能入口列表（常用 / 分流 / 诊断与高级），
//! 点击任意项进入对应子页，顶部提供返回条，并响应 Android 返回手势。

use std::fs;
use std::path::Path;

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::app_routing_view::app_routing_section;
use crate::app_state::{MobileState, MoreSection};
use crate::backup_section::{BackupUiState, backup_section};
use crate::connections_view::connections_section;
use crate::diagnostics_view::diagnostics_section;
use crate::platform::current_platform;
use crate::rules_view::rules_section;
use crate::rulesets_view::rulesets_section;
use crate::settings_section::settings_section;
use crate::subscriptions_view::subscriptions_section;
use crate::ui::{card, primary_button, secondary_button, segment_chip, show_toast};
use crate::ui_motion::{
    ICON_ACTIVITY, ICON_APPS, ICON_ARCHIVE, ICON_CHECK_CIRCLE, ICON_CODE, ICON_PALETTE, ICON_RULES,
    ICON_SHIELD, INSTANT_MS, duration, icon_badge,
};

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
        .child(when(
            move || app.more_section.get().is_none(),
            move || menu_hub(app, logs_text, config_text),
        ))
        .child(when(
            move || app.more_section.get().is_some(),
            move || subpage_shell(app, backup, logs_text, config_text, log_tab),
        ))
        .into_element()
}

fn menu_hub(
    app: MobileState,
    logs_text: Signal<String>,
    config_text: Signal<String>,
) -> impl IntoElement {
    scroll().flex_1().min_h(px(0.0)).child(
        view()
            .flex_col()
            .gap_4()
            .p_4()
            .pb(move || px(108.0) + safe_area().bottom)
            .child(
                view()
                    .flex_col()
                    .gap_1()
                    .pt_1()
                    .child(
                        text(|| t!("more.title"))
                            .text_size(px(26.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(move || theme().foreground),
                    )
                    .child(
                        text(|| t!("more.subtitle"))
                            .text_size(px(14.0))
                            .text_color(move || theme().muted_foreground),
                    ),
            )
            .child(menu_group(
                || t!("more.group_common"),
                vec![
                    menu_row(
                        "mobile-more-tab-appearance",
                        ICON_PALETTE,
                        || t!("more.tabs.appearance"),
                        || t!("more.menu.appearance_desc"),
                        move || open_section(app, MoreSection::Appearance),
                    ),
                    menu_row(
                        "mobile-more-tab-backup",
                        ICON_ARCHIVE,
                        || t!("more.tabs.backup"),
                        || t!("more.menu.backup_desc"),
                        move || open_section(app, MoreSection::Backup),
                    ),
                    menu_row(
                        "mobile-more-tab-connections",
                        ICON_ACTIVITY,
                        || t!("more.tabs.connections"),
                        || t!("more.menu.connections_desc"),
                        move || open_section(app, MoreSection::Connections),
                    ),
                ],
            ))
            .child(menu_group(
                || t!("more.group_routing"),
                vec![
                    menu_row(
                        "mobile-more-tab-app-routing",
                        ICON_APPS,
                        || t!("more.tabs.app_routing"),
                        || t!("more.menu.app_routing_desc"),
                        move || open_section(app, MoreSection::AppRouting),
                    ),
                    menu_row(
                        "mobile-more-tab-rules",
                        ICON_RULES,
                        || t!("more.tabs.rules"),
                        || t!("more.menu.rules_desc"),
                        move || open_section(app, MoreSection::Rules),
                    ),
                    menu_row(
                        "mobile-more-tab-rulesets",
                        ICON_SHIELD,
                        || t!("more.tabs.rulesets"),
                        || t!("more.menu.rulesets_desc"),
                        move || open_section(app, MoreSection::RuleSets),
                    ),
                ],
            ))
            .child(menu_group(
                || t!("more.group_advanced"),
                vec![
                    menu_row(
                        "mobile-more-tab-diagnostics",
                        ICON_CHECK_CIRCLE,
                        || t!("more.tabs.diagnostics"),
                        || t!("more.menu.diagnostics_desc"),
                        move || open_section(app, MoreSection::Diagnostics),
                    ),
                    menu_row(
                        "mobile-more-tab-logs",
                        ICON_CODE,
                        || t!("more.tabs.logs"),
                        || t!("more.menu.logs_desc"),
                        move || {
                            logs_text.set(read_libbox_log_tail(&app.data_dir()));
                            config_text.set(read_last_start_config(&app.data_dir()));
                            open_section(app, MoreSection::Logs);
                        },
                    ),
                ],
            )),
    )
}

fn open_section(app: MobileState, section: MoreSection) {
    app.more_return_tab.set(None);
    app.more_section.set(Some(section));
    haptic(Haptic::Selection);
}

fn menu_group(title: impl Fn() -> String + 'static, rows: Vec<AnyElement>) -> impl IntoElement {
    let mut children = Vec::with_capacity(rows.len().saturating_mul(2));
    for (idx, row) in rows.into_iter().enumerate() {
        if idx > 0 {
            children.push(
                view()
                    .h(px(1.0))
                    .ml(px(68.0))
                    .mr_4()
                    .bg(move || theme().border.opacity(0.32_f32))
                    .into_element(),
            );
        }
        children.push(row);
    }
    view()
        .flex_col()
        .gap_2()
        .child(
            text(title)
                .px_1()
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().muted_foreground),
        )
        .child(
            view()
                .flex_col()
                .overflow_hidden()
                .rounded(px(22.0))
                .bg(move || theme().card)
                .border(px(1.0))
                .border_color(move || theme().border.opacity(0.32_f32))
                .children(children),
        )
}

fn menu_row(
    test_id: &'static str,
    icon: &'static str,
    title: impl Fn() -> String + 'static,
    subtitle: impl Fn() -> String + 'static,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    button()
        .test_id(test_id)
        .on_press(on_press)
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .min_h(px(64.0))
        .px_4()
        .py_3()
        .transition_colors()
        .duration(move || duration(INSTANT_MS))
        .active(|s| s.bg(move || theme().accent.opacity(0.45_f32)))
        .child(icon_badge(icon, true))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_col()
                .gap(px(2.0))
                .child(
                    text(title)
                        .text_size(px(15.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(subtitle)
                        .text_size(px(12.5))
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(
            text(|| "›".to_owned())
                .text_size(px(20.0))
                .text_color(move || theme().muted_foreground),
        )
        .into_element()
}

fn subpage_shell(
    app: MobileState,
    backup: BackupUiState,
    logs_text: Signal<String>,
    config_text: Signal<String>,
    log_tab: Signal<LogPreviewTab>,
) -> impl IntoElement {
    view()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .px_4()
                .pt_3()
                .pb_3()
                .border_b(px(1.0))
                .border_color(move || theme().border)
                .child(secondary_button(
                    "mobile-more-back",
                    || format!("‹ {}", t!("more.back")),
                    || false,
                    move || app.close_subpage(),
                ))
                .child(
                    text(move || {
                        app.more_section
                            .get()
                            .map(section_title)
                            .unwrap_or_else(|| t!("more.title"))
                    })
                    .flex_1()
                    .min_w(px(0.0))
                    .text_size(px(19.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(move || theme().foreground),
                ),
        )
        .child(
            scroll().flex_1().min_h(px(0.0)).child(
                view()
                    .flex_col()
                    .gap_4()
                    .p_4()
                    .pb(move || px(28.0) + safe_area().bottom)
                    .child(when(
                        move || app.more_section.get() == Some(MoreSection::Subscriptions),
                        move || subscriptions_section(app),
                    ))
                    .child(when(
                        move || app.more_section.get() == Some(MoreSection::AppRouting),
                        move || app_routing_section(app),
                    ))
                    .child(when(
                        move || app.more_section.get() == Some(MoreSection::Rules),
                        move || rules_section(app),
                    ))
                    .child(when(
                        move || app.more_section.get() == Some(MoreSection::RuleSets),
                        move || rulesets_section(app),
                    ))
                    .child(when(
                        move || app.more_section.get() == Some(MoreSection::Connections),
                        move || connections_section(app),
                    ))
                    .child(when(
                        move || app.more_section.get() == Some(MoreSection::Diagnostics),
                        move || diagnostics_section(app),
                    ))
                    .child(when(
                        move || app.more_section.get() == Some(MoreSection::Backup),
                        move || backup_section(app, backup),
                    ))
                    .child(when(
                        move || app.more_section.get() == Some(MoreSection::Logs),
                        move || logs_section(app, logs_text, config_text, log_tab),
                    ))
                    .child(when(
                        move || app.more_section.get() == Some(MoreSection::Appearance),
                        move || settings_section(app),
                    )),
            ),
        )
}

fn section_title(section: MoreSection) -> String {
    match section {
        MoreSection::Subscriptions => t!("subscriptions.title"),
        MoreSection::AppRouting => t!("more.tabs.app_routing"),
        MoreSection::Rules => t!("more.tabs.rules"),
        MoreSection::RuleSets => t!("more.tabs.rulesets"),
        MoreSection::Connections => t!("more.tabs.connections"),
        MoreSection::Diagnostics => t!("more.tabs.diagnostics"),
        MoreSection::Backup => t!("more.tabs.backup"),
        MoreSection::Logs => t!("more.tabs.logs"),
        MoreSection::Appearance => t!("more.tabs.appearance"),
    }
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
