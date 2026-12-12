//! 设置页区：OKLCH 外观与语言、VPN 网络偏好（IPv6 / FakeIP）与请求代理设置。

use lanpath_client::RequestProxyMode;
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::app_state::MobileState;
use crate::theme::{AppLanguage, AppearanceMode, Style as VisualStyle, ThemeId};
use crate::ui::{card, mobile_switch, primary_button, segment_chip, show_toast, text_field};

pub fn settings_section(app: MobileState) -> impl IntoElement {
    let gh_prefix_input = signal(app.github_proxy_prefix.get());

    view()
        .flex_col()
        .gap_4()
        .child(appearance_card(app))
        .child(network_prefs_card(app))
        .child(request_settings_card(app, gh_prefix_input))
}

fn appearance_card(app: MobileState) -> impl IntoElement {
    card()
        .test_id("mobile-appearance-card")
        .child(
            text(|| t!("more.appearance.title"))
                .text_size(px(17.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            text(|| t!("more.appearance.style_label"))
                .text_size(px(14.))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            view().flex_row().flex_wrap().gap_2().children(
                [
                    (VisualStyle::Lanpath, "mobile-style-lanpath", "Lanpath"),
                    (VisualStyle::Midnight, "mobile-style-midnight", "Midnight"),
                    (VisualStyle::Minimal, "mobile-style-minimal", "Minimal"),
                ]
                .into_iter()
                .map(|(style, id, label)| {
                    segment_chip(
                        id,
                        move || app.prefs.get().style == style,
                        move || label.to_owned(),
                        move || {
                            let mut prefs = app.prefs.get();
                            prefs.style = style;
                            app.update_prefs(prefs);
                        },
                    )
                }),
            ),
        )
        .child(
            text(|| t!("more.appearance.theme_label"))
                .text_size(px(14.))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            view().flex_row().flex_wrap().gap_2().children(
                [
                    (None, "mobile-theme-auto", "more.appearance.theme_auto"),
                    (
                        Some(ThemeId::Lanpath),
                        "mobile-theme-lanpath",
                        "more.appearance.theme_lanpath",
                    ),
                    (
                        Some(ThemeId::Ocean),
                        "mobile-theme-ocean",
                        "more.appearance.theme_ocean",
                    ),
                    (
                        Some(ThemeId::Teal),
                        "mobile-theme-teal",
                        "more.appearance.theme_teal",
                    ),
                ]
                .into_iter()
                .map(|(choice, id, key)| {
                    segment_chip(
                        id,
                        move || app.prefs.get().theme == choice,
                        move || t!(key),
                        move || {
                            let mut prefs = app.prefs.get();
                            prefs.theme = choice;
                            app.update_prefs(prefs);
                        },
                    )
                }),
            ),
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

fn request_settings_card(app: MobileState, gh_prefix_input: Signal<String>) -> impl IntoElement {
    card()
        .test_id("mobile-request-settings-card")
        .child(
            text(|| t!("more.settings.request_title"))
                .text_size(px(17.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            text(|| t!("more.settings.proxy_mode_label"))
                .text_size(px(13.5))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(segment_chip(
                    "mobile-req-proxy-system",
                    move || app.request_proxy_mode.get() == RequestProxyMode::System,
                    || t!("more.settings.proxy_system"),
                    move || app.set_request_proxy_mode(RequestProxyMode::System),
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-req-proxy-none",
                    move || app.request_proxy_mode.get() == RequestProxyMode::None,
                    || t!("more.settings.proxy_none"),
                    move || app.set_request_proxy_mode(RequestProxyMode::None),
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-req-proxy-core",
                    move || app.request_proxy_mode.get() == RequestProxyMode::Core,
                    || t!("more.settings.proxy_core"),
                    move || app.set_request_proxy_mode(RequestProxyMode::Core),
                ))),
        )
        .child(
            text(|| t!("more.settings.github_proxy_label"))
                .text_size(px(13.5))
                .text_color(move || theme().muted_foreground),
        )
        .child(text_field(
            "mobile-github-proxy-input",
            gh_prefix_input,
            || t!("more.settings.github_proxy_placeholder"),
            false,
        ))
        .child(primary_button(
            "mobile-github-proxy-save",
            || t!("common.save"),
            || false,
            move || {
                let raw = gh_prefix_input.get().trim().to_owned();
                if !raw.is_empty() && !(raw.starts_with("http://") || raw.starts_with("https://")) {
                    haptic(Haptic::Notification(HapticNotification::Warning));
                    show_toast(t!("more.settings.toast.invalid_prefix"));
                    return;
                }
                app.set_github_proxy_prefix(raw);
            },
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
