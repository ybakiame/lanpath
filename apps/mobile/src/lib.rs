//! Lanpath Android 纯 Rust NSH 应用核心库（`libnsh.so`）。

#[cfg(target_os = "android")]
mod android_jni;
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
mod more_view;
mod overview_analytics;
mod overview_ratio;
mod overview_view;
mod overwrite_dns;
mod overwrite_dns_extra;
mod overwrite_forms;
mod overwrite_outbounds;
mod overwrite_outbounds_editor;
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
mod ui_overlays;
pub mod vpn_service;

use nsh_base::{button, theme as ui_theme};
use nsh_core::element::{ImageSrc, Root};
use nsh_core::prelude::*;

use crate::app_state::{MobileState, MobileTab, VpnUiPhase};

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
        } else if state.tab.get() != MobileTab::Overview {
            state.tab.set(MobileTab::Overview);
            haptic(Haptic::Selection);
            true
        } else {
            false
        }
    });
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
        .child(when(
            move || !(state.tab.get() == MobileTab::More && state.more_section.get().is_some()),
            move || bottom_nav_bar(state),
        ))
        .child(ui::toast_host())
}

fn bottom_nav_bar(state: MobileState) -> impl IntoElement {
    view()
        .test_id("mobile-bottom-nav")
        .flex_row()
        .items_center()
        .justify_between()
        .px_2()
        .pt_2()
        .pb(move || px(10.0) + safe_area().bottom)
        .bg(move || ui_theme().card)
        .border_t(px(1.0))
        .border_color(move || ui_theme().border)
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

const ICON_OVERVIEW: &str = "<path d='M12 2L4 5v6.09c0 5.05 3.41 9.76 8 10.91 4.59-1.15 8-5.86 8-10.91V5l-8-3z'/><path d='M9 12l2 2 4-4'/>";
const ICON_PROXIES: &str = "<circle cx='6' cy='6' r='2.5'/><circle cx='18' cy='6' r='2.5'/><circle cx='12' cy='18' r='2.5'/><path d='M7.2 8.2l3.6 7.4M16.8 8.2l-3.6 7.4'/>";
const ICON_OVERWRITE: &str =
    "<path d='M12 2L2 7l10 5 10-5-10-5z'/><path d='M2 12l10 5 10-5'/><path d='M2 17l10 5 10-5'/>";
const ICON_MORE: &str =
    "<path d='M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M2 14h4M10 8h4M18 16h4'/>";

fn nav_item(
    test_id: &'static str,
    state: MobileState,
    target: MobileTab,
    icon_paths: &'static str,
    label: impl Fn() -> String + 'static,
    show_badge: impl Fn() -> bool + 'static,
) -> AnyElement {
    let selected = move || state.tab.get() == target;
    let icon_src = ImageSrc::svg_markup(&format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='1.9' stroke-linecap='round' stroke-linejoin='round'>{icon_paths}</svg>"
    ));
    button()
        .test_id(test_id)
        .on_press(move || {
            if state.tab.get() != target {
                if target == MobileTab::More {
                    state.more_section.set(None);
                    state.more_return_tab.set(None);
                }
                state.tab.set(target);
                haptic(Haptic::Selection);
            } else if target == MobileTab::More && state.more_section.get().is_some() {
                state.more_section.set(None);
                state.more_return_tab.set(None);
                haptic(Haptic::Selection);
            }
        })
        .flex_1()
        .min_h(px(62.0))
        .flex_col()
        .items_center()
        .justify_center()
        .gap_1()
        .child(
            view()
                .relative()
                .flex_row()
                .items_center()
                .justify_center()
                .w(px(62.0))
                .h(px(32.0))
                .rounded_full()
                .bg(move || {
                    if selected() {
                        ui_theme().accent
                    } else {
                        transparent_black().into()
                    }
                })
                .child(
                    svg(icon_src)
                        .size(px(21.0))
                        .flex_none()
                        .accessibility_elements_hidden(true)
                        .tint_color(move || {
                            if selected() {
                                ui_theme().primary
                            } else {
                                ui_theme().muted_foreground
                            }
                        }),
                )
                .child(when(show_badge, || {
                    view()
                        .absolute()
                        .top(px(4.0))
                        .right(px(14.0))
                        .size(px(7.0))
                        .rounded_full()
                        .bg(move || ui_theme().destructive)
                })),
        )
        .child(
            text(label)
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if selected() {
                        ui_theme().primary
                    } else {
                        ui_theme().muted_foreground
                    }
                }),
        )
        .into_element()
}
