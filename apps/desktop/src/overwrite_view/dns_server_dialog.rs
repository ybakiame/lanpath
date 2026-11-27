//! `dns.json` 上游服务器新增 / 编辑模态对话框：带明确字段标签与 `detour` 出站选择器。

use lanpath_client::singbox_overwrite::{SingboxSliceKind, dns_protocol_label};
use nsh_base::SelectItem;
use nsh_core::prelude::*;
use serde_json::Value;

use super::dns_servers::{DnsEditorDraft, default_port_for};
use super::forms::mutate_section;
use super::state::OverwriteState;
use crate::singbox_overwrite::SingboxOverwriteService;
use crate::ui::button::{ButtonSize, ButtonVariant, button};
use crate::ui::dialog::{DialogSize, form_dialog};
use crate::ui::icon::{Icon, Tone, icon_sized};
use crate::ui::input::{field, input};
use crate::ui::select::select;

pub(super) fn dns_server_dialog(state: OverwriteState, draft: DnsEditorDraft) -> AnyElement {
    let editing_index = draft.editing_index;
    let tag_sig = draft.tag;
    let type_sig = draft.server_type;
    let server_sig = draft.server;
    let port_sig = draft.port;
    let detour_sig = draft.detour;

    let outbound_tags = SingboxOverwriteService::open()
        .map(|s| s.load_outbound_tags())
        .unwrap_or_default();
    let detour_options_memo = computed(move || {
        let mut opts = vec![(String::new(), t!("overwrite.dns.detour_none"))];
        for tag in &outbound_tags {
            if !matches!(tag.as_str(), "reject" | "block") {
                opts.push((tag.clone(), tag.clone()));
            }
        }
        let cur = detour_sig.get();
        if !cur.is_empty() && !opts.iter().any(|(v, _)| v == &cur) {
            opts.push((cur.clone(), cur));
        }
        vec![opts]
    });

    let body = view()
        .test_id("overwrite-dns-server-dialog")
        .flex_col()
        .gap_3()
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_start()
                .gap_3()
                .child(
                    view().flex_1().min_w(px(160.0)).child(
                        field().label(|| t!("overwrite.dns.field_tag")).control(
                            input(tag_sig)
                                .test_id("overwrite-dns-new-tag")
                                .placeholder(|| "ali-doh".into())
                                .accessible_name(|| "DNS tag".into())
                                .on_change(move |v| tag_sig.set(v)),
                        ),
                    ),
                )
                .child(
                    view().w(px(160.0)).child(
                        field()
                            .label(|| t!("overwrite.dns.field_type"))
                            .control(select(
                                ["https", "tls", "udp", "quic", "h3", "local"]
                                    .iter()
                                    .map(|k| {
                                        SelectItem::new(
                                            *k,
                                            format!("{} ({k})", dns_protocol_label(k)),
                                        )
                                    })
                                    .collect(),
                                move || Some(type_sig.get().into()),
                                move |v| {
                                    if let Some(v) = v {
                                        let kind = v.to_string();
                                        if let Some(p) = default_port_for(&kind) {
                                            port_sig.set(p.to_string());
                                        } else {
                                            port_sig.set(String::new());
                                        }
                                        type_sig.set(kind);
                                    }
                                },
                            )),
                    ),
                ),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_start()
                .gap_3()
                .child(
                    view().flex_1().min_w(px(200.0)).child(
                        field().label(|| t!("overwrite.dns.field_server")).control(
                            input(server_sig)
                                .test_id("overwrite-dns-new-server")
                                .placeholder(|| "1.1.1.1".into())
                                .accessible_name(|| "DNS server".into())
                                .on_change(move |v| server_sig.set(v)),
                        ),
                    ),
                )
                .child(
                    view().w(px(100.0)).child(
                        field().label(|| t!("overwrite.dns.field_port")).control(
                            input(port_sig)
                                .test_id("overwrite-dns-new-port")
                                .placeholder(|| "443".into())
                                .accessible_name(|| "DNS port".into())
                                .on_change(move |v| port_sig.set(v)),
                        ),
                    ),
                ),
        )
        .child(field().label(|| t!("overwrite.dns.field_detour")).control(
            view().test_id("overwrite-dns-new-detour").child(each(
                detour_options_memo,
                |opts: &Vec<(String, String)>| {
                    opts.iter()
                        .map(|(v, _)| v.as_str())
                        .collect::<Vec<_>>()
                        .join("|")
                },
                move |opts_sig, _| {
                    let items = opts_sig
                        .get_untracked()
                        .into_iter()
                        .map(|(v, lbl)| SelectItem::new(v, lbl))
                        .collect();
                    select(
                        items,
                        move || Some(detour_sig.get().into()),
                        move |chosen| {
                            if let Some(val) = chosen {
                                detour_sig.set(val.to_string());
                            }
                        },
                    )
                },
            )),
        ));

    let save_draft = draft;
    let footer = view()
        .flex_row()
        .items_center()
        .justify_end()
        .gap_2()
        .child(
            button(ButtonVariant::Outline)
                .size(ButtonSize::Md)
                .label(|| t!("common.cancel"))
                .on_press(move || draft.close()),
        )
        .child(
            button(ButtonVariant::Primary)
                .size(ButtonSize::Md)
                .test_id("overwrite-dns-add")
                .prefix(|| icon_sized(Icon::Check, Tone::OnPrimary, 13.0))
                .label(move || {
                    if editing_index.get().is_some() {
                        t!("overwrite.dns.save_server")
                    } else {
                        t!("overwrite.dns.add_server")
                    }
                })
                .on_press(move || {
                    let Some(entry) = save_draft.build_server_value() else {
                        return;
                    };
                    let target_idx = save_draft.editing_index.get();
                    mutate_section(&state, SingboxSliceKind::Dns, |s| {
                        if let Some(root) = s.as_object_mut() {
                            let arr = root
                                .entry("servers")
                                .or_insert_with(|| Value::Array(Vec::new()));
                            if let Some(arr) = arr.as_array_mut() {
                                if let Some(idx) = target_idx
                                    && idx < arr.len()
                                {
                                    arr[idx] = entry;
                                } else {
                                    arr.push(entry);
                                }
                            }
                        }
                    });
                    save_draft.close();
                }),
        );

    form_dialog(
        move || {
            if editing_index.get().is_some() {
                t!("overwrite.dns.edit_server")
            } else {
                t!("overwrite.dns.add_server")
            }
        },
        DialogSize::Form,
        element_ref(),
        move || draft.close(),
        body,
        footer,
    )
    .into_element()
}
