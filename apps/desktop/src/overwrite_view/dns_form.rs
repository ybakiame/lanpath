//! `dns.json` 切片可视化工作台：可读 IP 策略、结构化上游列表、按需推荐预设与规则集分流。

use std::collections::HashMap;

use lanpath_client::singbox_overwrite::SingboxSliceKind;
use nsh_base::{SelectItem, theme};
use nsh_core::prelude::*;
use serde_json::Value;

use super::dns_presets_panel::recommended_dns_dialog;
use super::dns_rules::dns_ruleset_rules_section;
use super::dns_server_dialog::dns_server_dialog;
use super::dns_servers::{
    DnsEditorDraft, DnsServerRowCtx, ProbeState, dns_server_row, probe_input_from_server,
    spawn_probe,
};
use super::forms::{mutate_section, parse_active_json, read_bool, read_str, toggle_row};
use super::state::OverwriteState;
use crate::rulesets::RuleSetsService;
use crate::ui::button::{ButtonSize, ButtonVariant, button};
use crate::ui::icon::{Icon, Tone, icon_sized};
use crate::ui::input::field;
use crate::ui::layout::section_title;
use crate::ui::select::select;
use crate::ui::{BadgeVariant, badge};

fn dns_strategy_label(strategy: &str) -> String {
    match strategy {
        "prefer_ipv4" => t!("overwrite.dns.strategy_prefer_ipv4"),
        "prefer_ipv6" => t!("overwrite.dns.strategy_prefer_ipv6"),
        "ipv4_only" => t!("overwrite.dns.strategy_ipv4_only"),
        "ipv6_only" => t!("overwrite.dns.strategy_ipv6_only"),
        other => other.to_owned(),
    }
}

pub(super) fn dns_form(state: OverwriteState) -> impl IntoElement {
    let owner = Owner::current();
    let probes = signal(HashMap::<String, ProbeState>::new());
    let probe_tasks = stored(Vec::<Spawned<()>>::new());
    let draft = DnsEditorDraft::new();
    let presets_open = signal(false);
    let rs_snapshot = RuleSetsService::open()
        .ok()
        .and_then(|s| s.list_snapshot().ok())
        .unwrap_or_default();

    let route_idx = SingboxSliceKind::ALL
        .iter()
        .position(|k| *k == SingboxSliceKind::Route)
        .unwrap_or(0);
    let resolver_tag = state
        .drafts
        .with_untracked(|d| d.get(route_idx).cloned())
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .and_then(|v| {
            v.pointer("/route/default_domain_resolver/server")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_default();

    let strategies = ["prefer_ipv4", "prefer_ipv6", "ipv4_only", "ipv6_only"];
    let strat_read = state.clone();
    let strat_write = state.clone();
    let final_read = state.clone();
    let final_write = state.clone();
    let rev_read = state.clone();
    let rev_write = state.clone();
    let ind_read = state.clone();
    let ind_write = state.clone();
    let servers_state = state.clone();
    let probe_all_state = state.clone();
    let row_state = state.clone();
    let save_draft_state = state.clone();
    let presets_state = state.clone();
    let dns_rules_state = state;

    let strat_memo = computed(move || read_str(&strat_read, "/dns/strategy", "prefer_ipv4"));
    let final_memo = computed(move || read_str(&final_read, "/dns/final", "proxy"));
    let servers_memo = computed(move || {
        parse_active_json(&servers_state)
            .and_then(|v| v.pointer("/dns/servers").and_then(Value::as_array).cloned())
            .unwrap_or_default()
    });
    let server_tags_memo = computed(move || {
        let mut tags = Vec::new();
        for srv in servers_memo.get() {
            if let Some(tag) = srv.get("tag").and_then(Value::as_str).map(str::trim)
                && !tag.is_empty()
                && !tags.iter().any(|existing: &String| existing == tag)
            {
                tags.push(tag.to_owned());
            }
        }
        if tags.is_empty() {
            tags.push("local".into());
            tags.push("proxy".into());
        }
        tags
    });
    let final_options_memo = computed(move || {
        let mut tags = server_tags_memo.get();
        let cur = final_memo.get();
        if !cur.is_empty() && !tags.iter().any(|existing| existing == &cur) {
            tags.push(cur);
        }
        vec![tags]
    });

    view()
        .flex_col()
        .gap_4()
        .child(
            view()
                .flex_col()
                .gap_1()
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_start()
                        .gap_4()
                        .child(
                            field()
                                .label(|| t!("overwrite.dns.strategy"))
                                .control(select(
                                    strategies
                                        .iter()
                                        .map(|s| SelectItem::new(*s, dns_strategy_label(s)))
                                        .collect(),
                                    move || Some(strat_memo.get().into()),
                                    move |v| {
                                        if let Some(strategy) = v {
                                            mutate_section(
                                                &strat_write,
                                                SingboxSliceKind::Dns,
                                                |s| {
                                                    if let Some(obj) = s.as_object_mut() {
                                                        obj.insert(
                                                            "strategy".into(),
                                                            Value::String(strategy.to_string()),
                                                        );
                                                    }
                                                },
                                            );
                                        }
                                    },
                                )),
                        )
                        .child(view().w(px(200.0)).child(
                            field().label(|| t!("overwrite.dns.final")).control(
                                view().test_id("overwrite-dns-final").child(each(
                                    final_options_memo,
                                    |tags: &Vec<String>| tags.join("|"),
                                    move |tags_sig, _| {
                                        let fw = final_write.clone();
                                        let items = tags_sig
                                            .get_untracked()
                                            .into_iter()
                                            .map(|tag| SelectItem::new(tag.clone(), tag))
                                            .collect();
                                        select(
                                            items,
                                            move || Some(final_memo.get().into()),
                                            move |chosen| {
                                                if let Some(val) = chosen {
                                                    mutate_section(
                                                        &fw,
                                                        SingboxSliceKind::Dns,
                                                        |s| {
                                                            if let Some(obj) = s.as_object_mut() {
                                                                obj.insert(
                                                                    "final".into(),
                                                                    Value::String(val.to_string()),
                                                                );
                                                            }
                                                        },
                                                    );
                                                }
                                            },
                                        )
                                    },
                                )),
                            ),
                        )),
                )
                .child(
                    text(|| t!("overwrite.dns.final_hint"))
                        .text_size(px(12.0))
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_6()
                .child(toggle_row(
                    move || read_bool(&rev_read, "/dns/reverse_mapping", true),
                    || t!("overwrite.dns.reverse_mapping"),
                    "overwrite-dns-reverse",
                    move |v| {
                        mutate_section(&rev_write, SingboxSliceKind::Dns, |s| {
                            if let Some(obj) = s.as_object_mut() {
                                obj.insert("reverse_mapping".into(), Value::Bool(v));
                            }
                        });
                    },
                ))
                .child(toggle_row(
                    move || read_bool(&ind_read, "/dns/independent_cache", false),
                    || t!("overwrite.dns.independent_cache"),
                    "overwrite-dns-independent",
                    move |v| {
                        mutate_section(&ind_write, SingboxSliceKind::Dns, |s| {
                            if let Some(obj) = s.as_object_mut() {
                                obj.insert("independent_cache".into(), Value::Bool(v));
                            }
                        });
                    },
                )),
        )
        .child(
            view()
                .flex_col()
                .gap_2()
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(section_title(|| t!("overwrite.dns.servers")))
                                .child(badge(BadgeVariant::Outline, move || {
                                    servers_memo.with(Vec::len).to_string()
                                })),
                        )
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    button(ButtonVariant::Ghost)
                                        .test_id("overwrite-dns-probe-all")
                                        .size(ButtonSize::Sm)
                                        .prefix(|| {
                                            icon_sized(Icon::Activity, Tone::Muted, 13.0)
                                                .into_element()
                                        })
                                        .label(|| t!("overwrite.dns.probe_all"))
                                        .on_press(move || {
                                            let servers = parse_active_json(&probe_all_state)
                                                .and_then(|v| {
                                                    v.pointer("/dns/servers")
                                                        .and_then(Value::as_array)
                                                        .cloned()
                                                })
                                                .unwrap_or_default();
                                            for srv in servers {
                                                if let Some((key, input)) =
                                                    probe_input_from_server(&srv)
                                                {
                                                    spawn_probe(
                                                        owner,
                                                        probe_tasks,
                                                        probes,
                                                        key,
                                                        input,
                                                    );
                                                }
                                            }
                                        }),
                                )
                                .child(
                                    button(ButtonVariant::Outline)
                                        .test_id("overwrite-dns-presets-open")
                                        .size(ButtonSize::Sm)
                                        .prefix(|| icon_sized(Icon::Layers, Tone::Muted, 13.0))
                                        .label(|| t!("overwrite.dns.presets_btn"))
                                        .on_press(move || presets_open.set(true)),
                                )
                                .child(
                                    button(ButtonVariant::Primary)
                                        .test_id("overwrite-dns-add-open")
                                        .size(ButtonSize::Sm)
                                        .prefix(|| icon_sized(Icon::Plus, Tone::OnPrimary, 13.0))
                                        .label(|| t!("overwrite.dns.add_server"))
                                        .on_press(move || draft.open_add()),
                                ),
                        ),
                )
                .child(each(
                    servers_memo,
                    |s: &Value| {
                        format!(
                            "{}:{}:{}:{}:{}",
                            s.get("tag").and_then(Value::as_str).unwrap_or(""),
                            s.get("type").and_then(Value::as_str).unwrap_or(""),
                            s.get("server").and_then(Value::as_str).unwrap_or(""),
                            s.get("server_port").and_then(Value::as_u64).unwrap_or(0),
                            s.get("detour").and_then(Value::as_str).unwrap_or("")
                        )
                    },
                    move |item, index| {
                        let total_servers = servers_memo.with(Vec::len);
                        dns_server_row(DnsServerRowCtx {
                            state: row_state.clone(),
                            draft,
                            owner,
                            tasks: probe_tasks,
                            probes,
                            final_memo,
                            resolver_tag: resolver_tag.clone(),
                            total_servers,
                            item,
                            index,
                        })
                    },
                )),
        )
        .child(dns_ruleset_rules_section(
            dns_rules_state,
            rs_snapshot,
            server_tags_memo,
        ))
        .child(when(
            move || presets_open.get(),
            move || {
                recommended_dns_dialog(
                    presets_state.clone(),
                    owner,
                    probe_tasks,
                    probes,
                    presets_open,
                )
            },
        ))
        .child(when(
            move || draft.open.get(),
            move || dns_server_dialog(save_draft_state.clone(), draft),
        ))
}
