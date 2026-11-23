//! 更多页：加密备份、libbox 运行日志查看与导出、OKLCH 外观与关于。

use std::fs;
use std::path::Path;

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::app_state::{MobileState, MoreSection};
use crate::backup_section::{BackupUiState, backup_section};
use crate::platform::current_platform;
use crate::theme::{AppLanguage, AppearanceMode, ThemeId, UiPrefs};
use crate::ui::{card, mobile_switch, primary_button, secondary_button, segment_chip, show_toast};

pub fn more_page(app: MobileState) -> AnyElement {
    let backup = BackupUiState::init();
    let logs_text = signal(read_libbox_log_tail(&app.data_dir()));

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
                    view()
                        .flex_row()
                        .gap_2()
                        .child(view().flex_1().child(segment_chip(
                            "mobile-more-tab-backup",
                            move || app.more_section.get() == MoreSection::Backup,
                            || t!("more.tabs.backup"),
                            move || app.more_section.set(MoreSection::Backup),
                        )))
                        .child(view().flex_1().child(segment_chip(
                            "mobile-more-tab-logs",
                            move || app.more_section.get() == MoreSection::Logs,
                            || t!("more.tabs.logs"),
                            move || {
                                logs_text.set(read_libbox_log_tail(&app.data_dir()));
                                app.more_section.set(MoreSection::Logs);
                            },
                        )))
                        .child(view().flex_1().child(segment_chip(
                            "mobile-more-tab-appearance",
                            move || app.more_section.get() == MoreSection::Appearance,
                            || t!("more.tabs.appearance"),
                            move || app.more_section.set(MoreSection::Appearance),
                        ))),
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
                        move || app.more_section.get() == MoreSection::Backup,
                        move || backup_section(app, backup),
                    ))
                    .child(when(
                        move || app.more_section.get() == MoreSection::Logs,
                        move || logs_section(app, logs_text),
                    ))
                    .child(when(
                        move || app.more_section.get() == MoreSection::Appearance,
                        move || appearance_section(app),
                    )),
            ),
        )
        .into_element()
}

fn logs_section(app: MobileState, logs_text: Signal<String>) -> impl IntoElement {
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
                .child(view().flex_1().child(secondary_button(
                    "mobile-logs-refresh",
                    || t!("common.refresh"),
                    || false,
                    move || logs_text.set(read_libbox_log_tail(&app.data_dir())),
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
                    text(move || {
                        let content = logs_text.get();
                        if content.is_empty() {
                            t!("more.logs.empty")
                        } else {
                            content
                        }
                    })
                    .text_size(px(12.0))
                    .text_color(move || theme().foreground),
                ),
        )
}

fn appearance_section(app: MobileState) -> impl IntoElement {
    view()
        .flex_col()
        .gap_4()
        .child(
            card()
                .test_id("mobile-appearance-card")
                .child(
                    text(|| t!("more.appearance.title"))
                        .text_size(px(17.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(|| t!("more.appearance.theme_label"))
                        .text_size(px(14.0))
                        .text_color(move || theme().muted_foreground),
                )
                .child(
                    view()
                        .flex_row()
                        .gap_2()
                        .child(view().flex_1().child(segment_chip(
                            "mobile-theme-lanpath",
                            move || app.prefs.get().theme == ThemeId::Lanpath,
                            || t!("more.appearance.theme_lanpath"),
                            move || {
                                let mut p: UiPrefs = app.prefs.get();
                                p.theme = ThemeId::Lanpath;
                                app.update_prefs(p);
                            },
                        )))
                        .child(view().flex_1().child(segment_chip(
                            "mobile-theme-ocean",
                            move || app.prefs.get().theme == ThemeId::Ocean,
                            || t!("more.appearance.theme_ocean"),
                            move || {
                                let mut p = app.prefs.get();
                                p.theme = ThemeId::Ocean;
                                app.update_prefs(p);
                            },
                        )))
                        .child(view().flex_1().child(segment_chip(
                            "mobile-theme-teal",
                            move || app.prefs.get().theme == ThemeId::Teal,
                            || t!("more.appearance.theme_teal"),
                            move || {
                                let mut p = app.prefs.get();
                                p.theme = ThemeId::Teal;
                                app.update_prefs(p);
                            },
                        ))),
                )
                .child(
                    text(|| t!("more.appearance.mode_label"))
                        .text_size(px(14.0))
                        .text_color(move || theme().muted_foreground),
                )
                .child(
                    view()
                        .flex_row()
                        .gap_2()
                        .child(view().flex_1().child(segment_chip(
                            "mobile-mode-system",
                            move || app.prefs.get().mode == AppearanceMode::System,
                            || t!("more.appearance.mode_system"),
                            move || {
                                let mut p = app.prefs.get();
                                p.mode = AppearanceMode::System;
                                app.update_prefs(p);
                            },
                        )))
                        .child(view().flex_1().child(segment_chip(
                            "mobile-mode-light",
                            move || app.prefs.get().mode == AppearanceMode::Light,
                            || t!("more.appearance.mode_light"),
                            move || {
                                let mut p = app.prefs.get();
                                p.mode = AppearanceMode::Light;
                                app.update_prefs(p);
                            },
                        )))
                        .child(view().flex_1().child(segment_chip(
                            "mobile-mode-dark",
                            move || app.prefs.get().mode == AppearanceMode::Dark,
                            || t!("more.appearance.mode_dark"),
                            move || {
                                let mut p = app.prefs.get();
                                p.mode = AppearanceMode::Dark;
                                app.update_prefs(p);
                            },
                        ))),
                )
                .child(
                    text(|| t!("more.appearance.language_label"))
                        .text_size(px(14.0))
                        .text_color(move || theme().muted_foreground),
                )
                .child(
                    view()
                        .flex_row()
                        .gap_2()
                        .child(view().flex_1().child(segment_chip(
                            "mobile-lang-zh",
                            move || app.prefs.get().language == AppLanguage::ZhCn,
                            || t!("more.appearance.lang_zh"),
                            move || {
                                let mut p = app.prefs.get();
                                p.language = AppLanguage::ZhCn;
                                app.update_prefs(p);
                            },
                        )))
                        .child(view().flex_1().child(segment_chip(
                            "mobile-lang-en",
                            move || app.prefs.get().language == AppLanguage::En,
                            || t!("more.appearance.lang_en"),
                            move || {
                                let mut p = app.prefs.get();
                                p.language = AppLanguage::En;
                                app.update_prefs(p);
                            },
                        ))),
                ),
        )
        .child(network_prefs_card(app))
        .child(
            card()
                .test_id("mobile-about-card")
                .child(
                    text(|| t!("more.appearance.about_title"))
                        .text_size(px(17.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(|| {
                        t!(
                            "more.appearance.about_version",
                            version = env!("CARGO_PKG_VERSION")
                        )
                    })
                    .text_size(px(14.5))
                    .text_color(move || theme().muted_foreground),
                )
                .child(
                    text(move || t!("more.appearance.about_core", core = app.core_version.get()))
                        .text_size(px(14.5))
                        .text_color(move || theme().muted_foreground),
                ),
        )
}

fn network_prefs_card(app: MobileState) -> impl IntoElement {
    card()
        .test_id("mobile-network-prefs-card")
        .child(
            text(|| t!("more.appearance.network_title"))
                .text_size(px(17.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(switch_row(
            "mobile-switch-ipv6",
            || t!("more.appearance.ipv6_label"),
            || t!("more.appearance.ipv6_hint"),
            move || app.ipv6_enabled.get(),
            move |checked| app.set_ipv6_enabled(checked),
        ))
        .child(switch_row(
            "mobile-switch-fakeip",
            || t!("more.appearance.fakeip_label"),
            || t!("more.appearance.fakeip_hint"),
            move || app.dns_fakeip_enabled.get(),
            move |checked| app.set_dns_fakeip_enabled(checked),
        ))
}

fn switch_row(
    test_id: &'static str,
    title: impl Fn() -> String + Clone + 'static,
    hint: impl Fn() -> String + 'static,
    checked: impl Fn() -> bool + Clone + 'static,
    on_change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    let a11y_label = title.clone();
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .py_1()
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_col()
                .gap_1()
                .child(
                    text(title)
                        .text_size(px(15.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(hint)
                        .text_size(px(13.0))
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(mobile_switch(test_id, checked, a11y_label, on_change))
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
