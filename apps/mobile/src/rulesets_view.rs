//! 规则集管理页：受管规则集 CRUD、精选规则集市场入口与单条/批量更新。

use std::time::{SystemTime, UNIX_EPOCH};

use lanpath_client::rulesets::{
    MarketMirror, RuleSetEntry, RuleSetFormat, RuleSetGroup, RuleSetRemoteState, RuleSetSource,
    RuleSetStore, RuleSetUpdateStatus, update_all, update_one, validate_entries,
    validate_rule_set_tag,
};
use nsh_base::theme;
use nsh_core::prelude::*;
use uuid::Uuid;

use crate::app_state::MobileState;
use crate::rulesets_market::market_card;
use crate::runtime::run_async_in;
use crate::storage::load_config;
use crate::ui::{
    Tone, card, danger_button, pill, primary_button, secondary_button, segment_chip, show_toast,
    text_field,
};

#[derive(Clone, Copy)]
pub struct RuleSetsUiState {
    pub owner: Owner,
    pub items: Signal<Vec<RuleSetEntry>>,
    pub groups: Signal<Vec<RuleSetGroup>>,
    pub add_open: Signal<bool>,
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
        market_open: signal(false),
        mirror: signal(MarketMirror::JsDelivr),
        draft_tag: signal(String::new()),
        draft_url: signal(String::new()),
        draft_format: signal(RuleSetFormat::Binary),
        busy: signal(false),
        updating_id: signal(None),
    };

    view()
        .flex_col()
        .gap_4()
        .child(header_card(app, ui))
        .child(when(
            move || ui.add_open.get(),
            move || add_form_card(app, ui),
        ))
        .child(when(
            move || ui.market_open.get(),
            move || market_card(app, ui),
        ))
        .child(when(
            move || !ui.groups.get().is_empty(),
            move || groups_summary_card(ui),
        ))
        .child(when(
            move || ui.items.get().is_empty(),
            || {
                card().test_id("mobile-rulesets-empty").child(
                    text(|| t!("more.rulesets.empty"))
                        .text_size(px(14.0))
                        .text_color(move || theme().muted_foreground),
                )
            },
        ))
        .child(each(
            ui.items,
            |entry| entry.id.clone(),
            move |entry_sig, _| entry_card(app, ui, entry_sig),
        ))
        .into_element()
}

fn header_card(app: MobileState, ui: RuleSetsUiState) -> impl IntoElement {
    card()
        .test_id("mobile-rulesets-header")
        .child(
            text(|| t!("more.rulesets.title"))
                .text_size(px(17.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            text(|| t!("more.rulesets.hint"))
                .text_size(px(13.5))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(primary_button(
                    "mobile-ruleset-add-toggle",
                    || t!("more.rulesets.add"),
                    || false,
                    move || {
                        ui.market_open.set(false);
                        ui.add_open.set(!ui.add_open.get());
                    },
                )))
                .child(view().flex_1().child(secondary_button(
                    "mobile-ruleset-market-toggle",
                    || t!("more.rulesets.market"),
                    || false,
                    move || {
                        ui.add_open.set(false);
                        ui.market_open.set(!ui.market_open.get());
                    },
                ))),
        )
        .child(secondary_button(
            "mobile-ruleset-update-all",
            move || {
                if ui.busy.get() {
                    t!("common.loading")
                } else {
                    t!("more.rulesets.update_all")
                }
            },
            move || ui.busy.get() || ui.items.get().is_empty(),
            move || run_update_all(app, ui),
        ))
}

fn add_form_card(app: MobileState, ui: RuleSetsUiState) -> impl IntoElement {
    card()
        .test_id("mobile-ruleset-form")
        .child(text_field(
            "mobile-ruleset-tag",
            ui.draft_tag,
            || t!("more.rulesets.tag_placeholder"),
            false,
        ))
        .child(text_field(
            "mobile-ruleset-url",
            ui.draft_url,
            || t!("more.rulesets.url_placeholder"),
            false,
        ))
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(segment_chip(
                    "mobile-ruleset-fmt-srs",
                    move || ui.draft_format.get() == RuleSetFormat::Binary,
                    || "Binary (.srs)".into(),
                    move || ui.draft_format.set(RuleSetFormat::Binary),
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-ruleset-fmt-json",
                    move || ui.draft_format.get() == RuleSetFormat::Source,
                    || "Source (.json)".into(),
                    move || ui.draft_format.set(RuleSetFormat::Source),
                ))),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(secondary_button(
                    "mobile-ruleset-cancel",
                    || t!("common.cancel"),
                    || false,
                    move || ui.add_open.set(false),
                )))
                .child(view().flex_1().child(primary_button(
                    "mobile-ruleset-save",
                    || t!("common.save"),
                    || false,
                    move || save_custom_entry(app, ui),
                ))),
        )
}

fn groups_summary_card(ui: RuleSetsUiState) -> impl IntoElement {
    card()
        .test_id("mobile-ruleset-groups")
        .child(
            text(|| t!("more.rulesets.groups_title"))
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            text(move || {
                ui.groups
                    .get()
                    .iter()
                    .map(|g| format!("@{} ({})", g.tag, g.member_tags.len()))
                    .collect::<Vec<_>>()
                    .join("  ·  ")
            })
            .text_size(px(13.5))
            .text_color(move || theme().muted_foreground),
        )
}

fn entry_card(
    app: MobileState,
    ui: RuleSetsUiState,
    entry_sig: ReadSignal<RuleSetEntry>,
) -> impl IntoElement {
    let initial = entry_sig.get();
    let id_upd = initial.id.clone();
    let id_upd_busy = initial.id.clone();
    let id_del = initial.id;
    let is_remote = matches!(initial.source, RuleSetSource::Remote { .. });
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
                })),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(move || entry_sig.get().tag)
                        .text_size(px(13.0))
                        .text_color(move || theme().muted_foreground),
                )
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
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(when(
                    move || is_remote,
                    move || {
                        let id_a = id_upd.clone();
                        let id_b = id_upd_busy.clone();
                        view().flex_1().child(secondary_button(
                            "mobile-ruleset-update-one",
                            move || {
                                if ui.updating_id.get().as_deref() == Some(id_b.as_str()) {
                                    t!("common.loading")
                                } else {
                                    t!("common.refresh")
                                }
                            },
                            move || ui.busy.get() || ui.updating_id.get().is_some(),
                            move || run_update_one(app, ui, id_a.clone()),
                        ))
                    },
                ))
                .child(danger_button(
                    "mobile-ruleset-delete",
                    || t!("common.delete"),
                    move || ui.busy.get(),
                    move || remove_entry(app, ui, &id_del),
                )),
        )
}

fn save_custom_entry(app: MobileState, ui: RuleSetsUiState) {
    let tag = ui.draft_tag.get().trim().to_owned();
    let url = ui.draft_url.get().trim().to_owned();
    if let Err(err) = validate_rule_set_tag(&tag) {
        haptic(Haptic::Notification(HapticNotification::Warning));
        show_toast(err.to_string());
        return;
    }
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        haptic(Haptic::Notification(HapticNotification::Warning));
        show_toast(t!("more.rulesets.toast.invalid_url"));
        return;
    }
    let entry = RuleSetEntry {
        id: Uuid::new_v4().to_string(),
        tag: tag.clone(),
        name: tag,
        category: "custom".into(),
        source: RuleSetSource::Remote {
            url,
            format: ui.draft_format.get(),
        },
        remote_state: RuleSetRemoteState::default(),
        created_at: unix_now(),
    };
    append_and_persist(app, ui, entry, true);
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
    let tag = entry.tag.clone();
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
    show_toast(t!("more.rulesets.toast.added", tag = tag));
    run_update_one(app, ui, id);
}

fn remove_entry(app: MobileState, ui: RuleSetsUiState, id: &str) {
    let store = RuleSetStore::new(app.data_dir());
    let mut manifest = store.load_manifest().unwrap_or_default();
    manifest.items.retain(|e| e.id != id);
    if let Err(err) = store.save_manifest(&manifest) {
        haptic(Haptic::Notification(HapticNotification::Error));
        show_toast(err.to_string());
        return;
    }
    let _ = store.sync_files(&manifest.items);
    ui.items.set(manifest.items);
    haptic(Haptic::Selection);
    show_toast(t!("more.rulesets.toast.deleted"));
}

fn run_update_one(app: MobileState, ui: RuleSetsUiState, id: String) {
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
            store.save_manifest(&manifest)?;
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
            store.save_manifest(&manifest)?;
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
