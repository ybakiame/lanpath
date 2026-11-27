//! Lanpath Android 纯 Rust NSH 应用核心库（`libnsh.so`）。

mod about_section;
#[cfg(target_os = "android")]
mod android_jni;
mod app_log;
mod app_routing_logic;
mod app_routing_view;
mod app_state;
mod backup_section;
mod connections_cards;
mod connections_logic;
mod connections_view;
mod diagnostics_view;
mod format;
pub mod i18n;
mod logs_section;
mod more_view;
mod overview_analytics;
mod overview_hero;
mod overview_ratio;
mod overview_view;
mod overwrite_data;
mod overwrite_dns;
mod overwrite_dns_extra;
mod overwrite_dns_modal;
mod overwrite_dns_rules;
mod overwrite_forms;
mod overwrite_outbounds;
mod overwrite_outbounds_editor;
mod overwrite_outbounds_presets;
mod overwrite_route_rules;
mod overwrite_view;
pub mod platform;
mod proxies_service;
mod proxies_view;
mod rules_form;
mod rules_view;
mod ruleset_picker;
mod rulesets_groups;
mod rulesets_market;
mod rulesets_view;
mod runtime;
mod settings_section;
pub mod storage;
mod subscriptions_view;
mod telemetry;
pub mod theme;
mod ui;
mod ui_compact;
mod ui_motion;
mod ui_overlays;
pub mod vpn_service;

use nsh_base::{button, theme as ui_theme};
use nsh_core::element::Root;
use nsh_core::prelude::*;

use crate::app_state::{MobileState, MobileTab, VpnUiPhase};
use crate::ui_motion::{FAST_MS, PRESS_SCALE_COMPACT, duration, vector_icon};

/// 构建 NSH 移动端应用根（内嵌中英翻译与默认 `lanpath` OKLCH 主题）。
pub fn root() -> Root {
    let translations = i18n::translations().expect("embedded mobile locales must parse");
    Root::of::<App>()
        .app_id("com.ybakiame.lanpath")
        .tokens(theme::theme_tokens(theme::ThemeId::Lanpath))
        .translations(translations)
}

#[component]
pub fn App() -> impl IntoElement {
    let state = MobileState::init();
    on_back_press(move || {
        if state.tab.get() == MobileTab::More && state.more_section.get().is_some() {
            state.close_subpage();
            true
        } else if state.tab.get() == MobileTab::Overwrite && state.overwrite_slice.get().is_some() {
            state.close_overwrite_slice();
            true
        } else if state.tab.get() != MobileTab::Overview {
            state.tab.set(MobileTab::Overview);
            haptic(Haptic::Selection);
            true
        } else {
            false
        }
    });
    let show_dock = move || {
        let in_more_sub = state.tab.get() == MobileTab::More && state.more_section.get().is_some();
        let in_overwrite_sub =
            state.tab.get() == MobileTab::Overwrite && state.overwrite_slice.get().is_some();
        !(in_more_sub || in_overwrite_sub)
    };
    view()
        .relative()
        .flex_1()
        .flex_col()
        .bg(move || ui_theme().background)
        .text_color(move || ui_theme().foreground)
        .pt(move || safe_area().top)
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .flex_col()
                .child(when(
                    move || state.tab.get() == MobileTab::Overview,
                    move || overview_view::overview_page(state),
                ))
                .child(when(
                    move || state.tab.get() == MobileTab::Proxies,
                    move || proxies_view::proxies_page(state),
                ))
                .child(when(
                    move || state.tab.get() == MobileTab::Overwrite,
                    move || overwrite_view::overwrite_page(state),
                ))
                .child(when(
                    move || state.tab.get() == MobileTab::More,
                    move || more_view::more_page(state),
                )),
        )
        .child(when(show_dock, move || floating_nav_bar(state)))
        .child(ui::toast_host())
}

fn floating_nav_bar(state: MobileState) -> impl IntoElement {
    view()
        .test_id("mobile-bottom-nav")
        .absolute()
        .left(px(16.0))
        .right(px(16.0))
        .bottom(move || px(12.0) + safe_area().bottom)
        .z_index(200)
        .flex_row()
        .items_center()
        .justify_between()
        .gap_1()
        .p(px(6.0))
        .rounded_full()
        .bg(move || ui_theme().popover)
        .border(px(1.0))
        .border_color(move || ui_theme().border.opacity(0.45_f32))
        .shadow_lg()
        .child(nav_item(
            "mobile-nav-overview",
            state,
            MobileTab::Overview,
            ICON_OVERVIEW,
            || t!("nav.overview"),
            move || state.phase.get() == VpnUiPhase::Error,
        ))
        .child(nav_item(
            "mobile-nav-proxies",
            state,
            MobileTab::Proxies,
            ICON_PROXIES,
            || t!("nav.proxies"),
            || false,
        ))
        .child(nav_item(
            "mobile-nav-overwrite",
            state,
            MobileTab::Overwrite,
            ICON_OVERWRITE,
            || t!("nav.overwrite"),
            || false,
        ))
        .child(nav_item(
            "mobile-nav-more",
            state,
            MobileTab::More,
            ICON_MORE,
            || t!("nav.more"),
            || false,
        ))
}

const ICON_OVERVIEW: &str = "<rect x='3' y='3' width='7' height='7' rx='1.5'/><rect x='14' y='3' width='7' height='7' rx='1.5'/><rect x='3' y='14' width='7' height='7' rx='1.5'/><rect x='14' y='14' width='7' height='7' rx='1.5'/>";
const ICON_PROXIES: &str = "<circle cx='6' cy='6' r='2.5'/><circle cx='18' cy='6' r='2.5'/><circle cx='12' cy='18' r='2.5'/><path d='M7.2 8.2l3.6 7.4M16.8 8.2l-3.6 7.4'/>";
const ICON_OVERWRITE: &str =
    "<path d='M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M2 14h4M10 8h4M18 16h4'/>";
const ICON_MORE: &str = "<circle cx='12' cy='12' r='3'/><path d='M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.85 1 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z'/>";

fn nav_item(
    test_id: &'static str,
    state: MobileState,
    target: MobileTab,
    icon_paths: &'static str,
    label: impl Fn() -> String + 'static,
    show_badge: impl Fn() -> bool + 'static,
) -> AnyElement {
    let selected = move || state.tab.get() == target;
    button()
        .test_id(test_id)
        .on_press(move || {
            if state.tab.get() != target {
                if target == MobileTab::More {
                    state.more_section.set(None);
                    state.more_return_tab.set(None);
                } else if target == MobileTab::Overwrite {
                    state.overwrite_slice.set(None);
                }
                state.tab.set(target);
                haptic(Haptic::Selection);
            } else if target == MobileTab::More && state.more_section.get().is_some() {
                state.more_section.set(None);
                state.more_return_tab.set(None);
                haptic(Haptic::Selection);
            } else if target == MobileTab::Overwrite && state.overwrite_slice.get().is_some() {
                state.overwrite_slice.set(None);
                haptic(Haptic::Selection);
            }
        })
        .flex_1()
        .min_h(px(52.0))
        .px_2()
        .py(px(8.0))
        .rounded_full()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(5.0))
        .transition_colors()
        .transition_transform()
        .duration(move || duration(FAST_MS))
        .active(|s| {
            s.scale(if reduce_motion() {
                1.0
            } else {
                PRESS_SCALE_COMPACT
            })
        })
        .bg(move || {
            if selected() {
                ui_theme().primary
            } else {
                transparent_black().into()
            }
        })
        .child(
            view()
                .relative()
                .items_center()
                .justify_center()
                .child(vector_icon(icon_paths, 19.0, move || {
                    if selected() {
                        ui_theme().primary_foreground
                    } else {
                        ui_theme().muted_foreground
                    }
                }))
                .child(when(show_badge, || {
                    view()
                        .absolute()
                        .top(px(-2.0))
                        .right(px(-3.0))
                        .size(px(6.0))
                        .rounded_full()
                        .bg(move || ui_theme().destructive)
                })),
        )
        .child(
            text(label)
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    if selected() {
                        ui_theme().primary_foreground
                    } else {
                        ui_theme().muted_foreground
                    }
                })
                .truncate(),
        )
        .into_element()
}
