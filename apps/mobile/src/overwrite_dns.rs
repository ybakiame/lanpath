//! `dns.json` 切片可视化表单：可读 IP 策略、上游角色识别、实测延迟、点击编辑与按需预设弹层。

use std::collections::HashMap;
use std::rc::Rc;

use lanpath_client::singbox_overwrite::{
    DnsPresetRegion, SingboxOverwriteStore, SingboxSliceKind, dns_protocol_label,
};
use nsh_base::{button, theme};
use nsh_core::prelude::*;
use serde_json::Value;

use crate::app_state::MobileState;
use crate::overwrite_dns_extra::presets_modal;
use crate::overwrite_dns_modal::{
    DnsServerDraft, ProbeState, dns_server_modal, probe_input_from_server, probe_pill,
    spawn_mobile_probe,
};
use crate::overwrite_dns_rules::dns_rules_card;
use crate::overwrite_view::{
    OverwriteUiState, mutate_section, parse_active_json, read_bool, read_str, toggle_row,
};
use crate::ui::{Tone, card, pill, primary_button, secondary_button, segment_chip, show_toast};
use crate::ui_compact::{RowAction, row_more_popover};
use crate::ui_overlays::mobile_select;

pub fn dns_form(app: MobileState, ui: OverwriteUiState) -> AnyElement {
    let page_owner = Owner::current();
    let probes = signal(HashMap::<String, ProbeState>::new());
    let region = signal(DnsPresetRegion::Domestic);
    let presets_open = signal(false);
    let draft = DnsServerDraft::new();
    let draft_rs = signal(String::new());
    let draft_srv = signal("local".to_owned());

    view()
        .flex_col()
        .gap_3()
        .child(base_card(ui))
        .child(servers_card(
            app,
            ui,
            page_owner,
            probes,
            draft,
            presets_open,
        ))
        .child(dns_rules_card(app, ui, draft_rs, draft_srv))
        .child(when(
            move || presets_open.get(),
            move || presets_modal(app, ui, page_owner, probes, region, presets_open),
        ))
        .child(when(
            move || draft.open.get(),
            move || dns_server_modal(app, ui, draft),
        ))
        .into_element()
}

pub fn live_dns_server_tags(ui: OverwriteUiState) -> Vec<String> {
    let mut tags = Vec::new();
    if let Some(arr) = parse_active_json(ui)
        .and_then(|v| v.pointer("/dns/servers").and_then(Value::as_array).cloned())
    {
        for item in arr {
            if let Some(tag) = item.get("tag").and_then(Value::as_str).map(str::trim)
                && !tag.is_empty()
                && !tags.iter().any(|t: &String| t == tag)
            {
                tags.push(tag.to_owned());
            }
        }
    }
    if tags.is_empty() {
        tags.push("local".to_owned());
        tags.push("proxy".to_owned());
    }
    tags
}

fn dns_strategy_label(strategy: &str) -> String {
    match strategy {
        "prefer_ipv4" => t!("more.overwrite.dns_strategy_prefer_ipv4"),
        "prefer_ipv6" => t!("more.overwrite.dns_strategy_prefer_ipv6"),
        "ipv4_only" => t!("more.overwrite.dns_strategy_ipv4_only"),
        "ipv6_only" => t!("more.overwrite.dns_strategy_ipv6_only"),
        other => other.to_owned(),
    }
}

fn base_card(ui: OverwriteUiState) -> impl IntoElement {
    let strategies = ["prefer_ipv4", "prefer_ipv6", "ipv4_only", "ipv6_only"];
    card()
        .test_id("mobile-overwrite-dns-form")
        .child(
            text(|| t!("more.overwrite.dns_strategy"))
                .text_size(px(13.5))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .children(strategies.into_iter().map(move |st| {
                    segment_chip(
                        "mobile-overwrite-dns-strategy",
                        move || read_str(ui, "/dns/strategy", "prefer_ipv4") == st,
                        move || dns_strategy_label(st),
                        move || {
                            mutate_section(ui, SingboxSliceKind::Dns, |s| {
                                if let Some(obj) = s.as_object_mut() {
                                    obj.insert("strategy".into(), Value::String(st.to_owned()));
                                }
                            });
                            haptic(Haptic::Selection);
                        },
                    )
                })),
        )
        .child(
            view()
                .flex_col()
                .gap(px(4.0))
                .child(
                    text(|| t!("more.overwrite.dns_final"))
                        .text_size(px(13.5))
                        .text_color(move || theme().muted_foreground),
                )
                .child(mobile_select(
                    "mobile-overwrite-dns-final",
                    || t!("more.overwrite.dns_final"),
                    || "proxy".into(),
                    move || {
                        let mut tags = live_dns_server_tags(ui);
                        let current = read_str(ui, "/dns/final", "proxy");
                        if !current.is_empty() && !tags.iter().any(|t| t == &current) {
                            tags.push(current);
                        }
                        tags.into_iter().map(|t| (t.clone(), t)).collect()
                    },
                    move || read_str(ui, "/dns/final", "proxy"),
                    move |v| {
                        mutate_section(ui, SingboxSliceKind::Dns, |s| {
                            if let Some(obj) = s.as_object_mut() {
                                obj.insert("final".into(), Value::String(v));
                            }
                        });
                    },
                ))
                .child(
                    text(|| t!("more.overwrite.dns_final_hint"))
                        .text_size(px(11.5))
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(toggle_row(
            "mobile-overwrite-dns-rev",
            || t!("more.overwrite.dns_reverse"),
            move || read_bool(ui, "/dns/reverse_mapping", true),
            move |v| {
                mutate_section(ui, SingboxSliceKind::Dns, |s| {
                    if let Some(obj) = s.as_object_mut() {
                        obj.insert("reverse_mapping".into(), Value::Bool(v));
                    }
                });
            },
        ))
        .child(toggle_row(
            "mobile-overwrite-dns-ind",
            || t!("more.overwrite.dns_independent"),
            move || read_bool(ui, "/dns/independent_cache", false),
            move |v| {
                mutate_section(ui, SingboxSliceKind::Dns, |s| {
                    if let Some(obj) = s.as_object_mut() {
                        obj.insert("independent_cache".into(), Value::Bool(v));
                    }
                });
            },
        ))
}

fn servers_card(
    app: MobileState,
    ui: OverwriteUiState,
    owner: Owner,
    probes: Signal<HashMap<String, ProbeState>>,
    draft: DnsServerDraft,
    presets_open: Signal<bool>,
) -> impl IntoElement {
    let resolver_tag = SingboxOverwriteStore::new(app.data_dir())
        .load_value(SingboxSliceKind::Route)
        .ok()
        .and_then(|v| {
            v.pointer("/route/default_domain_resolver/server")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_default();

    let servers = move || {
        parse_active_json(ui)
            .and_then(|v| v.pointer("/dns/servers").and_then(Value::as_array).cloned())
            .unwrap_or_default()
    };

    card()
        .child(
            view()
                .flex_col()
                .gap_2()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    text(|| t!("more.overwrite.dns_servers_title"))
                                        .text_size(px(15.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(move || theme().foreground),
                                )
                                .child(pill(Tone::Neutral, move || servers().len().to_string())),
                        )
                        .child(primary_button(
                            "mobile-overwrite-dns-srv-add-toggle",
                            || t!("more.overwrite.dns_add_server"),
                            || false,
                            move || {
                                draft.open_add();
                                haptic(Haptic::Selection);
                            },
                        )),
                )
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .child(secondary_button(
                            "mobile-overwrite-dns-probe-all",
                            || t!("more.overwrite.dns_probe_all"),
                            || false,
                            move || {
                                for srv in servers() {
                                    if let Some((key, input)) = probe_input_from_server(&srv) {
                                        spawn_mobile_probe(owner, probes, key, input);
                                    }
                                }
                                haptic(Haptic::Selection);
                            },
                        ))
                        .child(secondary_button(
                            "mobile-overwrite-dns-presets-open",
                            || t!("more.overwrite.dns_presets_btn"),
                            || false,
                            move || presets_open.set(true),
                        )),
                ),
        )
        .child(each(
            servers,
            |s: &Value| s.to_string(),
            move |srv_sig, idx| {
                let s = srv_sig.get_untracked();
                let tag = s
                    .get("tag")
                    .and_then(Value::as_str)
                    .unwrap_or("—")
                    .to_owned();
                let kind = s
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("—")
                    .to_owned();
                let proto = dns_protocol_label(&kind).to_owned();
                let addr = s
                    .get("server")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let port = s.get("server_port").and_then(Value::as_u64);
                let detour = s
                    .get("detour")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let subtitle = match (addr.is_empty(), port, detour.is_empty()) {
                    (true, _, true) => kind.clone(),
                    (true, _, false) => format!("via {detour}"),
                    (false, Some(p), true) => format!("{addr}:{p}"),
                    (false, None, true) => addr,
                    (false, Some(p), false) => format!("{addr}:{p} · via {detour}"),
                    (false, None, false) => format!("{addr} · via {detour}"),
                };

                let i = idx.get_untracked();
                let total_servers = servers().len();
                let tag_final_chk = tag.clone();
                let is_resolver = !resolver_tag.is_empty() && resolver_tag == tag;
                let probe_key = format!("srv:{tag}");
                let probe_check = probe_key.clone();
                let probe_badge = probe_key;
                let probe_obj = s.clone();
                let edit_row_obj = s.clone();
                let edit_menu_obj = s;

                let actions = vec![
                    RowAction {
                        test_id: format!("mobile-overwrite-dns-srv-edit-{i}"),
                        label: t!("subscriptions.edit"),
                        destructive: false,
                        disabled: false,
                        on_press: Rc::new(move || draft.open_edit(idx.get(), &edit_menu_obj)),
                    },
                    RowAction {
                        test_id: format!("mobile-overwrite-dns-srv-probe-{i}"),
                        label: t!("more.overwrite.dns_probe"),
                        destructive: false,
                        disabled: false,
                        on_press: Rc::new(move || {
                            if let Some((key, input)) = probe_input_from_server(&probe_obj) {
                                spawn_mobile_probe(owner, probes, key, input);
                            }
                        }),
                    },
                    RowAction {
                        test_id: format!("mobile-overwrite-dns-srv-del-{i}"),
                        label: t!("common.delete"),
                        destructive: true,
                        disabled: total_servers <= 1,
                        on_press: Rc::new(move || {
                            let cur_len = servers().len();
                            if cur_len <= 1 {
                                show_toast(t!("more.overwrite.dns_keep_last_server"));
                                return;
                            }
                            mutate_section(ui, SingboxSliceKind::Dns, |sec| {
                                let cur = idx.get();
                                if let Some(arr) =
                                    sec.get_mut("servers").and_then(Value::as_array_mut)
                                    && cur < arr.len()
                                {
                                    arr.remove(cur);
                                }
                            });
                        }),
                    },
                ];

                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .rounded(move || theme().radius)
                    .bg(move || theme().background)
                    .border(px(1.0))
                    .border_color(move || theme().border.opacity(0.32_f32))
                    .child(
                        button()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex_col()
                            .gap(px(3.0))
                            .on_press(move || {
                                draft.open_edit(idx.get(), &edit_row_obj);
                                haptic(Haptic::Selection);
                            })
                            .child(
                                view()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(pill(Tone::Neutral, move || proto.clone()))
                                    .child(
                                        text(tag)
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(move || theme().foreground),
                                    )
                                    .child(when(
                                        move || {
                                            read_str(ui, "/dns/final", "proxy") == tag_final_chk
                                        },
                                        || {
                                            pill(Tone::Primary, || {
                                                t!("more.overwrite.dns_role_final")
                                            })
                                        },
                                    ))
                                    .child(when(
                                        move || is_resolver,
                                        || {
                                            pill(Tone::Neutral, || {
                                                t!("more.overwrite.dns_role_resolver")
                                            })
                                        },
                                    ))
                                    .child(when(
                                        move || probes.with(|m| m.contains_key(&probe_check)),
                                        move || probe_pill(probes, probe_badge.clone()),
                                    )),
                            )
                            .child(
                                text(subtitle)
                                    .text_size(px(11.5))
                                    .text_color(move || theme().muted_foreground),
                            ),
                    )
                    .child(row_more_popover(
                        format!("mobile-overwrite-dns-srv-more-{i}"),
                        format!("mobile-overwrite-dns-srv-menu-{i}"),
                        actions,
                    ))
            },
        ))
}
