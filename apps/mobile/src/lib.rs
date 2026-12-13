//! Lanpath Android 纯 Rust NSH 应用核心库（`libnsh.so`）。

mod about_section;
#[cfg(target_os = "android")]
mod android_jni;
mod app_log;
mod app_routing_logic;
mod app_routing_view;
mod app_state;
mod appearance;
mod backup_section;
mod connections_cards;
mod connections_logic;
mod connections_view;
mod diagnostics_view;
mod domain_check;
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
mod policy;
mod proxies_service;
mod proxies_view;
mod rules_edit;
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
use nsh_icon_lucide::{Icon, Lucide};

use crate::app_state::{MobileState, MobileTab, VpnUiPhase};
use crate::ui_motion::{FAST_MS, PRESS_SCALE_COMPACT, duration, vector_icon};

/// 构建 NSH 移动端应用根（内嵌中英翻译与默认 `lanpath` OKLCH 主题）。
pub fn root() -> Root {
    let translations = i18n::translations().expect("embedded mobile locales must parse");
    Root::of::<App>()
        .app_id("com.ybakiame.lanpath")
        .tokens(theme::theme_tokens(theme::Style::Lanpath, None))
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
    let overview_offset = signal(Point::<Points>::default());
    let more_offset = signal(Point::<Points>::default());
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
                    move || overview_view::overview_page(state, overview_offset),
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
                    move || more_view::more_page(state, more_offset),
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

const ICON_OVERVIEW: Icon = Lucide::LayoutDashboard;
const ICON_PROXIES: Icon = Lucide::Network;
const ICON_OVERWRITE: Icon = Lucide::SlidersHorizontal;
const ICON_MORE: Icon = Lucide::Settings;

fn nav_item(
    test_id: &'static str,
    state: MobileState,
    target: MobileTab,
    glyph: Icon,
    label: impl Fn() -> String + 'static,
    show_badge: impl Fn() -> bool + 'static,
) -> AnyElement {
    use nsh_ui_palette::Style as VisualStyle;
    let selected = move || state.tab.get() == target;
    let style = move || state.prefs.get().style;
    let foreground = move || {
        if !selected() {
            ui_theme().muted_foreground
        } else if style() == VisualStyle::Lanpath {
            ui_theme().primary_foreground
        } else {
            ui_theme().foreground
        }
    };
    button()
        .relative()
        .selected(selected)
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
        .active(|s| s.scale(crate::ui_motion::pressed(PRESS_SCALE_COMPACT)))
        .bg(move || {
            if selected() && style() == VisualStyle::Lanpath {
                ui_theme().primary
            } else {
                transparent_black().into()
            }
        })
        .child(when(
            move || selected() && style() == VisualStyle::Midnight,
            || nav_mark().top(px(3.)),
        ))
        .child(when(
            move || selected() && style() == VisualStyle::Minimal,
            || nav_mark().bottom(px(3.)),
        ))
        .child(
            view()
                .relative()
                .items_center()
                .justify_center()
                .child(vector_icon(glyph, 19.0, foreground))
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
                .text_color(foreground)
                .truncate(),
        )
        .into_element()
}

fn nav_mark() -> View {
    view()
        .absolute()
        .w(px(24.))
        .h(px(3.))
        .rounded_full()
        .bg(move || ui_theme().primary)
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
}
