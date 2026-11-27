//! `dns.json` 上游弹窗编辑器、共享测速状态与探测封装。

use std::collections::HashMap;

use lanpath_client::dns_probe::{DnsProbeInput, probe_dns_server};
use lanpath_client::singbox_overwrite::{SingboxSliceKind, dns_protocol_label};
use nsh_base::theme;
use nsh_core::prelude::*;
use serde_json::{Map, Value, json};

use crate::app_state::MobileState;
use crate::overwrite_view::{OverwriteUiState, load_outbound_tags, mutate_section};
use crate::runtime::run_async_in;
use crate::ui::{primary_button, secondary_button, segment_chip, show_toast, text_field};
use crate::ui_overlays::{mobile_modal, mobile_select};

#[derive(Clone, PartialEq, Eq)]
pub enum ProbeState {
    Probing,
    Ok(u64),
    Err(String),
}

#[derive(Clone, Copy)]
pub struct DnsServerDraft {
    pub open: Signal<bool>,
    pub editing_idx: Signal<Option<usize>>,
    pub tag: Signal<String>,
    pub server_type: Signal<String>,
    pub server: Signal<String>,
    pub port: Signal<String>,
    pub detour: Signal<String>,
}

impl DnsServerDraft {
    pub fn new() -> Self {
        Self {
            open: signal(false),
            editing_idx: signal(None),
            tag: signal(String::new()),
            server_type: signal("https".to_owned()),
            server: signal(String::new()),
            port: signal("443".to_owned()),
            detour: signal(String::new()),
        }
    }

    pub fn open_add(self) {
        self.editing_idx.set(None);
        self.tag.set(String::new());
        self.server_type.set("https".to_owned());
        self.server.set(String::new());
        self.port.set("443".to_owned());
        self.detour.set(String::new());
        self.open.set(true);
    }

    pub fn open_edit(self, idx: usize, value: &Value) {
        let kind = value
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("https")
            .to_owned();
        let port = value
            .get("server_port")
            .and_then(Value::as_u64)
            .map(|p| p.to_string())
            .unwrap_or_else(|| {
                default_port_for(&kind)
                    .map(|p| p.to_string())
                    .unwrap_or_default()
            });
        self.editing_idx.set(Some(idx));
        self.tag.set(
            value
                .get("tag")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        );
        self.server_type.set(kind);
        self.server.set(
            value
                .get("server")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        );
        self.port.set(port);
        self.detour.set(
            value
                .get("detour")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        );
        self.open.set(true);
    }

    pub fn close(self) {
        self.open.set(false);
        self.editing_idx.set(None);
    }
}

pub fn default_port_for(kind: &str) -> Option<u16> {
    match kind {
        "https" | "h3" => Some(443),
        "udp" => Some(53),
        "tls" | "quic" => Some(853),
        _ => None,
    }
}

pub fn probe_input_from_server(value: &Value) -> Option<(String, DnsProbeInput)> {
    let tag = value.get("tag").and_then(Value::as_str)?.to_owned();
    let server_type = value.get("type").and_then(Value::as_str)?.to_owned();
    let server = value
        .get("server")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let server_port = value
        .get("server_port")
        .and_then(Value::as_u64)
        .and_then(|p| u16::try_from(p).ok());
    Some((
        format!("srv:{tag}"),
        DnsProbeInput {
            server_type,
            server,
            server_port,
            domain: None,
        },
    ))
}

pub fn spawn_mobile_probe(
    owner: Owner,
    probes: Signal<HashMap<String, ProbeState>>,
    key: String,
    input: DnsProbeInput,
) {
    probes.update(|m| {
        m.insert(key.clone(), ProbeState::Probing);
    });
    run_async_in(
        owner,
        async move { probe_dns_server(&input).await },
        move |outcome| {
            probes.update(|m| {
                m.insert(
                    key,
                    match outcome {
                        Ok(ms) => ProbeState::Ok(ms),
                        Err(err) => ProbeState::Err(err),
                    },
                );
            });
        },
    );
}

pub fn probe_pill(probes: Signal<HashMap<String, ProbeState>>, key: String) -> AnyElement {
    let key_bg = key.clone();
    let key_fg = key.clone();
    let cur = move |k: &str| probes.with(|m| m.get(k).cloned());
    view()
        .px(px(8.0))
        .py(px(2.0))
        .rounded(px(999.0))
        .bg(move || match cur(&key_bg) {
            Some(ProbeState::Ok(_)) => theme()
                .color("success-surface")
                .unwrap_or_else(|| theme().primary.opacity(0.14_f32)),
            Some(ProbeState::Err(_)) => theme().destructive.opacity(0.14_f32),
            Some(ProbeState::Probing) | None => theme().secondary,
        })
        .child(
            text(move || match cur(&key) {
                Some(ProbeState::Probing) => t!("more.overwrite.dns_probing"),
                Some(ProbeState::Ok(ms)) => format!("{ms} ms"),
                Some(ProbeState::Err(err)) => err,
                None => String::new(),
            })
            .text_size(px(11.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || match cur(&key_fg) {
                Some(ProbeState::Ok(_)) => {
                    theme().color("success").unwrap_or_else(|| theme().primary)
                }
                Some(ProbeState::Err(_)) => theme().destructive,
                Some(ProbeState::Probing) | None => theme().muted_foreground,
            }),
        )
        .into_element()
}

fn labeled(
    label_fn: impl Fn() -> String + 'static,
    control: impl IntoElement + 'static,
) -> impl IntoElement {
    view()
        .flex_col()
        .gap(px(5.0))
        .child(
            text(label_fn)
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().muted_foreground),
        )
        .child(control)
}

pub fn dns_server_modal(
    app: MobileState,
    ui: OverwriteUiState,
    draft: DnsServerDraft,
) -> AnyElement {
    let data_dir = app.data_dir();
    let protocols = ["https", "tls", "udp", "quic", "h3", "local"];
    let body = view()
        .flex_col()
        .gap_3()
        .child(labeled(
            || t!("more.overwrite.dns_field_tag"),
            text_field(
                "mobile-overwrite-dns-srv-tag",
                draft.tag,
                || "tag (e.g. ali-doh)".into(),
                false,
            ),
        ))
        .child(labeled(
            || t!("more.overwrite.dns_field_type"),
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .children(protocols.into_iter().map(move |kind| {
                    segment_chip(
                        "mobile-overwrite-dns-srv-type",
                        move || draft.server_type.get() == kind,
                        move || dns_protocol_label(kind).to_owned(),
                        move || {
                            if let Some(p) = default_port_for(kind) {
                                draft.port.set(p.to_string());
                            } else {
                                draft.port.set(String::new());
                            }
                            draft.server_type.set(kind.to_owned());
                        },
                    )
                })),
        ))
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(labeled(
                    || t!("more.overwrite.dns_field_server"),
                    text_field(
                        "mobile-overwrite-dns-srv-addr",
                        draft.server,
                        || "223.5.5.5".into(),
                        false,
                    ),
                )))
                .child(view().w(px(96.0)).child(labeled(
                    || t!("more.overwrite.dns_field_port"),
                    text_field(
                        "mobile-overwrite-dns-srv-port",
                        draft.port,
                        || "443".into(),
                        false,
                    ),
                ))),
        )
        .child(labeled(
            || t!("more.overwrite.dns_detour_label"),
            mobile_select(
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
                    let cur = draft.detour.get();
                    if !cur.is_empty() && !opts.iter().any(|(v, _)| v == &cur) {
                        opts.push((cur.clone(), cur));
                    }
                    opts
                },
                move || draft.detour.get(),
                move |val| draft.detour.set(val),
            ),
        ));

    let footer = view()
        .flex_row()
        .gap_3()
        .child(view().flex_1().child(secondary_button(
            "mobile-overwrite-dns-srv-cancel",
            || t!("common.cancel"),
            || false,
            move || draft.close(),
        )))
        .child(view().flex_1().child(primary_button(
            "mobile-overwrite-dns-srv-save",
            || t!("common.save"),
            || false,
            move || save_dns_server(ui, draft),
        )))
        .into_element();

    mobile_modal(
        "mobile-overwrite-dns-srv-modal",
        move || {
            if draft.editing_idx.get().is_some() {
                t!("more.overwrite.dns_edit_server")
            } else {
                t!("more.overwrite.dns_add_server")
            }
        },
        move || draft.close(),
        body,
        Some(footer),
    )
}

fn save_dns_server(ui: OverwriteUiState, draft: DnsServerDraft) {
    let tag = draft.tag.get().trim().to_owned();
    let kind = draft.server_type.get().trim().to_owned();
    let addr = draft.server.get().trim().to_owned();
    if tag.is_empty() || (kind != "local" && addr.is_empty()) {
        show_toast(t!("more.rules.toast.invalid"));
        return;
    }
    let port = draft
        .port
        .get()
        .trim()
        .parse::<u16>()
        .ok()
        .or_else(|| default_port_for(&kind));
    let mut obj = Map::new();
    obj.insert("tag".into(), Value::String(tag));
    obj.insert("type".into(), Value::String(kind));
    if !addr.is_empty() {
        obj.insert("server".into(), Value::String(addr));
    }
    if let Some(p) = port {
        obj.insert("server_port".into(), json!(p));
    }
    let detour = draft.detour.get().trim().to_owned();
    if !detour.is_empty() {
        obj.insert("detour".into(), Value::String(detour));
    }
    let built = Value::Object(obj);
    let edit_i = draft.editing_idx.get();
    mutate_section(ui, SingboxSliceKind::Dns, |s| {
        if let Some(root) = s.as_object_mut() {
            let arr = root
                .entry("servers")
                .or_insert_with(|| Value::Array(Vec::new()));
            if let Some(arr) = arr.as_array_mut() {
                if let Some(i) = edit_i
                    && i < arr.len()
                {
                    arr[i] = built;
                } else {
                    arr.push(built);
                }
            }
        }
    });
    draft.close();
    haptic(Haptic::Selection);
}
