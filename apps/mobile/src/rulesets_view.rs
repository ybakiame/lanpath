//! 规则集管理页：受管规则集 CRUD、精选规则集市场入口与单条/批量更新。

use std::time::{SystemTime, UNIX_EPOCH};

use lanpath_client::rulesets::{
    MarketMirror, RuleSetEntry, RuleSetFormat, RuleSetGroup, RuleSetSource, RuleSetStore,
    RuleSetUpdateStatus, update_all, update_one, validate_entries,
};
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::app_state::MobileState;
use crate::rulesets_groups::groups_panel;
use crate::rulesets_market::{market_card, ruleset_form_modal};
use crate::runtime::run_async_in;
use crate::storage::load_config;
use crate::ui::{Tone, card, pill, show_toast};
use crate::ui_compact::{RowAction, compact_action, empty_state, row_more_popover};
use crate::ui_motion::ICON_SHIELD;
use std::rc::Rc;

#[derive(Clone, Copy)]
pub struct RuleSetsUiState {
    pub owner: Owner,
    pub items: Signal<Vec<RuleSetEntry>>,
    pub groups: Signal<Vec<RuleSetGroup>>,
    pub add_open: Signal<bool>,
    pub editing_id: Signal<Option<String>>,
    pub market_open: Signal<bool>,
    pub mirror: Signal<MarketMirror>,
    pub draft_tag: Signal<String>,
    pub draft_url: Signal<String>,
    pub draft_format: Signal<RuleSetFormat>,
    pub busy: Signal<bool>,
    pub updating_id: Signal<Option<String>>,
}

pub fn rulesets_section(app: MobileState) -> AnyElement {
    let store = RuleSetStore::new(app.data_dir());
    let manifest = store.load_manifest().unwrap_or_default();
    let ui = RuleSetsUiState {
        owner: Owner::current(),
        items: signal(manifest.items),
        groups: signal(manifest.groups),
        add_open: signal(false),
        editing_id: signal(None),
        market_open: signal(false),
        mirror: signal(MarketMirror::JsDelivr),
        draft_tag: signal(String::new()),
        draft_url: signal(String::new()),
        draft_format: signal(RuleSetFormat::Binary),
        busy: signal(false),
        updating_id: signal(None),
    };

    let pending = signal(None::<RuleSetEntry>);
    let query = signal(String::new());
    let filtered = computed(move || {
        let key = query.get().trim().to_lowercase();
        ui.items.with(|items| {
            items
                .iter()
                .filter(|e| {
                    key.is_empty()
                        || e.tag.to_lowercase().contains(&key)
                        || e.display_name().to_lowercase().contains(&key)
                })
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    view()
        .flex_col()
        .gap_3()
        .child(when(
            move || pending.get().is_some(),
            move || delete_modal(app, ui, pending),
        ))
        .child(header_card(app, ui))
        .child(groups_panel(app, ui))
        .child(crate::ui::text_field(
            "mobile-rulesets-search",
            query,
            || t!("more.rulesets.search"),
            false,
        ))
        .child(when(
            move || filtered.with(Vec::is_empty),
            move || {
                empty_state(
                    "mobile-rulesets-empty",
                    ICON_SHIELD,
                    move || {
                        if query.get().trim().is_empty() {
                            t!("more.rulesets.empty")
                        } else {
                            t!("more.rulesets.no_match")
                        }
                    },
                    None,
                )
            },
        ))
        .child(each(
            filtered,
            |entry| format!("{}:{}", entry.id, entry.tag),
            move |entry_sig, _| entry_card(app, ui, entry_sig, pending),
        ))
        .child(when(
            move || ui.add_open.get(),
            move || ruleset_form_modal(app, ui),
        ))
        .child(when(
            move || ui.market_open.get(),
            move || market_card(app, ui),
        ))
        .into_element()
}

fn header_card(app: MobileState, ui: RuleSetsUiState) -> impl IntoElement {
    card().test_id("mobile-rulesets-header").child(
        view()
            .flex_row()
            .gap(px(6.0))
            .child(view().flex_1().child(compact_action(
                "mobile-ruleset-add-toggle",
                Tone::Primary,
                || t!("more.rulesets.add_short"),
                || false,
                move || {
                    ui.market_open.set(false);
                    ui.editing_id.set(None);
                    ui.draft_tag.set(String::new());
                    ui.draft_url.set(String::new());
                    ui.draft_format.set(RuleSetFormat::Binary);
                    ui.add_open.set(true);
                },
            )))
            .child(view().flex_1().child(compact_action(
                "mobile-ruleset-market-toggle",
                Tone::Neutral,
                || t!("more.rulesets.market"),
                || false,
                move || {
                    ui.add_open.set(false);
                    ui.market_open.set(true);
                },
            )))
            .child(compact_action(
                "mobile-ruleset-update-all",
                Tone::Neutral,
                move || {
                    if ui.busy.get() {
                        t!("common.loading")
                    } else {
                        t!("more.rulesets.update_all")
                    }
                },
                move || {
                    ui.busy.get()
                        || ui.updating_id.get().is_some()
                        || !ui.items.with(|items| {
                            items
                                .iter()
                                .any(|e| matches!(e.source, RuleSetSource::Remote { .. }))
                        })
                },
                move || run_update_all(app, ui),
            )),
    )
}

fn entry_card(
    app: MobileState,
    ui: RuleSetsUiState,
    entry_sig: ReadSignal<RuleSetEntry>,
    pending: Signal<Option<RuleSetEntry>>,
) -> impl IntoElement {
    let initial = entry_sig.get();
    let builtin = lanpath_client::rules::builtins::index(&initial.id).is_some();
    let remote = matches!(initial.source, RuleSetSource::Remote { .. });
    let data_dir = app.data_dir();
    card()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(move || entry_sig.get().display_name().to_owned())
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(15.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(pill(Tone::Neutral, move || {
                    entry_sig.get().file_format().ext().to_ascii_uppercase()
                }))
                .child(when(
                    move || !builtin && !ui.busy.get() && ui.updating_id.get().is_none(),
                    move || {
                        let mut actions = Vec::new();
                        if remote {
                            actions.push(RowAction {
                                test_id: "mobile-ruleset-update-one".into(),
                                label: t!("common.refresh"),
                                destructive: false,
                                disabled: false,
                                on_press: Rc::new(move || {
                                    run_update_one(app, ui, entry_sig.get().id)
                                }),
                            });
                            actions.push(RowAction {
                                test_id: "mobile-ruleset-edit".into(),
                                label: t!("subscriptions.edit"),
                                destructive: false,
                                disabled: false,
                                on_press: Rc::new(move || {
                                    let entry = entry_sig.get();
                                    if let RuleSetSource::Remote { url, format } = entry.source {
                                        ui.editing_id.set(Some(entry.id));
                                        ui.draft_tag.set(entry.tag);
                                        ui.draft_url.set(url);
                                        ui.draft_format.set(format);
                                        ui.market_open.set(false);
                                        ui.add_open.set(true);
                                    }
                                }),
                            });
                        }
                        actions.push(RowAction {
                            test_id: "mobile-ruleset-delete".into(),
                            label: t!("common.delete"),
                            destructive: true,
                            disabled: false,
                            on_press: Rc::new(move || pending.set(Some(entry_sig.get()))),
                        });
                        row_more_popover(
                            "mobile-ruleset-more".into(),
                            "mobile-ruleset-menu".into(),
                            actions,
                        )
                    },
                )),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(when(
                    move || entry_sig.with(|e| e.display_name() != e.tag),
                    move || {
                        text(move || entry_sig.get().tag)
                            .flex_1()
                            .min_w(px(0.))
                            .text_size(px(13.0))
                            .text_color(move || theme().muted_foreground)
                    },
                ))
                .child(pill(
                    if RuleSetStore::new(data_dir.clone()).has_backing_file(&entry_sig.get()) {
                        Tone::Success
                    } else {
                        Tone::Warning
                    },
                    move || {
                        let cached =
                            RuleSetStore::new(data_dir.clone()).has_backing_file(&entry_sig.get());
                        if cached {
                            t!("more.rulesets.cached")
                        } else {
                            t!("more.rulesets.not_cached")
                        }
                    },
                )),
        )
        .child(when(
            move || ui.updating_id.get().as_deref() == Some(entry_sig.get().id.as_str()),
            || text(|| t!("common.loading")),
        ))
}

fn delete_modal(
    app: MobileState,
    ui: RuleSetsUiState,
    pending: Signal<Option<RuleSetEntry>>,
) -> AnyElement {
    let footer = view()
        .flex_row()
        .gap_3()
        .child(view().flex_1().child(crate::ui::secondary_button(
            "mobile-ruleset-delete-cancel",
            || t!("common.cancel"),
            || false,
            move || pending.set(None),
        )))
        .child(view().flex_1().child(crate::ui::danger_button(
            "mobile-ruleset-delete-ok",
            || t!("common.delete"),
            || false,
            move || {
                if let Some(entry) = pending.get() {
                    remove_entry(app, ui, &entry.id);
                    pending.set(None);
                }
            },
        )))
        .into_element();
    crate::ui_overlays::mobile_modal(
        "mobile-ruleset-delete-confirm",
        || t!("more.rulesets.delete_title"),
        move || pending.set(None),
        text(move || {
            t!(
                "more.rulesets.delete_confirm",
                tag = pending.get().map(|e| e.tag).unwrap_or_default()
            )
        })
        .text_color(move || theme().foreground),
        Some(footer),
    )
}

pub fn append_and_persist(
    app: MobileState,
    ui: RuleSetsUiState,
    entry: RuleSetEntry,
    close_form: bool,
) {
    let store = RuleSetStore::new(app.data_dir());
    let mut manifest = store.load_manifest().unwrap_or_default();
    let id = entry.id.clone();
    manifest.items.push(entry);
    if let Err(err) = validate_entries(&manifest.items) {
        haptic(Haptic::Notification(HapticNotification::Warning));
        show_toast(err.to_string());
        return;
    }
    if let Err(err) = store.save_manifest(&manifest) {
        haptic(Haptic::Notification(HapticNotification::Error));
        show_toast(err.to_string());
        return;
    }
    ui.items.set(manifest.items);
    if close_form {
        ui.draft_tag.set(String::new());
        ui.draft_url.set(String::new());
        ui.add_open.set(false);
    }
    haptic(Haptic::Selection);
    run_update_one(app, ui, id);
}

fn remove_entry(app: MobileState, ui: RuleSetsUiState, id: &str) {
    let store = RuleSetStore::new(app.data_dir());
    let mut manifest = match store.load_manifest() {
        Ok(m) => m,
        Err(err) => {
            show_toast(err.to_string());
            return;
        }
    };
    let removed_tag = manifest
        .items
        .iter()
        .find(|e| e.id == id)
        .map(|e| e.tag.clone());
    manifest.items.retain(|e| e.id != id);
    if let Some(tag) = removed_tag {
        for group in &mut manifest.groups {
            group.member_tags.retain(|m| !m.eq_ignore_ascii_case(&tag));
        }
    }
    if let Err(err) = store.save_manifest(&manifest) {
        haptic(Haptic::Notification(HapticNotification::Error));
        show_toast(err.to_string());
        return;
    }
    let _ = store.sync_files(&manifest.items);
    ui.items.set(manifest.items);
    ui.groups.set(manifest.groups);
    haptic(Haptic::Selection);
}

pub fn run_update_one(app: MobileState, ui: RuleSetsUiState, id: String) {
    if ui.busy.get() || ui.updating_id.get().is_some() {
        return;
    }
    ui.updating_id.set(Some(id.clone()));
    let root = app.data_dir();
    run_async_in(
        ui.owner,
        async move {
            let store = RuleSetStore::new(root.clone());
            let mut manifest = store.load_manifest()?;
            let cfg = load_config(&root).ok();
            let entry = manifest
                .items
                .iter_mut()
                .find(|e| e.id == id)
                .ok_or_else(|| lanpath_common::LanpathError::Client("规则集不存在".into()))?;
            let status = update_one(&root, entry, cfg.as_ref()).await?;
            let tag = entry.tag.clone();
            manifest.items = crate::storage::merge_updates(&store, &manifest.items)?;
            Ok::<(String, RuleSetUpdateStatus, Vec<RuleSetEntry>), lanpath_common::LanpathError>((
                tag,
                status,
                manifest.items,
            ))
        },
        move |res| {
            ui.updating_id.set(None);
            match res {
                Ok((tag, status, items)) => {
                    ui.items.set(items);
                    haptic(Haptic::Notification(HapticNotification::Success));
                    match status {
                        RuleSetUpdateStatus::Updated => {
                            show_toast(t!("more.rulesets.toast.updated_one", tag = tag));
                        }
                        _ => show_toast(t!("more.rulesets.toast.up_to_date", tag = tag)),
                    }
                }
                Err(err) => {
                    haptic(Haptic::Notification(HapticNotification::Error));
                    show_toast(err.to_string());
                }
            }
        },
    );
}

fn run_update_all(app: MobileState, ui: RuleSetsUiState) {
    if ui.busy.get() {
        return;
    }
    ui.busy.set(true);
    let root = app.data_dir();
    run_async_in(
        ui.owner,
        async move {
            let store = RuleSetStore::new(root.clone());
            let mut manifest = store.load_manifest()?;
            let cfg = load_config(&root).ok();
            let outcome = update_all(&root, &mut manifest.items, cfg.as_ref()).await;
            manifest.items = crate::storage::merge_updates(&store, &manifest.items)?;
            Ok::<_, lanpath_common::LanpathError>((outcome, manifest.items))
        },
        move |res| {
            ui.busy.set(false);
            match res {
                Ok((outcome, items)) => {
                    ui.items.set(items);
                    haptic(Haptic::Notification(HapticNotification::Success));
                    show_toast(t!(
                        "more.rulesets.toast.updated_all",
                        updated = outcome.updated,
                        skipped = outcome.skipped,
                        failed = outcome.failed
                    ));
                }
                Err(err) => {
                    haptic(Haptic::Notification(HapticNotification::Error));
                    show_toast(err.to_string());
                }
            }
        },
    );
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
