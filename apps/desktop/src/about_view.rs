//! 关于页：品牌标识与中英文 Slogan、应用版本与阶段 A 远端更新检查、
//! 开源协议与项目地址入口，以及分条展示的使用免责声明。

use lanpath_client::app_update::{
    AppUpdateCheck, PROJECT_LICENSE, PROJECT_REPO_URL, check_latest_release,
};
use nsh_base::theme;
use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

use crate::data_root::{open_root, resolve_data_location};
use crate::ui::button::{ButtonSize, ButtonVariant, button};
use crate::ui::feedback::show_toast;
use crate::ui::icon::{Icon, Tone, icon_sized};
use crate::ui::layout::{AlertTone, SurfaceLevel, alert_banner, section_title, surface};
use crate::ui::{BadgeVariant, badge};

#[derive(Clone, PartialEq, Eq)]
enum UpdateState {
    Idle,
    Checked(AppUpdateCheck),
    Error(String),
}

#[derive(Clone)]
struct AboutState {
    checking: Signal<bool>,
    update: Signal<UpdateState>,
    task: Stored<Option<Spawned<()>>>,
}

pub(crate) fn about_page() -> impl IntoElement {
    let state = AboutState {
        checking: signal(false),
        update: signal(UpdateState::Idle),
        task: stored(None),
    };
    scroll().flex_1().child(
        view()
            .test_id("about-page")
            .flex_col()
            .gap_5()
            .max_w(px(960.0))
            .child(crate::ui::layout::page_title(|| t!("about.title")))
            .child(brand_and_update_card(state.clone()))
            .child(info_card())
            .child(disclaimer_card()),
    )
}

fn brand_and_update_card(state: AboutState) -> AnyElement {
    let brand_src = ImageSrc::svg_markup(include_str!("../../../assets/brand/lanpath.svg"));
    let check_state = state.clone();
    let checking = state.checking;
    let update = state.update;

    surface(SurfaceLevel::Card)
        .test_id("about-brand-card")
        .p_5()
        .flex_col()
        .gap_4()
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_4()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_4()
                        .child(
                            view()
                                .p(px(6.0))
                                .rounded(move || {
                                    theme()
                                        .number("radius-lg")
                                        .map(px)
                                        .unwrap_or(theme().radius)
                                })
                                .bg(move || theme().primary.opacity(0.10))
                                .border(px(1.0))
                                .border_color(move || theme().primary.opacity(0.20))
                                .child(
                                    svg(brand_src)
                                        .size(px(48.0))
                                        .flex_none()
                                        .accessibility_elements_hidden(true),
                                ),
                        )
                        .child(
                            view()
                                .flex_col()
                                .gap_1()
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            text(|| t!("app.brand_name"))
                                                .text_size(px(20.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(move || theme().foreground),
                                        )
                                        .child(badge(BadgeVariant::Outline, || {
                                            format!("v{}", env!("CARGO_PKG_VERSION"))
                                        })),
                                )
                                .child(
                                    text(|| t!("app.tagline"))
                                        .test_id("about-tagline")
                                        .text_size(px(13.5))
                                        .text_color(move || theme().muted_foreground),
                                ),
                        ),
                )
                .child(
                    button(ButtonVariant::Primary)
                        .size(ButtonSize::Md)
                        .prefix(|| icon_sized(Icon::Refresh, Tone::OnPrimary, 16.0))
                        .label(move || {
                            if checking.get() {
                                t!("about.checking")
                            } else {
                                t!("about.check_update")
                            }
                        })
                        .loading(move || checking.get())
                        .test_id("about-check-update")
                        .on_press(move || run_update_check(check_state.clone())),
                ),
        )
        .child(when(
            move || !matches!(update.get(), UpdateState::Idle),
            move || update_banner(update),
        ))
        .into_element()
}

fn update_banner(update: Signal<UpdateState>) -> AnyElement {
    match update.get() {
        UpdateState::Idle => view().into_element(),
        UpdateState::Error(err) => alert_banner(
            AlertTone::Danger,
            text(move || err.clone())
                .test_id("about-update-error")
                .text_size(px(13.0))
                .text_color(move || theme().destructive),
        )
        .into_element(),
        UpdateState::Checked(AppUpdateCheck::UpToDate { current, latest }) => alert_banner(
            AlertTone::Success,
            text(move || {
                if latest.is_some() {
                    t!("about.status.up_to_date", version = current)
                } else {
                    t!("about.status.up_to_date_none", version = current)
                }
            })
            .test_id("about-update-ok")
            .text_size(px(13.0))
            .text_color(move || theme().foreground),
        )
        .into_element(),
        UpdateState::Checked(AppUpdateCheck::UpdateAvailable { current, release }) => {
            let latest = release.version.clone();
            let notes = release.notes.clone();
            let url = release.html_url.clone();
            let published = release.published_at.clone();
            let prerelease = release.prerelease;
            surface(SurfaceLevel::Background)
                .test_id("about-update-available")
                .p_4()
                .flex_col()
                .gap_3()
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    text(move || {
                                        t!(
                                            "about.status.available",
                                            latest = latest,
                                            current = current
                                        )
                                    })
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(move || theme().foreground),
                                )
                                .child(when(
                                    move || prerelease,
                                    || {
                                        badge(BadgeVariant::Outline, || {
                                            t!("about.status.prerelease_tag")
                                        })
                                    },
                                ))
                                .child(when(
                                    {
                                        let published = published.clone();
                                        move || published.is_some()
                                    },
                                    move || {
                                        let date = published.clone().unwrap_or_default();
                                        text(move || t!("about.status.published_at", date = date))
                                            .text_size(px(12.0))
                                            .text_color(move || theme().muted_foreground)
                                    },
                                )),
                        )
                        .child(
                            button(ButtonVariant::Primary)
                                .size(ButtonSize::Sm)
                                .prefix(|| icon_sized(Icon::ExternalLink, Tone::OnPrimary, 13.0))
                                .label(|| t!("about.open_releases"))
                                .test_id("about-open-releases")
                                .on_press(move || drop(open_url(url.clone()))),
                        ),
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
                            .selectable(true)
                    },
                ))
                .into_element()
        }
    }
}

fn info_card() -> AnyElement {
    surface(SurfaceLevel::Card)
        .test_id("about-info-card")
        .p_5()
        .flex_col()
        .gap_3()
        .child(info_row(
            || t!("about.version_label"),
            || format!("v{}", env!("CARGO_PKG_VERSION")),
        ))
        .child(divider())
        .child(info_row(
            || t!("about.license_label"),
            || PROJECT_LICENSE.to_owned(),
        ))
        .child(divider())
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    view()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            text(|| t!("about.repo_label"))
                                .text_size(px(13.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            text(|| PROJECT_REPO_URL.to_owned())
                                .test_id("about-repo-url")
                                .text_size(px(12.5))
                                .text_color(move || theme().primary)
                                .selectable(true),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            button(ButtonVariant::Outline)
                                .size(ButtonSize::Sm)
                                .prefix(|| icon_sized(Icon::ExternalLink, Tone::Muted, 13.0))
                                .label(|| t!("about.open_repo"))
                                .test_id("about-open-repo")
                                .on_press(|| drop(open_url(PROJECT_REPO_URL))),
                        )
                        .child(
                            button(ButtonVariant::Outline)
                                .size(ButtonSize::Sm)
                                .prefix(|| icon_sized(Icon::Copy, Tone::Muted, 13.0))
                                .label(|| t!("about.copy_repo"))
                                .test_id("about-copy-repo")
                                .on_press(|| {
                                    drop(set_clipboard_text(PROJECT_REPO_URL));
                                    show_toast(t!("about.repo_copied"));
                                }),
                        ),
                ),
        )
        .into_element()
}

fn info_row(
    label: impl Fn() -> String + 'static,
    value: impl Fn() -> String + 'static,
) -> AnyElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            text(label)
                .text_size(px(13.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().foreground),
        )
        .child(
            text(value)
                .text_size(px(13.0))
                .text_color(move || theme().muted_foreground)
                .selectable(true),
        )
        .into_element()
}

fn disclaimer_card() -> AnyElement {
    surface(SurfaceLevel::Card)
        .test_id("about-disclaimer-card")
        .p_5()
        .flex_col()
        .gap_4()
        .child(
            view()
                .flex_col()
                .gap_1()
                .child(section_title(|| t!("about.disclaimer.title")))
                .child(
                    text(|| t!("about.disclaimer.intro"))
                        .text_size(px(13.0))
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(divider())
        .child(clause(
            "01",
            || t!("about.disclaimer.c1_title"),
            || t!("about.disclaimer.c1_body"),
        ))
        .child(divider())
        .child(clause(
            "02",
            || t!("about.disclaimer.c2_title"),
            || t!("about.disclaimer.c2_body"),
        ))
        .child(divider())
        .child(clause(
            "03",
            || t!("about.disclaimer.c3_title"),
            || t!("about.disclaimer.c3_body"),
        ))
        .child(divider())
        .child(clause(
            "04",
            || t!("about.disclaimer.c4_title"),
            || t!("about.disclaimer.c4_body"),
        ))
        .child(divider())
        .child(clause(
            "05",
            || t!("about.disclaimer.c5_title"),
            || t!("about.disclaimer.c5_body"),
        ))
        .into_element()
}

fn clause(
    index: &'static str,
    title: impl Fn() -> String + 'static,
    body: impl Fn() -> String + 'static,
) -> AnyElement {
    view()
        .flex_col()
        .gap(px(4.0))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    view()
                        .px(px(6.0))
                        .py(px(1.5))
                        .rounded(move || {
                            theme()
                                .number("radius-sm")
                                .map(px)
                                .unwrap_or(theme().radius)
                        })
                        .bg(move || theme().primary.opacity(0.12))
                        .child(
                            text(move || index.to_owned())
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().primary),
                        ),
                )
                .child(
                    text(title)
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                ),
        )
        .child(
            text(body)
                .text_size(px(13.0))
                .text_color(move || theme().muted_foreground),
        )
        .into_element()
}

fn divider() -> AnyElement {
    view()
        .h(px(1.0))
        .bg(move || theme().border.opacity(0.6))
        .into_element()
}

fn run_update_check(state: AboutState) {
    if state.checking.get() {
        return;
    }
    state.checking.set(true);
    state.update.set(UpdateState::Idle);
    let done = state.clone();
    let location = resolve_data_location();
    state.task.with(|slot| {
        slot.replace(spawn(async move {
            let result = background(async move {
                let root = open_root(&location?.path)?;
                let _activity = root.activity().read().await;
                let data_dir = root.path().to_path_buf();
                check_latest_release(&data_dir, env!("CARGO_PKG_VERSION")).await
            })
            .await;
            done.checking.set(false);
            match result {
                Ok(Ok(check)) => {
                    match &check {
                        AppUpdateCheck::UpdateAvailable { release, .. } => {
                            show_toast(t!("about.toast.available", version = release.version));
                        }
                        AppUpdateCheck::UpToDate { .. } => {
                            show_toast(t!("about.toast.up_to_date"));
                        }
                    }
                    done.update.set(UpdateState::Checked(check));
                }
                Ok(Err(error)) => {
                    let message = error.to_string();
                    show_toast(message.clone());
                    done.update.set(UpdateState::Error(message));
                }
                Err(error) => {
                    let message = error.to_string();
                    show_toast(message.clone());
                    done.update.set(UpdateState::Error(message));
                }
            }
        }))
    });
}
