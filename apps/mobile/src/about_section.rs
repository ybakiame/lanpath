//! 「更多 → 其他」子页：独立「关于」品牌信息与阶段 A 版本检查页，以及「免责声明」条款页。

use lanpath_client::app_update::{
    AppUpdateCheck, PROJECT_LICENSE, PROJECT_REPO_URL, check_latest_mobile_release,
};
use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::app_state::MobileState;
use crate::runtime::run_async;
use crate::ui::{card, primary_button, secondary_button, show_toast};
use crate::ui_compact::icon_button;
use crate::ui_motion::{
    ICON_COPY, ICON_EXTERNAL_LINK, ICON_SHIELD_ALERT, INSTANT_MS, brand_logo_badge, duration,
    icon_badge, vector_icon,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum UpdateUiStatus {
    Idle,
    Result(AppUpdateCheck),
    Error(String),
}

pub fn about_section(app: MobileState) -> impl IntoElement {
    let checking = signal(false);
    let update_status = signal(UpdateUiStatus::Idle);
    view()
        .test_id("mobile-about-page")
        .flex_col()
        .gap_4()
        .child(brand_hero_card(app, checking, update_status))
        .child(update_result_banner(update_status))
        .child(info_list_card(app))
}

fn trigger_update_check(
    app: MobileState,
    checking: Signal<bool>,
    update_status: Signal<UpdateUiStatus>,
) {
    if checking.get() {
        return;
    }
    checking.set(true);
    update_status.set(UpdateUiStatus::Idle);
    let root = app.data_dir();
    run_async(
        async move { check_latest_mobile_release(&root, env!("CARGO_PKG_VERSION")).await },
        move |res| {
            checking.set(false);
            match res {
                Ok(check) => {
                    match &check {
                        AppUpdateCheck::UpdateAvailable { release, .. } => {
                            tracing::info!(target: "lanpath::mobile::update", latest = %release.version, "app update available");
                            haptic(Haptic::Notification(HapticNotification::Success));
                            show_toast(t!("more.about.toast.available", version = release.version));
                        }
                        AppUpdateCheck::UpToDate { .. } => {
                            tracing::info!(target: "lanpath::mobile::update", "app is up to date");
                            haptic(Haptic::Selection);
                            show_toast(t!("more.about.toast.up_to_date"));
                        }
                    }
                    update_status.set(UpdateUiStatus::Result(check));
                }
                Err(err) => {
                    let msg = err.to_string();
                    tracing::warn!(target: "lanpath::mobile::update", error = %msg, "update check failed");
                    haptic(Haptic::Notification(HapticNotification::Error));
                    show_toast(msg.clone());
                    update_status.set(UpdateUiStatus::Error(msg));
                }
            }
        },
    );
}

fn brand_hero_card(
    app: MobileState,
    checking: Signal<bool>,
    update_status: Signal<UpdateUiStatus>,
) -> impl IntoElement {
    card()
        .test_id("mobile-about-hero")
        .items_center()
        .gap_3()
        .py(px(24.0))
        .px_4()
        .child(
            view()
                .p(px(6.0))
                .rounded(crate::theme::panel_radius)
                .bg(move || theme().primary.opacity(0.10_f32))
                .border(px(1.0))
                .border_color(move || theme().primary.opacity(0.20_f32))
                .child(brand_logo_badge(72.0)),
        )
        .child(
            view()
                .flex_col()
                .items_center()
                .gap(px(6.0))
                .child(
                    text(|| t!("overview.brand_title"))
                        .text_size(px(22.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(|| t!("overview.tagline"))
                        .test_id("mobile-about-slogan")
                        .text_size(px(14.0))
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(
            view()
                .px_3()
                .py(px(4.0))
                .rounded_full()
                .bg(move || theme().primary.opacity(0.14_f32))
                .child(
                    text(|| format!("v{}", env!("CARGO_PKG_VERSION")))
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().primary),
                ),
        )
        .child(view().w_full().pt_1().child(secondary_button(
            "mobile-about-check-update",
            move || {
                if checking.get() {
                    t!("more.about.checking")
                } else {
                    t!("more.about.check_update")
                }
            },
            move || checking.get(),
            move || trigger_update_check(app, checking, update_status),
        )))
}

fn update_result_banner(update_status: Signal<UpdateUiStatus>) -> impl IntoElement {
    when(
        move || !matches!(update_status.get(), UpdateUiStatus::Idle),
        move || match update_status.get() {
            UpdateUiStatus::Idle => view().into_element(),
            UpdateUiStatus::Error(err) => card()
                .test_id("mobile-about-update-error")
                .p_3()
                .child(
                    text(move || err.clone())
                        .text_size(px(13.0))
                        .text_color(move || theme().destructive),
                )
                .into_element(),
            UpdateUiStatus::Result(AppUpdateCheck::UpToDate { current, latest }) => card()
                .test_id("mobile-about-update-ok")
                .p_3()
                .child(
                    text(move || {
                        if latest.is_some() {
                            t!("more.about.up_to_date", version = current)
                        } else {
                            t!("more.about.up_to_date_none", version = current)
                        }
                    })
                    .text_size(px(13.5))
                    .text_color(move || theme().muted_foreground),
                )
                .into_element(),
            UpdateUiStatus::Result(AppUpdateCheck::UpdateAvailable { release, .. }) => {
                let latest = release.version.clone();
                let notes = release.notes.clone();
                let url = release.html_url.clone();
                let prerelease = release.prerelease;
                card()
                    .test_id("mobile-about-update-available")
                    .gap_2()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                text(move || t!("more.about.available", latest = latest))
                                    .text_size(px(15.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(move || theme().foreground),
                            )
                            .child(when(
                                move || prerelease,
                                || {
                                    view()
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .bg(move || theme().primary.opacity(0.14_f32))
                                        .child(
                                            text(|| t!("more.about.prerelease"))
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(move || theme().primary),
                                        )
                                },
                            )),
                    )
                    .child(when(
                        {
                            let notes = notes.clone();
                            move || !notes.is_empty()
                        },
                        move || {
                            let notes = notes.clone();
                            text(move || notes.clone())
                                .text_size(px(12.5))
                                .text_color(move || theme().muted_foreground)
                        },
                    ))
                    .child(primary_button(
                        "mobile-about-open-download",
                        || t!("more.about.open_download"),
                        || false,
                        move || {
                            haptic(Haptic::Selection);
                            drop(open_url(url.clone()));
                        },
                    ))
                    .into_element()
            }
        },
    )
}

fn info_list_card(app: MobileState) -> impl IntoElement {
    view()
        .test_id("mobile-about-info-card")
        .flex_col()
        .overflow_hidden()
        .rounded(crate::theme::panel_radius)
        .bg(move || theme().card)
        .border(px(1.0))
        .border_color(move || theme().border.opacity(0.32_f32))
        .child(info_row(
            || t!("more.about.version_label"),
            || format!("v{}", env!("CARGO_PKG_VERSION")),
        ))
        .child(hairline_divider())
        .child(info_row(
            || t!("more.about.core_label"),
            move || format!("sing-box / libbox {}", app.core_version.get()),
        ))
        .child(hairline_divider())
        .child(info_row(
            || t!("more.about.license_label"),
            || PROJECT_LICENSE.to_owned(),
        ))
        .child(hairline_divider())
        .child(repo_row())
}

fn info_row(
    label: impl Fn() -> String + 'static,
    value: impl Fn() -> String + 'static,
) -> impl IntoElement {
    view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .min_h(px(50.0))
        .px_4()
        .py(px(10.0))
        .child(
            text(label)
                .text_size(px(14.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().foreground),
        )
        .child(
            text(value)
                .text_size(px(13.5))
                .text_color(move || theme().muted_foreground),
        )
}

fn repo_row() -> impl IntoElement {
    view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .min_h(px(58.0))
        .pl_4()
        .pr_2()
        .py(px(8.0))
        .child(
            button()
                .test_id("mobile-about-repo-open")
                .on_press(|| {
                    haptic(Haptic::Selection);
                    drop(open_url(PROJECT_REPO_URL));
                })
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .py(px(4.0))
                .rounded(crate::theme::small_radius)
                .transition_colors()
                .duration(move || duration(INSTANT_MS))
                .active(|s| s.bg(move || theme().accent.opacity(0.45_f32)))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            text(|| t!("more.about.repo_label"))
                                .text_size(px(14.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            text(|| PROJECT_REPO_URL.to_owned())
                                .text_size(px(12.5))
                                .text_color(move || theme().primary)
                                .truncate(),
                        ),
                )
                .child(vector_icon(ICON_EXTERNAL_LINK, 16.0, move || {
                    theme().muted_foreground
                })),
        )
        .child(icon_button(
            "mobile-about-repo-copy",
            ICON_COPY,
            || t!("more.about.copy_repo"),
            || false,
            || {
                drop(set_clipboard_text(PROJECT_REPO_URL));
                haptic(Haptic::Selection);
                show_toast(t!("more.about.toast.repo_copied"));
            },
        ))
}

pub fn disclaimer_section() -> impl IntoElement {
    view()
        .test_id("mobile-disclaimer-page")
        .flex_col()
        .gap_4()
        .child(
            card()
                .test_id("mobile-disclaimer-header")
                .flex_row()
                .items_center()
                .gap_3()
                .child(icon_badge(ICON_SHIELD_ALERT, false))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            text(|| t!("more.disclaimer.heading"))
                                .text_size(px(16.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            text(|| t!("more.disclaimer.intro"))
                                .text_size(px(13.0))
                                .text_color(move || theme().muted_foreground),
                        ),
                ),
        )
        .child(
            view()
                .test_id("mobile-disclaimer-clauses")
                .flex_col()
                .overflow_hidden()
                .rounded(crate::theme::panel_radius)
                .bg(move || theme().card)
                .border(px(1.0))
                .border_color(move || theme().border.opacity(0.32_f32))
                .child(clause_block(
                    "01",
                    || t!("more.disclaimer.c1_title"),
                    || t!("more.disclaimer.c1_body"),
                ))
                .child(hairline_divider())
                .child(clause_block(
                    "02",
                    || t!("more.disclaimer.c2_title"),
                    || t!("more.disclaimer.c2_body"),
                ))
                .child(hairline_divider())
                .child(clause_block(
                    "03",
                    || t!("more.disclaimer.c3_title"),
                    || t!("more.disclaimer.c3_body"),
                ))
                .child(hairline_divider())
                .child(clause_block(
                    "04",
                    || t!("more.disclaimer.c4_title"),
                    || t!("more.disclaimer.c4_body"),
                ))
                .child(hairline_divider())
                .child(clause_block(
                    "05",
                    || t!("more.disclaimer.c5_title"),
                    || t!("more.disclaimer.c5_body"),
                )),
        )
}

fn clause_block(
    index: &'static str,
    title: impl Fn() -> String + 'static,
    body: impl Fn() -> String + 'static,
) -> impl IntoElement {
    view()
        .flex_col()
        .gap(px(6.0))
        .p_4()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    view()
                        .px(px(7.0))
                        .py(px(2.0))
                        .rounded(crate::theme::small_radius)
                        .bg(move || theme().primary.opacity(0.13_f32))
                        .child(
                            text(move || index.to_owned())
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().primary),
                        ),
                )
                .child(
                    text(title)
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                ),
        )
        .child(
            text(body)
                .text_size(px(13.5))
                .text_color(move || theme().muted_foreground),
        )
}

fn hairline_divider() -> impl IntoElement {
    view()
        .h(px(1.0))
        .mx_4()
        .bg(move || theme().border.opacity(0.30_f32))
}
