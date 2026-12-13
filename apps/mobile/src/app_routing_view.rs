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

    let selected = signal(None::<InstalledApp>);
    let limit = signal(40usize);
    let matches = computed(move || {
        filter_visible_apps(
            ui.apps.get(),
            &ui.actions.get(),
            &ui.search.get(),
            ui.show_system.get(),
            ui.only_configured.get(),
            usize::MAX,
        )
    });
    let visible_apps =
        move || matches.with(|items| items.iter().take(limit.get()).cloned().collect::<Vec<_>>());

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
            move |item_sig, _| app_row_card(ui, item_sig, selected),
        ))
        .child(when(
            move || matches.with(Vec::len) > limit.get(),
            move || {
                secondary_button(
                    "mobile-app-more",
                    || t!("common.show_more"),
                    || false,
                    move || limit.update(|v| *v += 40),
                )
            },
        ))
        .child(when(
            move || selected.get().is_some(),
            move || choice_modal(app, ui, selected),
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

fn choice_label(choice: AppChoice) -> String {
    match choice {
        AppChoice::Default => t!("more.app_routing.choice_default"),
        AppChoice::Proxy => t!("more.rules.action_proxy"),
        AppChoice::Direct => t!("more.rules.action_direct"),
        AppChoice::Reject => t!("more.rules.action_reject"),
    }
}

fn app_row_card(
    ui: AppRoutingUiState,
    item: ReadSignal<InstalledApp>,
    selected: Signal<Option<InstalledApp>>,
) -> impl IntoElement {
    card().p_2().child(
        nsh_base::button()
            .test_id("mobile-app-choice")
            .w_full()
            .min_h(px(48.))
            .flex_row()
            .items_center()
            .gap_2()
            .active(|s| s.bg(move || theme().accent))
            .on_press(move || selected.set(Some(item.get())))
            .child(
                view()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.))
                    .gap_1()
                    .child(
                        text(move || item.get().label)
                            .truncate()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(move || theme().foreground),
                    )
                    .child(when(
                        move || item.with(|i| i.package_name != i.label),
                        move || {
                            text(move || item.get().package_name)
                                .truncate()
                                .text_size(px(12.))
                                .text_color(move || theme().muted_foreground)
                        },
                    )),
            )
            .child(when(
                move || item.get().is_system,
                || pill(Tone::Neutral, || t!("more.app_routing.system_badge")),
            ))
            .child(
                text(move || {
                    choice_label(ui.actions.with(|m| {
                        m.get(&item.get().package_name)
                            .copied()
                            .unwrap_or(AppChoice::Default)
                    }))
                })
                .text_color(move || theme().primary),
            )
            .child(crate::ui_motion::vector_icon(
                nsh_icon_lucide::Lucide::ChevronRight,
                16.,
                move || theme().muted_foreground,
            )),
    )
}

fn choice_modal(
    app: MobileState,
    ui: AppRoutingUiState,
    selected: Signal<Option<InstalledApp>>,
) -> AnyElement {
    let Some(item) = selected.get() else {
        return view().into_element();
    };
    let current = ui.actions.with(|m| {
        m.get(&item.package_name)
            .copied()
            .unwrap_or(AppChoice::Default)
    });
    let mut body = view()
        .flex_col()
        .gap_2()
        .child(text(item.package_name).text_color(move || theme().muted_foreground));
    for (id, choice) in [
        ("mobile-app-choice-default", AppChoice::Default),
        ("mobile-app-choice-proxy", AppChoice::Proxy),
        ("mobile-app-choice-direct", AppChoice::Direct),
        ("mobile-app-choice-reject", AppChoice::Reject),
    ] {
        let apply = move || {
            if let Some(item) = selected.get()
                && (choice == current
                    || set_app_choice(app, ui, &item.package_name, &item.label, choice))
            {
                selected.set(None);
            }
        };
        body = body.child(if choice == current {
            primary_button(id, move || choice_label(choice), || false, apply)
        } else {
            secondary_button(id, move || choice_label(choice), || false, apply)
        });
    }
    mobile_modal(
        "mobile-app-choice-modal",
        move || item.label.clone(),
        move || selected.set(None),
        body,
        None,
    )
}

fn apply_manual(app: MobileState, ui: AppRoutingUiState, choice: AppChoice) {
    let pkg = ui.manual_pkg.get().trim().to_owned();
    if pkg.is_empty() || !pkg.contains('.') {
        show_toast(t!("more.app_routing.toast.invalid_pkg"));
        return;
    }
    if !set_app_choice(app, ui, &pkg, &pkg, choice) {
        return;
    }
    ui.search.set(String::new());
    ui.manual_pkg.set(String::new());
    ui.manual_open.set(false);
}

fn set_app_choice(
    app: MobileState,
    ui: AppRoutingUiState,
    pkg: &str,
    label: &str,
    choice: AppChoice,
) -> bool {
    match persist_app_choice(&app.data_dir(), pkg, label, choice) {
        Ok(next_map) => {
            ui.actions.set(next_map);
            haptic(Haptic::Selection);
            true
        }
        Err(err) => {
            haptic(Haptic::Notification(HapticNotification::Error));
            show_toast(err.to_string());
            false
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
