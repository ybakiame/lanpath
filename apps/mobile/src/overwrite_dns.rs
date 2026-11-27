//! `dns.json` 切片可视化表单（对齐桌面端）：基础解析策略与 DNS 上游列表增删。

use lanpath_client::singbox_overwrite::{DnsPresetRegion, SingboxSliceKind};
use nsh_base::theme;
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::app_state::MobileState;
use crate::overwrite_dns_extra::presets_card;
use crate::overwrite_dns_rules::dns_rules_card;
use crate::overwrite_view::{
    OverwriteUiState, load_outbound_tags, mutate_section, parse_active_json, read_bool, read_str,
    toggle_row,
};
use crate::ui::{
    Tone, card, danger_button, pill, primary_button, secondary_button, segment_chip, show_toast,
    text_field,
};
use crate::ui_overlays::{mobile_modal, mobile_select};

pub fn dns_form(app: MobileState, ui: OverwriteUiState) -> AnyElement {
    let region = signal(DnsPresetRegion::Domestic);
    let add_srv_open = signal(false);
    let srv_tag = signal(String::new());
    let srv_type = signal("https".to_owned());
    let srv_addr = signal(String::new());
    let srv_detour = signal(String::new());
    let draft_rs = signal(String::new());
    let draft_srv = signal("local".to_owned());

    view()
        .flex_col()
        .gap_3()
        .child(base_card(ui))
        .child(servers_card(
            app,
            ui,
            add_srv_open,
            srv_tag,
            srv_type,
            srv_addr,
            srv_detour,
        ))
        .child(presets_card(app, ui, region))
        .child(dns_rules_card(app, ui, draft_rs, draft_srv))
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
                        move || st.to_owned(),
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
    add_open: Signal<bool>,
    srv_tag: Signal<String>,
    srv_type: Signal<String>,
    srv_addr: Signal<String>,
    srv_detour: Signal<String>,
) -> impl IntoElement {
    let servers = move || {
        parse_active_json(ui)
            .and_then(|v| v.pointer("/dns/servers").and_then(Value::as_array).cloned())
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
                    text(|| t!("more.overwrite.dns_servers_title"))
                        .text_size(px(15.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(secondary_button(
                    "mobile-overwrite-dns-srv-add-toggle",
                    || t!("more.overwrite.dns_add_server"),
                    || false,
                    move || {
                        srv_tag.set(String::new());
                        srv_type.set("https".to_owned());
                        srv_addr.set(String::new());
                        srv_detour.set(String::new());
                        add_open.set(true);
                        haptic(Haptic::Selection);
                    },
                )),
        )
        .child(when(
            move || add_open.get(),
            move || {
                add_dns_server_modal(app, ui, add_open, srv_tag, srv_type, srv_addr, srv_detour)
            },
        ))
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
                let addr = s
                    .get("server")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let detour = s
                    .get("detour")
                    .and_then(Value::as_str)
                    .map(|d| format!(" · via {d}"))
                    .unwrap_or_default();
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
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(pill(Tone::Neutral, move || kind.clone()))
                                    .child(
                                        text(tag)
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(move || theme().foreground),
                                    ),
                            )
                            .child(
                                text(format!("{addr}{detour}"))
                                    .text_size(px(12.0))
                                    .text_color(move || theme().muted_foreground),
                            ),
                    )
                    .child(danger_button(
                        "mobile-overwrite-dns-srv-del",
                        || t!("common.delete"),
                        || false,
                        move || {
                            mutate_section(ui, SingboxSliceKind::Dns, |sec| {
                                let i = idx.get();
                                if let Some(arr) =
                                    sec.get_mut("servers").and_then(Value::as_array_mut)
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
}

fn add_dns_server_modal(
    app: MobileState,
    ui: OverwriteUiState,
    add_open: Signal<bool>,
    srv_tag: Signal<String>,
    srv_type: Signal<String>,
    srv_addr: Signal<String>,
    srv_detour: Signal<String>,
) -> AnyElement {
    let data_dir = app.data_dir();
    let body =
        view()
            .flex_col()
            .gap_3()
            .child(text_field(
                "mobile-overwrite-dns-srv-tag",
                srv_tag,
                || "tag (e.g. ali-doh)".into(),
                false,
            ))
            .child(
                view().flex_row().gap_2().children(
                    ["https", "tls", "udp", "quic"]
                        .into_iter()
                        .map(move |kind| {
                            view().flex_1().child(segment_chip(
                                "mobile-overwrite-dns-srv-type",
                                move || srv_type.get() == kind,
                                move || kind.to_ascii_uppercase(),
                                move || srv_type.set(kind.to_owned()),
                            ))
                        }),
                ),
            )
            .child(text_field(
                "mobile-overwrite-dns-srv-addr",
                srv_addr,
                || "server (e.g. 223.5.5.5)".into(),
                false,
            ))
            .child(
                text(|| t!("more.overwrite.dns_detour_label"))
                    .text_size(px(13.0))
                    .text_color(move || theme().muted_foreground),
            )
            .child(mobile_select(
                "mobile-overwrite-dns-srv-detour",
                || t!("more.overwrite.dns_detour_label"),
                || t!("more.overwrite.dns_detour_none"),
                move || {
                    let mut opts = vec![(String::new(), t!("more.overwrite.dns_detour_none"))];
                    for tag in load_outbound_tags(&data_dir) {
                        if !matches!(tag.as_str(), "reject" | "block") {
                            opts.push((tag.clone(), tag));
                        }
                    }
                    opts
                },
                move || srv_detour.get(),
                move |val| srv_detour.set(val),
            ));

    let footer = view()
        .flex_row()
        .gap_3()
        .child(view().flex_1().child(secondary_button(
            "mobile-overwrite-dns-srv-cancel",
            || t!("common.cancel"),
            || false,
            move || add_open.set(false),
        )))
        .child(view().flex_1().child(primary_button(
            "mobile-overwrite-dns-srv-save",
            || t!("common.save"),
            || false,
            move || {
                let tag = srv_tag.get().trim().to_owned();
                let addr = srv_addr.get().trim().to_owned();
                if tag.is_empty() || addr.is_empty() {
                    show_toast(t!("more.rules.toast.invalid"));
                    return;
                }
                let kind = srv_type.get();
                let port: u16 = match kind.as_str() {
                    "https" => 443,
                    "tls" | "quic" => 853,
                    _ => 53,
                };
                let mut obj = serde_json::Map::new();
                obj.insert("tag".into(), Value::String(tag));
                obj.insert("type".into(), Value::String(kind));
                obj.insert("server".into(), Value::String(addr));
                obj.insert("server_port".into(), json!(port));
                let detour = srv_detour.get().trim().to_owned();
                if !detour.is_empty() {
                    obj.insert("detour".into(), Value::String(detour));
                }
                mutate_section(ui, SingboxSliceKind::Dns, |s| {
                    if let Some(arr) = s.get_mut("servers").and_then(Value::as_array_mut) {
                        arr.push(Value::Object(obj));
                    }
                });
                srv_tag.set(String::new());
                srv_addr.set(String::new());
                srv_detour.set(String::new());
                add_open.set(false);
                haptic(Haptic::Selection);
            },
        )))
        .into_element();

    mobile_modal(
        "mobile-overwrite-dns-srv-modal",
        || t!("more.overwrite.dns_add_server"),
        move || add_open.set(false),
        body,
        Some(footer),
    )
}
