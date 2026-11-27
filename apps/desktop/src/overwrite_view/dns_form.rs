//! `dns.json` 切片可视化工作台：基础策略、可编辑上游列表、国内外推荐 DNS 与规则集分流。

use std::collections::HashMap;

use lanpath_client::singbox_overwrite::SingboxSliceKind;
use nsh_base::SelectItem;
use nsh_core::prelude::*;
use serde_json::Value;

use super::dns_presets_panel::recommended_dns_panel;
use super::dns_rules::dns_ruleset_rules_section;
use super::dns_servers::{
    DnsEditorDraft, ProbeState, dns_server_editor, dns_server_row, probe_input_from_server,
    spawn_probe,
};
use super::forms::{mutate_section, parse_active_json, read_bool, read_str, toggle_row};
use super::state::OverwriteState;
use crate::rulesets::RuleSetsService;
use crate::ui::button::{ButtonSize, ButtonVariant, button};
use crate::ui::icon::{Icon, Tone, icon_sized};
use crate::ui::input::field;
use crate::ui::select::select;

pub(super) fn dns_form(state: OverwriteState) -> impl IntoElement {
    let owner = Owner::current();
    let probes = signal(HashMap::<String, ProbeState>::new());
    let probe_tasks = stored(Vec::<Spawned<()>>::new());
    let draft = DnsEditorDraft::new();
    let rs_snapshot = RuleSetsService::open()
        .ok()
        .and_then(|s| s.list_snapshot().ok())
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
        .gap_5()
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
                            strategies.iter().map(|s| SelectItem::new(*s, *s)).collect(),
                            move || Some(strat_memo.get().into()),
                            move |v| {
                                if let Some(strategy) = v {
                                    mutate_section(&strat_write, SingboxSliceKind::Dns, |s| {
                                        if let Some(obj) = s.as_object_mut() {
                                            obj.insert(
                                                "strategy".into(),
                                                Value::String(strategy.to_string()),
                                            );
                                        }
                                    });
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
                                            mutate_section(&fw, SingboxSliceKind::Dns, |s| {
                                                if let Some(obj) = s.as_object_mut() {
                                                    obj.insert(
                                                        "final".into(),
                                                        Value::String(val.to_string()),
                                                    );
                                                }
                                            });
                                        }
                                    },
                                )
                            },
                        )),
                    ),
                )),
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
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            text(|| t!("overwrite.dns.servers"))
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM),
                        )
                        .child(
                            button(ButtonVariant::Secondary)
                                .test_id("overwrite-dns-probe-all")
                                .size(ButtonSize::Sm)
                                .prefix(|| {
                                    icon_sized(Icon::Activity, Tone::Foreground, 13.0)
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
                                        if let Some((key, input)) = probe_input_from_server(&srv) {
                                            spawn_probe(owner, probe_tasks, probes, key, input);
                                        }
                                    }
                                }),
                        ),
                )
                .child(each(
                    servers_memo,
                    |s: &Value| {
                        format!(
                            "{}:{}:{}:{}",
                            s.get("tag").and_then(Value::as_str).unwrap_or(""),
                            s.get("type").and_then(Value::as_str).unwrap_or(""),
                            s.get("server").and_then(Value::as_str).unwrap_or(""),
                            s.get("detour").and_then(Value::as_str).unwrap_or("")
                        )
                    },
                    move |item, index| {
                        dns_server_row(
                            row_state.clone(),
                            draft,
                            owner,
                            probe_tasks,
                            probes,
                            item,
                            index,
                        )
                    },
                ))
                .child(dns_server_editor(save_draft_state, draft)),
        )
        .child(recommended_dns_panel(
            presets_state,
            draft,
            owner,
            probe_tasks,
            probes,
        ))
        .child(dns_ruleset_rules_section(
            dns_rules_state,
            rs_snapshot,
            server_tags_memo,
        ))
}
