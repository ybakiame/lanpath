//! 更多页的分组入口与二级页面。日志和备份状态在进入对应页面时初始化。

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::about_section::{about_section, disclaimer_section};
use crate::app_log::read_app_log_tail;
use crate::app_routing_view::app_routing_section;
use crate::app_state::{MobileState, MoreSection};
use crate::backup_section::{BackupUiState, backup_section};
use crate::connections_view::connections_section;
use crate::diagnostics_view::diagnostics_section;
use crate::logs_section::{
    LogPreviewTab, logs_section, read_last_start_config, read_libbox_log_tail,
};
use crate::rules_view::rules_section;
use crate::rulesets_view::rulesets_section;
use crate::settings_section::settings_section;
use crate::subscriptions_view::subscriptions_section;
use crate::ui::subpage_header;
use crate::ui_motion::{
    ICON_ACTIVITY, ICON_APPS, ICON_ARCHIVE, ICON_CHECK_CIRCLE, ICON_CODE, ICON_FILE_TEXT,
    ICON_INFO, ICON_PALETTE, ICON_RULES, ICON_SHIELD, ICON_SHIELD_ALERT, INSTANT_MS, duration,
};

pub fn more_page(app: MobileState, offset: Signal<Point<Points>>) -> AnyElement {
    view()
        .flex_1()
        .flex_col()
        .min_h(px(0.))
        .child(when(
            move || app.more_section.get().is_none(),
            move || menu_hub(app, offset),
        ))
        .child(when(
            move || app.more_section.get().is_some(),
            move || subpage_shell(app),
        ))
        .into_element()
}
fn menu_hub(app: MobileState, offset: Signal<Point<Points>>) -> impl IntoElement {
    let row = move |id, icon, section| {
        menu_row(
            id,
            icon,
            move || section_title(section),
            move || app.open_more(section),
        )
    };
    crate::ui::page_scroll(offset)
        .test_id("mobile-more-scroll")
        .child(
            view()
                .flex_col()
                .gap_3()
                .p_3()
                .pb(move || px(108.) + safe_area().bottom)
                .child(
                    text(|| t!("more.title"))
                        .px_1()
                        .text_size(px(22.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || theme().foreground),
                )
                .child(menu_group(
                    || t!("more.group_common"),
                    vec![
                        row(
                            "mobile-more-tab-subscriptions",
                            ICON_FILE_TEXT,
                            MoreSection::Subscriptions,
                        ),
                        row(
                            "mobile-more-tab-connections",
                            ICON_ACTIVITY,
                            MoreSection::Connections,
                        ),
                        row(
                            "mobile-more-tab-appearance",
                            ICON_PALETTE,
                            MoreSection::Appearance,
                        ),
                    ],
                ))
                .child(menu_group(
                    || t!("more.group_routing"),
                    vec![
                        row("mobile-more-tab-rules", ICON_RULES, MoreSection::Rules),
                        row(
                            "mobile-more-tab-rulesets",
                            ICON_SHIELD,
                            MoreSection::RuleSets,
                        ),
                        row(
                            "mobile-more-tab-app-routing",
                            ICON_APPS,
                            MoreSection::AppRouting,
                        ),
                    ],
                ))
                .child(menu_group(
                    || t!("more.group_advanced"),
                    vec![
                        row("mobile-more-tab-backup", ICON_ARCHIVE, MoreSection::Backup),
                        row(
                            "mobile-more-tab-diagnostics",
                            ICON_CHECK_CIRCLE,
                            MoreSection::Diagnostics,
                        ),
                        row("mobile-more-tab-logs", ICON_CODE, MoreSection::Logs),
                    ],
                ))
                .child(menu_group(
                    || t!("more.group_other"),
                    vec![
                        row("mobile-more-tab-about", ICON_INFO, MoreSection::About),
                        row(
                            "mobile-more-tab-disclaimer",
                            ICON_SHIELD_ALERT,
                            MoreSection::Disclaimer,
                        ),
                    ],
                )),
        )
}

fn menu_group(title: impl Fn() -> String + 'static, rows: Vec<AnyElement>) -> impl IntoElement {
    let mut children = Vec::with_capacity(rows.len().saturating_mul(2));
    for (idx, row) in rows.into_iter().enumerate() {
        if idx > 0 {
            children.push(
                view()
                    .h(px(1.0))
                    .ml(px(48.0))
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
                .rounded(crate::theme::panel_radius)
                .bg(move || theme().card)
                .border(px(1.0))
                .border_color(move || theme().border.opacity(0.32_f32))
                .children(children),
        )
}

fn menu_row(
    test_id: &'static str,
    icon: nsh_icon_lucide::Icon,
    title: impl Fn() -> String + 'static,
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
        .min_h(px(52.0))
        .px_4()
        .py_1()
        .transition_colors()
        .duration(move || duration(INSTANT_MS))
        .active(|s| s.bg(move || theme().accent.opacity(0.45_f32)))
        .child(crate::ui_motion::vector_icon(icon, 20., move || {
            theme().primary
        }))
        .child(
            text(title)
                .flex_1()
                .min_w(px(0.))
                .text_size(px(15.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().foreground),
        )
        .child(crate::ui_motion::vector_icon(
            nsh_icon_lucide::Lucide::ChevronRight,
            20.0,
            move || theme().muted_foreground,
        ))
        .into_element()
}

fn subpage_shell(app: MobileState) -> impl IntoElement {
    view()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .child(subpage_header(
            "mobile-more-back",
            move || {
                app.more_section
                    .get()
                    .map(section_title)
                    .unwrap_or_else(|| t!("more.title"))
            },
            None,
            move || app.close_subpage(),
        ))
        .child(
            scroll().flex_1().min_h(px(0.0)).child(
                view()
                    .flex_col()
                    .gap_3()
                    .p_3()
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
                        move || backup_section(app, BackupUiState::init()),
                    ))
                    .child(when(
                        move || app.more_section.get() == Some(MoreSection::Logs),
                        move || {
                            let root = app.data_dir();
                            logs_section(
                                app,
                                signal(read_libbox_log_tail(&root)),
                                signal(read_app_log_tail(&root)),
                                signal(read_last_start_config(&root)),
                                signal(LogPreviewTab::CoreLog),
                            )
                        },
                    ))
                    .child(when(
                        move || app.more_section.get() == Some(MoreSection::Appearance),
                        move || settings_section(app),
                    ))
                    .child(when(
                        move || app.more_section.get() == Some(MoreSection::About),
                        move || about_section(app),
                    ))
                    .child(when(
                        move || app.more_section.get() == Some(MoreSection::Disclaimer),
                        disclaimer_section,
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
        MoreSection::About => t!("more.tabs.about"),
        MoreSection::Disclaimer => t!("more.tabs.disclaimer"),
    }
}
