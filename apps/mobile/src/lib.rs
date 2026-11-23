//! Lanpath Android 纯 Rust NSH 应用核心库（`libnsh.so`）。

#[cfg(target_os = "android")]
mod android_jni;
mod app_state;
mod backup_section;
pub mod i18n;
mod more_view;
mod overview_view;
pub mod platform;
mod proxies_service;
mod proxies_view;
mod runtime;
pub mod storage;
mod subscriptions_view;
pub mod theme;
mod ui;
pub mod vpn_service;

use nsh_base::{button, theme as ui_theme};
use nsh_core::element::Root;
use nsh_core::mobile::{TabBarItem, tab_bar};
use nsh_core::platform::Os;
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
        if state.tab.get() != MobileTab::Overview {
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
                    move || state.tab.get() == MobileTab::Subscriptions,
                    move || subscriptions_view::subscriptions_page(state),
                ))
                .child(when(
                    move || state.tab.get() == MobileTab::More,
                    move || more_view::more_page(state),
                )),
        )
        .child(bottom_nav_bar(state))
        .child(ui::toast_host())
}

fn bottom_nav_bar(state: MobileState) -> AnyElement {
    if cfg!(any(target_os = "android", target_os = "ios")) && matches!(os(), Os::Android | Os::Ios)
    {
        tab_bar()
            .test_id("mobile-bottom-nav")
            .w_full()
            .items(move || {
                let _lang = state.prefs.get().language;
                let mut overview = TabBarItem::new(t!("nav.overview")).icon("ic_tab_overview");
                if state.phase.get() == VpnUiPhase::Error {
                    overview = overview.badge("");
                }
                vec![
                    overview,
                    TabBarItem::new(t!("nav.proxies")).icon("ic_tab_proxies"),
                    TabBarItem::new(t!("nav.subscriptions")).icon("ic_tab_subscriptions"),
                    TabBarItem::new(t!("nav.more")).icon("ic_tab_more"),
                ]
            })
            .selected_index(move || state.tab.get().index())
            .on_change(move |index: &u32| {
                let next = MobileTab::from_index(*index);
                if state.tab.get() != next {
                    state.tab.set(next);
                    haptic(Haptic::Selection);
                }
            })
            .into_element()
    } else {
        fallback_bottom_nav_bar(state).into_element()
    }
}

fn fallback_bottom_nav_bar(state: MobileState) -> impl IntoElement {
    view()
        .test_id("mobile-bottom-nav")
        .flex_row()
        .items_center()
        .justify_between()
        .px_2()
        .pt_2()
        .pb(move || px(8.0) + safe_area().bottom)
        .bg(move || ui_theme().card)
        .border_t(px(1.0))
        .border_color(move || ui_theme().border)
        .child(nav_item(
            "mobile-nav-overview",
            state,
            MobileTab::Overview,
            || t!("nav.overview"),
        ))
        .child(nav_item(
            "mobile-nav-proxies",
            state,
            MobileTab::Proxies,
            || t!("nav.proxies"),
        ))
        .child(nav_item(
            "mobile-nav-subscriptions",
            state,
            MobileTab::Subscriptions,
            || t!("nav.subscriptions"),
        ))
        .child(nav_item("mobile-nav-more", state, MobileTab::More, || {
            t!("nav.more")
        }))
}

fn nav_item(
    test_id: &'static str,
    state: MobileState,
    target: MobileTab,
    label: impl Fn() -> String + 'static,
) -> AnyElement {
    let selected = move || state.tab.get() == target;
    button()
        .test_id(test_id)
        .on_press(move || state.tab.set(target))
        .flex_1()
        .min_h(px(48.0))
        .flex_col()
        .items_center()
        .justify_center()
        .gap_1()
        .rounded(px(10.0))
        .bg(move || {
            if selected() {
                ui_theme().accent
            } else {
                transparent_black().into()
            }
        })
        .child(
            text(label)
                .text_size(px(13.5))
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
