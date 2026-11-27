//! `dns.json` 切片可视化表单辅助：国内外推荐 DNS 预设。

use lanpath_client::singbox_overwrite::{
    DnsPresetRegion, DnsPresetSpec, SingboxSliceKind, recommended_dns_presets,
};
use nsh_base::theme;
use nsh_core::prelude::*;
use serde_json::Value;

use crate::app_state::MobileState;
use crate::overwrite_view::{OverwriteUiState, mutate_section};
use crate::theme::AppLanguage;
use crate::ui::{card, secondary_button, segment_chip, show_toast};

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
