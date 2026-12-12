//! 规则集新增/编辑弹窗与精选社区规则集市场弹窗（MetaCubeX `meta-rules-dat@sing`）。

use lanpath_client::rulesets::{
    MarketMirror, MarketRuleSetSpec, RuleSetEntry, RuleSetFormat, RuleSetRemoteState,
    RuleSetSource, RuleSetStore, market_catalog, validate_entries, validate_rule_set_tag,
};
use nsh_base::theme;
use nsh_core::prelude::*;
use uuid::Uuid;

use crate::app_state::MobileState;
use crate::rulesets_view::{RuleSetsUiState, append_and_persist, run_update_one, unix_now};
use crate::theme::AppLanguage;
use crate::ui::{primary_button, secondary_button, segment_chip, show_toast, text_field};
use crate::ui_overlays::mobile_modal;

pub fn ruleset_form_modal(app: MobileState, ui: RuleSetsUiState) -> AnyElement {
    let body = view()
        .flex_col()
        .gap_3()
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
        );
    let footer = view()
        .flex_row()
        .gap_3()
        .child(view().flex_1().child(secondary_button(
            "mobile-ruleset-cancel",
            || t!("common.cancel"),
            || false,
            move || {
                ui.add_open.set(false);
                ui.editing_id.set(None);
            },
        )))
        .child(view().flex_1().child(primary_button(
            "mobile-ruleset-save",
            || t!("common.save"),
            || false,
            move || save_custom_entry(app, ui),
        )))
        .into_element();
    mobile_modal(
        "mobile-ruleset-form",
        move || {
            if ui.editing_id.get().is_some() {
                t!("more.rulesets.edit")
            } else {
                t!("more.rulesets.add")
            }
        },
        move || {
            ui.add_open.set(false);
            ui.editing_id.set(None);
        },
        body,
        Some(footer),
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
    if let Some(edit_id) = ui.editing_id.get() {
        let store = RuleSetStore::new(app.data_dir());
        let mut manifest = store.load_manifest().unwrap_or_default();
        let Some(existing) = manifest.items.iter_mut().find(|e| e.id == edit_id) else {
            return;
        };
        let old_tag = existing.tag.clone();
        if existing.name == old_tag || existing.name.trim().is_empty() {
            existing.name = tag.clone();
        }
        existing.tag = tag.clone();
        existing.source = RuleSetSource::Remote {
            url,
            format: ui.draft_format.get(),
        };
        if !old_tag.eq_ignore_ascii_case(&tag) {
            for group in &mut manifest.groups {
                for m in &mut group.member_tags {
                    if m.eq_ignore_ascii_case(&old_tag) {
                        *m = tag.clone();
                    }
                }
            }
        }
        if let Err(err) =
            validate_entries(&manifest.items).and_then(|()| store.save_manifest(&manifest))
        {
            haptic(Haptic::Notification(HapticNotification::Warning));
            show_toast(err.to_string());
            return;
        }
        ui.items.set(manifest.items);
        ui.groups.set(manifest.groups);
        ui.editing_id.set(None);
        ui.draft_tag.set(String::new());
        ui.draft_url.set(String::new());
        ui.add_open.set(false);
        haptic(Haptic::Notification(HapticNotification::Success));
        show_toast(t!("more.rulesets.toast.saved", tag = tag));
        run_update_one(app, ui, edit_id);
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

pub fn market_card(app: MobileState, ui: RuleSetsUiState) -> AnyElement {
    let specs: Vec<MarketRuleSetSpec> = market_catalog().iter().copied().take(12).collect();
    let body = view()
        .flex_col()
        .gap_3()
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(segment_chip(
                    "mobile-ruleset-mirror-jsdelivr",
                    move || ui.mirror.get() == MarketMirror::JsDelivr,
                    || "jsDelivr".into(),
                    move || ui.mirror.set(MarketMirror::JsDelivr),
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-ruleset-mirror-github",
                    move || ui.mirror.get() == MarketMirror::GitHubRaw,
                    || "GitHub Raw".into(),
                    move || ui.mirror.set(MarketMirror::GitHubRaw),
                ))),
        )
        .child(
            view()
                .flex_col()
                .gap_2()
                .children(specs.into_iter().map(move |spec| {
                    let already = move || ui.items.get().iter().any(|e| e.tag == spec.tag);
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .p_3()
                        .rounded(crate::theme::panel_radius)
                        .bg(move || theme().background)
                        .border(px(1.0))
                        .border_color(move || theme().border.opacity(0.32_f32))
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex_col()
                                .gap_1()
                                .child(
                                    text(move || {
                                        if app.prefs.get().language == AppLanguage::ZhCn {
                                            format!("{} ({})", spec.name_zh, spec.tag)
                                        } else {
                                            format!("{} ({})", spec.name_en, spec.tag)
                                        }
                                    })
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(move || theme().foreground),
                                )
                                .child(
                                    text(move || {
                                        if app.prefs.get().language == AppLanguage::ZhCn {
                                            spec.description_zh.to_owned()
                                        } else {
                                            spec.description_en.to_owned()
                                        }
                                    })
                                    .text_size(px(12.5))
                                    .text_color(move || theme().muted_foreground),
                                ),
                        )
                        .child(secondary_button(
                            "mobile-ruleset-market-add",
                            move || {
                                if already() {
                                    t!("more.rulesets.installed")
                                } else {
                                    t!("more.rulesets.install")
                                }
                            },
                            already,
                            move || install_from_market(app, ui, spec),
                        ))
                })),
        );

    mobile_modal(
        "mobile-ruleset-market",
        || t!("more.rulesets.market_title"),
        move || ui.market_open.set(false),
        body,
        None,
    )
}

fn install_from_market(app: MobileState, ui: RuleSetsUiState, spec: MarketRuleSetSpec) {
    let name = if app.prefs.get().language == AppLanguage::ZhCn {
        spec.name_zh.to_owned()
    } else {
        spec.name_en.to_owned()
    };
    let entry = RuleSetEntry {
        id: Uuid::new_v4().to_string(),
        tag: spec.tag.to_owned(),
        name,
        category: spec.category.to_owned(),
        source: RuleSetSource::Remote {
            url: spec.url_for_mirror(ui.mirror.get()),
            format: spec.format,
        },
        remote_state: RuleSetRemoteState::default(),
        created_at: unix_now(),
    };
    append_and_persist(app, ui, entry, false);
}
