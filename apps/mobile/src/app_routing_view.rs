//! Android 应用包名分流页：枚举设备已安装应用，按包名一键配置「默认 / 代理 / 直连 / 拦截」，
//! 直接读写 `<data_root>/rules.toml`（`app_package` 规则），并在启动 VPN 时注入 sing-box `package_name` 路由。

use std::collections::HashMap;

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::app_routing_logic::{
    AppChoice, filter_visible_apps, load_app_action_map, persist_app_choice,
};
use crate::app_state::MobileState;
use crate::platform::{InstalledApp, current_platform};
use crate::runtime::run_async_in;
use crate::ui::{
    Tone, card, mobile_switch, pill, primary_button, secondary_button, show_toast, text_field,
};
use crate::ui_compact::{compact_action, compact_chip, empty_state};
use crate::ui_motion::ICON_APPS;
use crate::ui_overlays::mobile_modal;

#[derive(Clone, Copy)]
struct AppRoutingUiState {
    owner: Owner,
    apps: Signal<Vec<InstalledApp>>,
    actions: Signal<HashMap<String, AppChoice>>,
    search: Signal<String>,
    show_system: Signal<bool>,
    only_configured: Signal<bool>,
    manual_open: Signal<bool>,
    manual_pkg: Signal<String>,
    loading: Signal<bool>,
}

pub fn app_routing_section(app: MobileState) -> AnyElement {
    let initial_actions = load_app_action_map(&app.data_dir());
    let ui = AppRoutingUiState {
        owner: Owner::current(),
        apps: signal(Vec::new()),
        actions: signal(initial_actions),
        search: signal(String::new()),
        show_system: signal(false),
        only_configured: signal(false),
        manual_open: signal(false),
        manual_pkg: signal(String::new()),
        loading: signal(false),
    };

    load_installed_apps(ui);

    let visible_apps = move || {
        filter_visible_apps(
            ui.apps.get(),
            &ui.actions.get(),
            &ui.search.get(),
            ui.show_system.get(),
            ui.only_configured.get(),
            80,
        )
    };

    view()
        .flex_col()
        .gap_3()
        .child(header_card(app, ui))
        .child(when(
            move || ui.manual_open.get(),
            move || manual_add_card(app, ui),
        ))
        .child(when(
            move || ui.loading.get() && ui.apps.get().is_empty(),
            || {
                card().child(
                    text(|| t!("common.loading"))
                        .text_size(px(14.0))
                        .text_color(move || theme().muted_foreground),
                )
            },
        ))
        .child(when(
            move || !ui.loading.get() && ui.apps.get().is_empty(),
            move || permission_guide_card(ui),
        ))
        .child(when(
            move || !ui.loading.get() && !ui.apps.get().is_empty() && visible_apps().is_empty(),
            || {
                empty_state(
                    "mobile-app-routing-empty",
                    ICON_APPS,
                    || t!("more.app_routing.empty"),
                    None,
                )
            },
        ))
        .child(each(
            visible_apps,
            |item| item.package_name.clone(),
            move |item_sig, _| app_row_card(app, ui, item_sig),
        ))
        .into_element()
}

fn permission_guide_card(ui: AppRoutingUiState) -> impl IntoElement {
    card()
        .test_id("mobile-app-routing-perm-card")
        .child(
            text(|| t!("more.app_routing.perm_title"))
                .text_size(px(15.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            text(|| t!("more.app_routing.perm_hint"))
                .text_size(px(13.0))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(primary_button(
                    "mobile-app-routing-grant-perm",
                    || t!("more.app_routing.perm_grant"),
                    || false,
                    || {
                        if let Err(err) = current_platform().request_installed_apps_permission() {
                            show_toast(err.to_string());
                        }
                    },
                )))
                .child(secondary_button(
                    "mobile-app-routing-perm-refresh",
                    || t!("common.refresh"),
                    move || ui.loading.get(),
                    move || load_installed_apps(ui),
                )),
        )
}

fn header_card(app: MobileState, ui: AppRoutingUiState) -> impl IntoElement {
    card()
        .test_id("mobile-app-routing-header")
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(|| t!("more.app_routing.title"))
                        .text_size(px(17.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(pill(Tone::Primary, move || {
                    t!(
                        "more.app_routing.configured_count",
                        count = ui.actions.get().len()
                    )
                })),
        )
        .child(
            text(|| t!("more.app_routing.hint"))
                .text_size(px(13.0))
                .text_color(move || theme().muted_foreground),
        )
        .child(text_field(
            "mobile-app-routing-search",
            ui.search,
            || t!("more.app_routing.search_placeholder"),
            false,
        ))
        .child(
            view()
                .flex_row()
                .gap(px(6.0))
                .child(view().flex_1().child(compact_chip(
                    "mobile-app-routing-filter-all",
                    move || !ui.only_configured.get(),
                    || t!("more.app_routing.filter_all"),
                    move || ui.only_configured.set(false),
                )))
                .child(view().flex_1().child(compact_chip(
                    "mobile-app-routing-filter-configured",
                    move || ui.only_configured.get(),
                    || t!("more.app_routing.filter_configured"),
                    move || ui.only_configured.set(true),
                ))),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(|| t!("more.app_routing.show_system"))
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(13.5))
                        .text_color(move || theme().foreground),
                )
                .child(mobile_switch(
                    "mobile-app-routing-system-switch",
                    move || ui.show_system.get(),
                    || t!("more.app_routing.show_system"),
                    move |v| ui.show_system.set(v),
                )),
        )
        .child(
            view()
                .flex_row()
                .gap(px(6.0))
                .child(view().flex_1().child(compact_action(
                    "mobile-app-routing-refresh",
                    Tone::Neutral,
                    || t!("common.refresh"),
                    move || ui.loading.get(),
                    move || {
                        ui.actions.set(load_app_action_map(&app.data_dir()));
                        load_installed_apps(ui);
                    },
                )))
                .child(view().flex_1().child(compact_action(
                    "mobile-app-routing-manual-toggle",
                    Tone::Primary,
                    || t!("more.app_routing.manual_add"),
                    || false,
                    move || {
                        ui.manual_pkg.set(String::new());
                        ui.manual_open.set(true);
                    },
                ))),
        )
}

fn manual_add_card(app: MobileState, ui: AppRoutingUiState) -> AnyElement {
    let body = text_field(
        "mobile-app-routing-manual-pkg",
        ui.manual_pkg,
        || t!("more.app_routing.manual_placeholder"),
        false,
    );
    let footer = view()
        .flex_row()
        .gap_2()
        .child(view().flex_1().child(primary_button(
            "mobile-app-routing-manual-proxy",
            || t!("more.rules.action_proxy"),
            || false,
            move || apply_manual(app, ui, AppChoice::Proxy),
        )))
        .child(view().flex_1().child(secondary_button(
            "mobile-app-routing-manual-direct",
            || t!("more.rules.action_direct"),
            || false,
            move || apply_manual(app, ui, AppChoice::Direct),
        )))
        .child(view().flex_1().child(secondary_button(
            "mobile-app-routing-manual-reject",
            || t!("more.rules.action_reject"),
            || false,
            move || apply_manual(app, ui, AppChoice::Reject),
        )))
        .into_element();
    mobile_modal(
        "mobile-app-routing-manual",
        || t!("more.app_routing.manual_add"),
        move || ui.manual_open.set(false),
        body,
        Some(footer),
    )
}

fn app_row_card(
    app: MobileState,
    ui: AppRoutingUiState,
    item_sig: ReadSignal<InstalledApp>,
) -> impl IntoElement {
    let item = item_sig.get();
    let pkg = item.package_name.clone();
    let label = item.label.clone();
    let is_sys = item.is_system;

    let pkg_def = pkg.clone();
    let pkg_proxy = pkg.clone();
    let pkg_direct = pkg.clone();
    let pkg_reject = pkg.clone();
    let pkg_sel_def = pkg.clone();
    let pkg_sel_proxy = pkg.clone();
    let pkg_sel_direct = pkg.clone();
    let pkg_sel_reject = pkg.clone();
    let lbl_proxy = label.clone();
    let lbl_direct = label.clone();
    let lbl_reject = label.clone();

    card()
        .p_3()
        .gap_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_col()
                        .gap_1()
                        .child(
                            text(move || label.clone())
                                .text_size(px(15.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            text(move || pkg.clone())
                                .text_size(px(12.0))
                                .text_color(move || theme().muted_foreground),
                        ),
                )
                .child(when(
                    move || is_sys,
                    || pill(Tone::Neutral, || t!("more.app_routing.system_badge")),
                )),
        )
        .child(
            view()
                .flex_row()
                .gap(px(6.0))
                .child(view().flex_1().child(compact_chip(
                    "mobile-app-choice-default",
                    move || current_choice(ui, &pkg_sel_def) == AppChoice::Default,
                    || t!("more.app_routing.choice_default"),
                    move || set_app_choice(app, ui, &pkg_def, "", AppChoice::Default),
                )))
                .child(view().flex_1().child(compact_chip(
                    "mobile-app-choice-proxy",
                    move || current_choice(ui, &pkg_sel_proxy) == AppChoice::Proxy,
                    || t!("more.rules.action_proxy"),
                    move || set_app_choice(app, ui, &pkg_proxy, &lbl_proxy, AppChoice::Proxy),
                )))
                .child(view().flex_1().child(compact_chip(
                    "mobile-app-choice-direct",
                    move || current_choice(ui, &pkg_sel_direct) == AppChoice::Direct,
                    || t!("more.rules.action_direct"),
                    move || set_app_choice(app, ui, &pkg_direct, &lbl_direct, AppChoice::Direct),
                )))
                .child(view().flex_1().child(compact_chip(
                    "mobile-app-choice-reject",
                    move || current_choice(ui, &pkg_sel_reject) == AppChoice::Reject,
                    || t!("more.rules.action_reject"),
                    move || set_app_choice(app, ui, &pkg_reject, &lbl_reject, AppChoice::Reject),
                ))),
        )
}

fn current_choice(ui: AppRoutingUiState, pkg: &str) -> AppChoice {
    ui.actions
        .get()
        .get(pkg)
        .copied()
        .unwrap_or(AppChoice::Default)
}

fn apply_manual(app: MobileState, ui: AppRoutingUiState, choice: AppChoice) {
    let pkg = ui.manual_pkg.get().trim().to_owned();
    if pkg.is_empty() || !pkg.contains('.') {
        show_toast(t!("more.app_routing.toast.invalid_pkg"));
        return;
    }
    set_app_choice(app, ui, &pkg, &pkg, choice);
    ui.manual_pkg.set(String::new());
    ui.manual_open.set(false);
}

fn set_app_choice(
    app: MobileState,
    ui: AppRoutingUiState,
    pkg: &str,
    label: &str,
    choice: AppChoice,
) {
    match persist_app_choice(&app.data_dir(), pkg, label, choice) {
        Ok(next_map) => {
            ui.actions.set(next_map);
            haptic(Haptic::Selection);
            show_toast(t!("more.app_routing.toast.saved"));
        }
        Err(err) => {
            haptic(Haptic::Notification(HapticNotification::Error));
            show_toast(err.to_string());
        }
    }
}

fn load_installed_apps(ui: AppRoutingUiState) {
    if ui.loading.get() {
        return;
    }
    ui.loading.set(true);
    run_async_in(
        ui.owner,
        async move { current_platform().installed_apps() },
        move |res| {
            ui.loading.set(false);
            match res {
                Ok(list) => ui.apps.set(list),
                Err(err) => show_toast(err.to_string()),
            }
        },
    );
}
