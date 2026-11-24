//! `dns.json` 切片可视化表单辅助：国内外推荐 DNS 预设与 DNS 规则集分流。

use lanpath_client::singbox_overwrite::{
    DnsPresetRegion, DnsPresetSpec, SingboxSliceKind, recommended_dns_presets,
};
use nsh_base::theme;
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::app_state::MobileState;
use crate::overwrite_dns::live_dns_server_tags;
use crate::overwrite_view::{OverwriteUiState, mutate_section, parse_active_json};
use crate::ruleset_picker::{contains_token, extract_used_rule_sets, ruleset_picker_field};
use crate::theme::AppLanguage;
use crate::ui::{card, danger_button, primary_button, secondary_button, segment_chip, show_toast};
use crate::ui_overlays::{mobile_modal, mobile_select};

pub fn presets_card(
    app: MobileState,
    ui: OverwriteUiState,
    region: Signal<DnsPresetRegion>,
) -> impl IntoElement {
    let presets = move || {
        let target = region.get();
        recommended_dns_presets()
            .iter()
            .copied()
            .filter(|p| p.region == target)
            .collect::<Vec<_>>()
    };

    card()
        .child(
            text(|| t!("more.overwrite.dns_presets_title"))
                .text_size(px(15.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(segment_chip(
                    "mobile-overwrite-dns-region-cn",
                    move || region.get() == DnsPresetRegion::Domestic,
                    || t!("more.overwrite.dns_region_domestic"),
                    move || region.set(DnsPresetRegion::Domestic),
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-overwrite-dns-region-intl",
                    move || region.get() == DnsPresetRegion::International,
                    || t!("more.overwrite.dns_region_intl"),
                    move || region.set(DnsPresetRegion::International),
                ))),
        )
        .child(each(
            presets,
            |p: &DnsPresetSpec| p.id.to_owned(),
            move |p_sig, _| {
                let spec = p_sig.get_untracked();
                let replace_tag = match spec.region {
                    DnsPresetRegion::Domestic => "local",
                    DnsPresetRegion::International => "proxy",
                };
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .p_2()
                    .rounded(px(12.0))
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
                                        spec.name_zh.to_owned()
                                    } else {
                                        spec.name_en.to_owned()
                                    }
                                })
                                .text_size(px(13.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().foreground),
                            )
                            .child(
                                text(format!(
                                    "{}://{}:{}",
                                    spec.server_type, spec.server, spec.server_port
                                ))
                                .text_size(px(12.0))
                                .text_color(move || theme().muted_foreground),
                            ),
                    )
                    .child(secondary_button(
                        "mobile-overwrite-dns-preset-use",
                        move || t!("more.overwrite.dns_replace_tag", tag = replace_tag),
                        || false,
                        move || apply_dns_preset(ui, spec, replace_tag),
                    ))
            },
        ))
}

fn apply_dns_preset(ui: OverwriteUiState, spec: DnsPresetSpec, replace_tag: &str) {
    let entry = spec.to_server_json(Some(replace_tag));
    mutate_section(ui, SingboxSliceKind::Dns, |s| {
        if let Some(arr) = s.get_mut("servers").and_then(Value::as_array_mut) {
            if let Some(slot) = arr
                .iter_mut()
                .find(|item| item.get("tag").and_then(Value::as_str) == Some(replace_tag))
            {
                *slot = entry;
            } else {
                arr.push(entry);
            }
        }
    });
    haptic(Haptic::Selection);
    show_toast(t!(
        "more.overwrite.toast.dns_preset_applied",
        tag = replace_tag
    ));
}

pub fn dns_rules_card(
    app: MobileState,
    ui: OverwriteUiState,
    draft_rs: Signal<String>,
    draft_srv: Signal<String>,
) -> impl IntoElement {
    let add_open = signal(false);
    let rules = move || {
        parse_active_json(ui)
            .and_then(|v| v.pointer("/dns/rules").and_then(Value::as_array).cloned())
            .unwrap_or_default()
    };

    card()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(|| t!("more.overwrite.dns_rules_title"))
                        .text_size(px(15.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(secondary_button(
                    "mobile-overwrite-dns-rule-add-toggle",
                    || t!("more.overwrite.dns_add_rule"),
                    || false,
                    move || {
                        draft_rs.set(String::new());
                        add_open.set(true);
                        haptic(Haptic::Selection);
                    },
                )),
        )
        .child(each(
            rules,
            |r: &Value| r.to_string(),
            move |rule_sig, idx| {
                let r = rule_sig.get_untracked();
                let rs = r
                    .get("rule_set")
                    .and_then(Value::as_str)
                    .map(|s| format!("rule_set: {s}"))
                    .unwrap_or_else(|| r.to_string());
                let srv = r.get("server").and_then(Value::as_str).unwrap_or("—");
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .p_2()
                    .rounded(px(12.0))
                    .bg(move || theme().background)
                    .border(px(1.0))
                    .border_color(move || theme().border.opacity(0.32_f32))
                    .child(
                        text(format!("{rs} → {srv}"))
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(12.5))
                            .text_color(move || theme().foreground),
                    )
                    .child(danger_button(
                        "mobile-overwrite-dns-rule-del",
                        || t!("common.delete"),
                        || false,
                        move || {
                            mutate_section(ui, SingboxSliceKind::Dns, |s| {
                                let i = idx.get();
                                if let Some(arr) = s.get_mut("rules").and_then(Value::as_array_mut)
                                    && i < arr.len()
                                {
                                    arr.remove(i);
                                }
                            });
                            haptic(Haptic::Selection);
                        },
                    ))
            },
        ))
        .child(when(
            move || add_open.get(),
            move || {
                let body = view()
                    .flex_col()
                    .gap_3()
                    .child(ruleset_picker_field(
                        "mobile-overwrite-dns-picker",
                        app.data_dir(),
                        draft_rs,
                        move || extract_used_rule_sets(&rules()),
                        move |tok| draft_rs.set(tok),
                    ))
                    .child(mobile_select(
                        "mobile-overwrite-dns-rule-srv",
                        || t!("more.overwrite.dns_select_server"),
                        || t!("more.overwrite.dns_select_server"),
                        move || {
                            let mut tags = live_dns_server_tags(ui);
                            let cur = draft_srv.get();
                            if !cur.is_empty() && !tags.iter().any(|t| t == &cur) {
                                tags.push(cur);
                            }
                            tags.into_iter().map(|t| (t.clone(), t)).collect()
                        },
                        move || draft_srv.get(),
                        move |val| draft_srv.set(val),
                    ));
                let footer = view()
                    .flex_row()
                    .gap_3()
                    .child(view().flex_1().child(secondary_button(
                        "mobile-overwrite-dns-rule-cancel",
                        || t!("common.cancel"),
                        || false,
                        move || add_open.set(false),
                    )))
                    .child(view().flex_1().child(primary_button(
                        "mobile-overwrite-dns-rule-add",
                        || t!("common.save"),
                        || false,
                        move || {
                            let target = draft_rs.get().trim().to_owned();
                            let srv = draft_srv.get().trim().to_owned();
                            if target.is_empty() || srv.is_empty() {
                                show_toast(t!("more.rules.toast.invalid"));
                                return;
                            }
                            if contains_token(&extract_used_rule_sets(&rules()), &target) {
                                show_toast(t!(
                                    "more.rulesets.picker_already_configured",
                                    target = target
                                ));
                                return;
                            }
                            mutate_section(ui, SingboxSliceKind::Dns, |s| {
                                if let Some(obj) = s.as_object_mut() {
                                    let arr = obj
                                        .entry("rules")
                                        .or_insert_with(|| Value::Array(Vec::new()));
                                    if let Some(arr) = arr.as_array_mut() {
                                        arr.push(json!({ "rule_set": target, "server": srv }));
                                    }
                                }
                            });
                            draft_rs.set(String::new());
                            add_open.set(false);
                            haptic(Haptic::Selection);
                        },
                    )))
                    .into_element();
                mobile_modal(
                    "mobile-overwrite-dns-rule-modal",
                    || t!("more.overwrite.dns_add_rule"),
                    move || add_open.set(false),
                    body,
                    Some(footer),
                )
            },
        ))
}
