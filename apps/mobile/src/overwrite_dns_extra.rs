//! `dns.json` 切片可视化表单辅助：国内外推荐 DNS 预设按需弹窗（支持实时测速、添加与替换）。

use std::collections::HashMap;

use lanpath_client::dns_probe::DnsProbeInput;
use lanpath_client::singbox_overwrite::{
    DnsPresetRegion, DnsPresetSpec, SingboxSliceKind, dns_protocol_label, recommended_dns_presets,
};
use nsh_base::theme;
use nsh_core::prelude::*;
use serde_json::Value;

use crate::app_state::MobileState;
use crate::overwrite_dns_modal::{ProbeState, probe_pill, spawn_mobile_probe};
use crate::overwrite_view::{OverwriteUiState, mutate_section, parse_active_json};
use crate::theme::AppLanguage;
use crate::ui::{Tone, pill, primary_button, secondary_button, segment_chip, show_toast};
use crate::ui_overlays::mobile_modal;

pub fn presets_modal(
    app: MobileState,
    ui: OverwriteUiState,
    owner: Owner,
    probes: Signal<HashMap<String, ProbeState>>,
    region: Signal<DnsPresetRegion>,
    modal_open: Signal<bool>,
) -> AnyElement {
    let presets = move || {
        let target = region.get();
        recommended_dns_presets()
            .iter()
            .copied()
            .filter(|p| p.region == target)
            .collect::<Vec<_>>()
    };

    let body = view()
        .flex_col()
        .gap_3()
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
                let probe_key = format!("preset:{}", spec.id);
                let probe_check = probe_key.clone();
                let probe_badge = probe_key.clone();
                let probe_run = probe_key;
                let tag_check = spec.tag;
                let already_added = move || {
                    parse_active_json(ui)
                        .and_then(|v| v.pointer("/dns/servers").and_then(Value::as_array).cloned())
                        .is_some_and(|list| {
                            list.iter().any(|item| {
                                item.get("tag")
                                    .and_then(Value::as_str)
                                    .is_some_and(|t| t.eq_ignore_ascii_case(tag_check))
                            })
                        })
                };

                view()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .rounded(crate::theme::panel_radius)
                    .bg(move || theme().background)
                    .border(px(1.0))
                    .border_color(move || theme().border.opacity(0.32_f32))
                    .child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.0))
                            .child(pill(Tone::Neutral, move || {
                                dns_protocol_label(spec.server_type).to_owned()
                            }))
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
                            .child(when(
                                move || probes.with(|m| m.contains_key(&probe_check)),
                                move || probe_pill(probes, probe_badge.clone()),
                            )),
                    )
                    .child(
                        text(match spec.detour {
                            Some(d) => format!("{}:{} · via {d}", spec.server, spec.server_port),
                            None => format!("{}:{}", spec.server, spec.server_port),
                        })
                        .text_size(px(12.0))
                        .text_color(move || theme().muted_foreground),
                    )
                    .child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .child(secondary_button(
                                "mobile-overwrite-dns-preset-probe",
                                || t!("more.overwrite.dns_probe"),
                                || false,
                                move || {
                                    spawn_mobile_probe(
                                        owner,
                                        probes,
                                        probe_run.clone(),
                                        DnsProbeInput {
                                            server_type: spec.server_type.to_owned(),
                                            server: spec.server.to_owned(),
                                            server_port: Some(spec.server_port),
                                            domain: None,
                                        },
                                    );
                                },
                            ))
                            .child(secondary_button(
                                "mobile-overwrite-dns-preset-add",
                                move || {
                                    if already_added() {
                                        t!("more.rulesets.market_added")
                                    } else {
                                        t!("more.overwrite.dns_preset_add")
                                    }
                                },
                                already_added,
                                move || add_dns_preset(ui, spec),
                            ))
                            .child(secondary_button(
                                "mobile-overwrite-dns-preset-use",
                                move || t!("more.overwrite.dns_replace_tag", tag = replace_tag),
                                || false,
                                move || apply_dns_preset(ui, spec, replace_tag),
                            )),
                    )
            },
        ));

    let footer = primary_button(
        "mobile-overwrite-dns-presets-done",
        || t!("common.close"),
        || false,
        move || modal_open.set(false),
    )
    .into_element();

    mobile_modal(
        "mobile-overwrite-dns-presets-modal",
        || t!("more.overwrite.dns_presets_title"),
        move || modal_open.set(false),
        body,
        Some(footer),
    )
}

fn add_dns_preset(ui: OverwriteUiState, spec: DnsPresetSpec) {
    mutate_section(ui, SingboxSliceKind::Dns, |s| {
        if let Some(root) = s.as_object_mut() {
            let arr = root
                .entry("servers")
                .or_insert_with(|| Value::Array(Vec::new()));
            if let Some(arr) = arr.as_array_mut()
                && !arr.iter().any(|item| {
                    item.get("tag")
                        .and_then(Value::as_str)
                        .is_some_and(|t| t.eq_ignore_ascii_case(spec.tag))
                })
            {
                arr.push(spec.to_server_json(None));
            }
        }
    });
    haptic(Haptic::Selection);
    show_toast(t!(
        "more.overwrite.toast.dns_preset_applied",
        tag = spec.tag
    ));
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
