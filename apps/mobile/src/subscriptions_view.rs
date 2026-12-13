//! 订阅管理页：添加、编辑、刷新、切换当前生效订阅与确认删除。

use lanpath_client::{
    CachedSubscriptionContent, Subscription, SubscriptionStore, fetch_subscription_for_config,
};
use nsh_base::theme;
use nsh_core::prelude::*;
use uuid::Uuid;

use crate::app_state::{MobileState, SubscriptionRow};
use crate::format::format_subscription_userinfo;
use crate::runtime::run_async;
use crate::storage::{load_config, save_config};
use crate::theme::AppLanguage;
use crate::ui::{
    Tone, card, danger_button, pill, primary_button, secondary_button, show_toast, text_field,
};
use crate::ui_compact::{RowAction, compact_action, empty_state, row_more_popover};
use crate::ui_motion::ICON_FILE_TEXT;
use crate::ui_overlays::mobile_modal;
use std::rc::Rc;

#[derive(Clone, Copy)]
struct SubsPageState {
    form_open: Signal<bool>,
    editing_id: Signal<Option<Uuid>>,
    name_input: Signal<String>,
    url_input: Signal<String>,
    confirm_delete: Signal<Option<(Uuid, String)>>,
}

pub fn subscriptions_section(app: MobileState) -> AnyElement {
    let page = SubsPageState {
        form_open: signal(false),
        editing_id: signal(None),
        name_input: signal(String::new()),
        url_input: signal(String::new()),
        confirm_delete: signal(None),
    };

    view()
        .flex_col()
        .gap_4()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(move || {
                        t!(
                            "subscriptions.count",
                            count = app.subscriptions.with(Vec::len)
                        )
                    })
                    .text_size(px(14.0))
                    .text_color(move || theme().muted_foreground),
                )
                .child(compact_action(
                    "mobile-sub-add-toggle",
                    Tone::Primary,
                    || t!("subscriptions.add"),
                    || false,
                    move || {
                        page.editing_id.set(None);
                        page.name_input.set(String::new());
                        page.url_input.set(String::new());
                        page.form_open.set(true);
                    },
                )),
        )
        .child(when(
            move || app.subscriptions.get().is_empty(),
            || {
                empty_state(
                    "mobile-subs-empty",
                    ICON_FILE_TEXT,
                    || t!("subscriptions.empty"),
                    Some(Box::new(|| t!("subscriptions.empty_hint"))),
                )
            },
        ))
        .child(each(
            app.subscriptions,
            |row| (row.id, row.is_active),
            move |row_sig, _| subscription_card(app, page, row_sig),
        ))
        .child(when(
            move || page.form_open.get(),
            move || form_modal(app, page),
        ))
        .child(when(
            move || page.confirm_delete.get().is_some(),
            move || delete_confirm_modal(app, page),
        ))
        .into_element()
}

fn form_modal(app: MobileState, page: SubsPageState) -> AnyElement {
    let body = view()
        .flex_col()
        .gap_3()
        .child(secondary_button(
            "mobile-sub-paste-clipboard",
            || t!("subscriptions.paste_clipboard"),
            || false,
            move || paste_url_from_clipboard(page),
        ))
        .child(text_field(
            "mobile-sub-url",
            page.url_input,
            || t!("subscriptions.url_placeholder"),
            false,
        ))
        .child(text_field(
            "mobile-sub-name",
            page.name_input,
            || t!("subscriptions.name_placeholder"),
            false,
        ));
    let footer = view()
        .flex_row()
        .gap_3()
        .child(view().flex_1().child(secondary_button(
            "mobile-sub-cancel",
            || t!("common.cancel"),
            || false,
            move || page.form_open.set(false),
        )))
        .child(view().flex_1().child(primary_button(
            "mobile-sub-save",
            || t!("common.save"),
            || false,
            move || save_subscription(app, page),
        )))
        .into_element();
    mobile_modal(
        "mobile-sub-form",
        move || {
            if page.editing_id.get().is_some() {
                t!("subscriptions.edit_title")
            } else {
                t!("subscriptions.add")
            }
        },
        move || page.form_open.set(false),
        body,
        Some(footer),
    )
}

fn paste_url_from_clipboard(page: SubsPageState) {
    spawn(async move {
        let clip = clipboard_text().await;
        let trimmed = clip.trim().to_owned();
        if trimmed.is_empty() {
            haptic(Haptic::Notification(HapticNotification::Warning));
            show_toast(t!("subscriptions.toast.clipboard_empty"));
            return;
        }
        page.url_input.set(trimmed.clone());
        if page.name_input.get().trim().is_empty()
            && let Some(host) = infer_name_from_url(&trimmed)
        {
            page.name_input.set(host);
        }
        haptic(Haptic::Selection);
    });
}

fn infer_name_from_url(url: &str) -> Option<String> {
    let without_scheme = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let host_port = without_scheme.split(['/', '?', '#']).next()?;
    let host = host_port.split(':').next()?.trim();
    if host.is_empty() {
        None
    } else {
        Some(host.to_owned())
    }
}

fn delete_confirm_modal(app: MobileState, page: SubsPageState) -> AnyElement {
    let body = text(move || {
        let name = page
            .confirm_delete
            .get()
            .map(|(_, n)| n)
            .unwrap_or_default();
        t!("subscriptions.delete_confirm", name = name)
    })
    .text_size(px(14.5))
    .text_color(move || theme().foreground);
    let footer = view()
        .flex_row()
        .gap_3()
        .child(view().flex_1().child(secondary_button(
            "mobile-sub-delete-cancel",
            || t!("common.cancel"),
            || false,
            move || page.confirm_delete.set(None),
        )))
        .child(view().flex_1().child(danger_button(
            "mobile-sub-delete-ok",
            || t!("common.delete"),
            || false,
            move || {
                if let Some((id, _)) = page.confirm_delete.get() {
                    delete_subscription(app, id);
                    page.confirm_delete.set(None);
                }
            },
        )))
        .into_element();
    mobile_modal(
        "mobile-sub-delete-confirm",
        || t!("subscriptions.delete_title"),
        move || page.confirm_delete.set(None),
        body,
        Some(footer),
    )
}

fn subscription_card(
    app: MobileState,
    page: SubsPageState,
    row_sig: ReadSignal<SubscriptionRow>,
) -> impl IntoElement {
    let row = row_sig.get();
    let id = row.id;

    card()
        .bg(move || crate::ui::inventory_bg(app.prefs.get().style, row_sig.get().is_active))
        .border_color(move || {
            if row_sig.get().is_active {
                theme().primary
            } else {
                theme().border.opacity(0.32_f32)
            }
        })
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(move || row_sig.get().name)
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(16.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(when(
                    move || row_sig.get().is_active,
                    || pill(Tone::Primary, || t!("subscriptions.active_badge")),
                ))
                .child(row_more_popover(
                    "mobile-sub-more".into(),
                    "mobile-sub-menu".into(),
                    vec![
                        RowAction {
                            test_id: "mobile-sub-edit".into(),
                            label: t!("subscriptions.edit"),
                            destructive: false,
                            disabled: false,
                            on_press: Rc::new(move || {
                                let row = row_sig.get();
                                page.editing_id.set(Some(id));
                                page.name_input.set(row.name);
                                page.url_input.set(row.url);
                                page.form_open.set(true);
                            }),
                        },
                        RowAction {
                            test_id: "mobile-sub-delete".into(),
                            label: t!("common.delete"),
                            destructive: true,
                            disabled: false,
                            on_press: Rc::new(move || {
                                page.confirm_delete.set(Some((id, row_sig.get().name)))
                            }),
                        },
                    ],
                )),
        )
        .child(
            text(move || {
                let r = row_sig.get();
                let nodes = if r.node_count > 0 {
                    t!("subscriptions.nodes_count", count = r.node_count)
                } else {
                    t!("subscriptions.no_cache")
                };
                let zh = app.prefs.get().language == AppLanguage::ZhCn;
                match r
                    .userinfo
                    .as_ref()
                    .and_then(|u| format_subscription_userinfo(u, zh))
                {
                    Some(quota) => format!("{nodes} · {quota}"),
                    None => nodes,
                }
            })
            .text_size(px(13.5))
            .text_color(move || theme().muted_foreground),
        )
        .child(
            view()
                .flex_row()
                .gap(px(6.0))
                .child(when(
                    move || !row_sig.get().is_active,
                    move || {
                        view().flex_1().child(compact_action(
                            "mobile-sub-activate",
                            Tone::Primary,
                            || t!("subscriptions.set_active"),
                            || false,
                            move || activate_subscription(app, id),
                        ))
                    },
                ))
                .child(view().flex_1().child(compact_action(
                    "mobile-sub-refresh",
                    if row.is_active {
                        Tone::Primary
                    } else {
                        Tone::Neutral
                    },
                    move || {
                        if app.refreshing_sub_id.get() == Some(id) {
                            t!("common.loading")
                        } else {
                            t!("common.refresh")
                        }
                    },
                    move || app.refreshing_sub_id.get().is_some(),
                    move || refresh_subscription(app, id),
                ))),
        )
}

fn save_subscription(app: MobileState, page: SubsPageState) {
    let url = page.url_input.get().trim().to_owned();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        haptic(Haptic::Notification(HapticNotification::Warning));
        show_toast(t!("subscriptions.toast.invalid_input"));
        return;
    }
    let raw_name = page.name_input.get().trim().to_owned();
    let name = if raw_name.is_empty() {
        infer_name_from_url(&url).unwrap_or_else(|| "Subscription".to_owned())
    } else {
        raw_name
    };
    let root = app.data_dir();
    let store = SubscriptionStore::new(root.clone());
    if let Some(editing) = page.editing_id.get() {
        if let Err(err) = store.update(editing, &name, &url, None) {
            show_toast(err.to_string());
            return;
        }
        page.form_open.set(false);
        app.reload_subscriptions();
    } else {
        let sub = match store.add(&name, &url, true, None) {
            Ok(s) => s,
            Err(err) => {
                show_toast(err.to_string());
                return;
            }
        };
        let id = sub.id;
        if let Ok(mut cfg) = load_config(&root)
            && cfg.active_subscription_id.is_none()
        {
            cfg.active_subscription_id = Some(id);
            let _ = save_config(&cfg);
        }
        page.form_open.set(false);
        app.reload_subscriptions();
        refresh_subscription(app, id);
    }
}

fn activate_subscription(app: MobileState, id: Uuid) {
    let root = app.data_dir();
    match load_config(&root) {
        Ok(mut cfg) => {
            cfg.active_subscription_id = Some(id);
            if let Err(err) = save_config(&cfg) {
                show_toast(err.to_string());
                return;
            }
            app.reload_subscriptions();
        }
        Err(err) => show_toast(err.to_string()),
    }
}

fn delete_subscription(app: MobileState, id: Uuid) {
    let root = app.data_dir();
    let store = SubscriptionStore::new(root.clone());
    if let Err(err) = store.remove(id) {
        show_toast(err.to_string());
        return;
    }
    if let Ok(mut cfg) = load_config(&root)
        && cfg.active_subscription_id == Some(id)
    {
        cfg.active_subscription_id = store
            .load()
            .ok()
            .and_then(|list| list.into_iter().find(|s| s.enabled).map(|s| s.id));
        let _ = save_config(&cfg);
    }
    app.reload_subscriptions();
}

fn refresh_subscription(app: MobileState, id: Uuid) {
    if app.refreshing_sub_id.get().is_some() {
        return;
    }
    app.refreshing_sub_id.set(Some(id));
    let root = app.data_dir();
    run_async(
        async move {
            let store = SubscriptionStore::new(root.clone());
            let sub = store
                .load()?
                .into_iter()
                .find(|s| s.id == id)
                .ok_or_else(|| lanpath_common::LanpathError::Client("订阅不存在".into()))?;
            let cfg = load_config(&root)?;
            let fetched =
                fetch_subscription_for_config(&cfg, &sub.url, sub.user_agent.as_deref()).await?;
            let count = fetched.singbox_nodes.len();
            let cached = CachedSubscriptionContent {
                format: fetched.format,
                singbox_nodes: fetched.singbox_nodes,
            };
            store.write_cached_content(id, &cached)?;
            let mut all = store.load()?;
            if let Some(entry) = all.iter_mut().find(|s| s.id == id) {
                entry.node_count = count as u64;
                entry.format = Some(fetched.format);
                entry.userinfo = fetched.userinfo;
                entry.error = None;
            }
            store.save(&all)?;
            Ok::<usize, lanpath_common::LanpathError>(count)
        },
        move |res| {
            app.refreshing_sub_id.set(None);
            match res {
                Ok(count) => {
                    app.reload_subscriptions();
                    haptic(Haptic::Notification(HapticNotification::Success));
                    show_toast(t!("subscriptions.toast.refreshed", count = count));
                }
                Err(err) => {
                    haptic(Haptic::Notification(HapticNotification::Error));
                    show_toast(err.to_string());
                }
            }
        },
    );
}

pub fn load_subscription_rows(root: &std::path::Path) -> Vec<SubscriptionRow> {
    let store = SubscriptionStore::new(root.to_path_buf());
    let subs: Vec<Subscription> = store.load().unwrap_or_default();
    let active_id = load_config(root)
        .ok()
        .and_then(|cfg| cfg.active_subscription_id);
    subs.into_iter()
        .map(|sub| {
            let cached_nodes = store
                .load_cached_content(sub.id)
                .map(|c| c.singbox_nodes.len())
                .unwrap_or(sub.node_count as usize);
            SubscriptionRow {
                id: sub.id,
                name: sub.name,
                url: sub.url,
                enabled: sub.enabled,
                node_count: cached_nodes,
                is_active: active_id == Some(sub.id),
                userinfo: sub.userinfo,
            }
        })
        .collect()
}
