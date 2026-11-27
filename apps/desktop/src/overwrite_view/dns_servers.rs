//! DNS 上游服务器列表行、草稿状态与实时连通性探测辅助。

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lanpath_client::dns_probe::{DnsProbeInput, probe_dns_server};
use lanpath_client::singbox_overwrite::{SingboxSliceKind, dns_protocol_label};
use nsh_base::theme;
use nsh_core::prelude::*;
use serde_json::{Map, Value, json};

use super::forms::mutate_section;
use super::state::OverwriteState;
use crate::ui::button::{ButtonSize, ButtonVariant, button};
use crate::ui::{BadgeVariant, badge};

const PROBE_POLL: Duration = Duration::from_millis(80);

/// 单个 DNS 上游的实时连通性探测状态。
#[derive(Clone, PartialEq, Eq)]
pub(super) enum ProbeState {
    Probing,
    Ok(u64),
    Err(String),
}

#[derive(Clone, Copy)]
pub(super) struct DnsEditorDraft {
    pub(super) open: Signal<bool>,
    pub(super) editing_index: Signal<Option<usize>>,
    pub(super) tag: Signal<String>,
    pub(super) server_type: Signal<String>,
    pub(super) server: Signal<String>,
    pub(super) port: Signal<String>,
    pub(super) detour: Signal<String>,
}

impl DnsEditorDraft {
    pub(super) fn new() -> Self {
        Self {
            open: signal(false),
            editing_index: signal(None),
            tag: signal(String::new()),
            server_type: signal("https".to_owned()),
            server: signal(String::new()),
            port: signal("443".to_owned()),
            detour: signal(String::new()),
        }
    }

    pub(super) fn open_add(self) {
        self.clear();
        self.open.set(true);
    }

    pub(super) fn open_edit(self, index: usize, value: &Value) {
        let kind = value
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("https")
            .to_owned();
        let default_port = default_port_for(&kind);
        let port = value
            .get("server_port")
            .and_then(Value::as_u64)
            .map(|p| p.to_string())
            .unwrap_or_else(|| default_port.map(|p| p.to_string()).unwrap_or_default());
        self.editing_index.set(Some(index));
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

    pub(super) fn close(self) {
        self.clear();
        self.open.set(false);
    }

    pub(super) fn clear(self) {
        self.editing_index.set(None);
        self.tag.set(String::new());
        self.server_type.set("https".to_owned());
        self.server.set(String::new());
        self.port.set("443".to_owned());
        self.detour.set(String::new());
    }

    pub(super) fn build_server_value(self) -> Option<Value> {
        let tag = self.tag.get().trim().to_owned();
        let kind = self.server_type.get().trim().to_owned();
        let server = self.server.get().trim().to_owned();
        if tag.is_empty() || (kind != "local" && server.is_empty()) {
            return None;
        }
        let mut obj = Map::new();
        obj.insert("tag".into(), Value::String(tag));
        obj.insert("type".into(), Value::String(kind.clone()));
        if !server.is_empty() {
            obj.insert("server".into(), Value::String(server));
        }
        let port = self
            .port
            .get()
            .trim()
            .parse::<u16>()
            .ok()
            .or_else(|| default_port_for(&kind));
        if let Some(port) = port {
            obj.insert("server_port".into(), json!(port));
        }
        let detour = self.detour.get().trim().to_owned();
        if !detour.is_empty() {
            obj.insert("detour".into(), Value::String(detour));
        }
        Some(Value::Object(obj))
    }
}

pub(super) fn default_port_for(kind: &str) -> Option<u16> {
    match kind {
        "https" | "h3" => Some(443),
        "udp" => Some(53),
        "tls" | "quic" => Some(853),
        _ => None,
    }
}

pub(super) fn probe_input_from_server(value: &Value) -> Option<(String, DnsProbeInput)> {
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

pub(super) fn spawn_probe(
    owner: Owner,
    tasks: Stored<Vec<Spawned<()>>>,
    probes: Signal<HashMap<String, ProbeState>>,
    key: String,
    input: DnsProbeInput,
) {
    probes.update(|map| {
        map.insert(key.clone(), ProbeState::Probing);
    });
    let shared: Arc<Mutex<Option<Result<u64, String>>>> = Arc::new(Mutex::new(None));
    let worker_slot = shared.clone();
    owner.run(move || {
        tasks.with(|list| {
            list.push(spawn(async move {
                let _worker = background(async move {
                    let res = probe_dns_server(&input).await;
                    if let Ok(mut guard) = worker_slot.lock() {
                        *guard = Some(res);
                    }
                });
                loop {
                    let done = shared.lock().ok().and_then(|mut g| g.take());
                    if let Some(outcome) = done {
                        probes.update(|map| {
                            map.insert(
                                key.clone(),
                                match outcome {
                                    Ok(ms) => ProbeState::Ok(ms),
                                    Err(err) => ProbeState::Err(err),
                                },
                            );
                        });
                        break;
                    }
                    tokio::time::sleep(PROBE_POLL).await;
                }
            }));
        });
    });
}

pub(super) struct DnsServerRowCtx {
    pub(super) state: OverwriteState,
    pub(super) draft: DnsEditorDraft,
    pub(super) owner: Owner,
    pub(super) tasks: Stored<Vec<Spawned<()>>>,
    pub(super) probes: Signal<HashMap<String, ProbeState>>,
    pub(super) final_memo: Memo<String>,
    pub(super) resolver_tag: String,
    pub(super) total_servers: usize,
    pub(super) item: ReadSignal<Value>,
    pub(super) index: ReadSignal<usize>,
}

pub(super) fn dns_server_row(ctx: DnsServerRowCtx) -> impl IntoElement {
    let DnsServerRowCtx {
        state,
        draft,
        owner,
        tasks,
        probes,
        final_memo,
        resolver_tag,
        total_servers,
        item,
        index,
    } = ctx;
    let obj = item.get_untracked();
    let tag = obj
        .get("tag")
        .and_then(Value::as_str)
        .unwrap_or("—")
        .to_owned();
    let kind = obj
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_owned();
    let proto = dns_protocol_label(&kind).to_owned();
    let server = obj
        .get("server")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let port = obj.get("server_port").and_then(Value::as_u64);
    let detour = obj
        .get("detour")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();

    let probe_key = format!("srv:{tag}");
    let probe_key_check = probe_key.clone();
    let probe_key_badge = probe_key;
    let probe_obj = obj.clone();
    let edit_obj = obj;
    let tag_id = tag.clone();
    let tag_edit_id = tag.clone();
    let tag_final_chk = tag.clone();
    let is_resolver = !resolver_tag.is_empty() && resolver_tag == tag;

    let address_line = match (server.is_empty(), port, detour.is_empty()) {
        (true, _, true) => kind,
        (true, _, false) => format!("{kind} · detour: {detour}"),
        (false, Some(p), true) => format!("{server}:{p}"),
        (false, None, true) => server,
        (false, Some(p), false) => format!("{server}:{p} · detour: {detour}"),
        (false, None, false) => format!("{server} · detour: {detour}"),
    };

    view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .px_3()
        .py_2()
        .rounded(move || theme().radius)
        .bg(move || theme().muted.opacity(0.35))
        .border(px(1.0))
        .border_color(move || theme().border)
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_col()
                .gap(px(3.0))
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(badge(BadgeVariant::Outline, move || proto.clone()))
                        .child(
                            text(move || tag.clone())
                                .text_size(px(13.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().foreground),
                        )
                        .child(when(
                            move || final_memo.get() == tag_final_chk,
                            || badge(BadgeVariant::Default, || t!("overwrite.dns.role_final")),
                        ))
                        .child(when(
                            move || is_resolver,
                            || badge(BadgeVariant::Outline, || t!("overwrite.dns.role_resolver")),
                        ))
                        .child(when(
                            move || probes.with(|m| m.contains_key(&probe_key_check)),
                            move || probe_badge(probes, probe_key_badge.clone()),
                        )),
                )
                .child(
                    text(move || address_line.clone())
                        .text_size(px(11.5))
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .child(
                    button(ButtonVariant::Ghost)
                        .test_id(format!("overwrite-dns-probe-{tag_id}"))
                        .size(ButtonSize::Sm)
                        .label(|| t!("overwrite.dns.probe"))
                        .on_press(move || {
                            if let Some((key, input)) = probe_input_from_server(&probe_obj) {
                                spawn_probe(owner, tasks, probes, key, input);
                            }
                        }),
                )
                .child(
                    button(ButtonVariant::Ghost)
                        .test_id(format!("overwrite-dns-edit-{tag_edit_id}"))
                        .size(ButtonSize::Sm)
                        .label(|| t!("rulesets.edit"))
                        .on_press(move || draft.open_edit(index.get(), &edit_obj)),
                )
                .child(
                    button(ButtonVariant::Ghost)
                        .size(ButtonSize::Sm)
                        .disabled(move || total_servers <= 1)
                        .label(|| t!("rules.delete"))
                        .on_press(move || {
                            mutate_section(&state, SingboxSliceKind::Dns, |s| {
                                let idx = index.get();
                                if let Some(arr) =
                                    s.get_mut("servers").and_then(Value::as_array_mut)
                                    && arr.len() > 1
                                    && idx < arr.len()
                                {
                                    arr.remove(idx);
                                }
                            });
                        }),
                ),
        )
}

pub(super) fn probe_badge(probes: Signal<HashMap<String, ProbeState>>, key: String) -> AnyElement {
    let state = computed(move || probes.with(|m| m.get(&key).cloned()));
    view()
        .px_2()
        .py(px(2.0))
        .rounded(move || theme().number("radius-sm").map(px).unwrap_or(px(4.0)))
        .bg(move || match state.get() {
            Some(ProbeState::Ok(_)) => theme()
                .color("success-surface")
                .unwrap_or(theme().secondary),
            Some(ProbeState::Probing) | None => theme().secondary,
            Some(ProbeState::Err(_)) => theme().destructive.opacity(0.14),
        })
        .child(
            text(move || match state.get() {
                Some(ProbeState::Probing) => t!("overwrite.dns.probing"),
                Some(ProbeState::Ok(ms)) => format!("{ms} ms"),
                Some(ProbeState::Err(err)) => err,
                None => String::new(),
            })
            .text_size(px(11.5))
            .text_color(move || match state.get() {
                Some(ProbeState::Ok(_)) => theme().color("success").unwrap_or(theme().primary),
                Some(ProbeState::Probing) | None => theme().muted_foreground,
                Some(ProbeState::Err(_)) => theme().destructive,
            }),
        )
        .into_element()
}
