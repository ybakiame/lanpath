//! sing-box 列表型切片 GUI 表单：`route.json`（路由策略 + 规则集分流）。

use lanpath_client::singbox_overwrite::SingboxSliceKind;
use nsh_base::{SelectItem, theme};
use nsh_core::prelude::*;
use serde_json::{Value, json};

use super::forms::{mutate_section, parse_active_json, read_bool, read_str, toggle_row};
use super::state::OverwriteState;
use crate::rulesets::RuleSetsService;
use crate::rulesets_view::picker::{
    PickerIds, contains_token, extract_used_rule_sets, ruleset_picker_popover,
};
use crate::singbox_overwrite::SingboxOverwriteService;
use crate::ui::button::{ButtonSize, ButtonVariant, button};
use crate::ui::feedback::show_toast;
use crate::ui::icon::{Icon, Tone, icon_sized};
use crate::ui::input::field;
use crate::ui::layout::{AlertTone, alert_banner};
use crate::ui::select::select;

pub(super) fn route_form(state: OverwriteState) -> impl IntoElement {
    let final_read = state.clone();
    let resolver_read = state.clone();
    let final_write = state.clone();
    let resolver_write = state.clone();
    let auto_read = state.clone();
    let auto_write = state.clone();
    let rules_list_state = state.clone();
    let rules_add_state = state.clone();
    let rules_del_state = state.clone();
    let stats_state = state;

    let rs_snapshot = RuleSetsService::open()
        .ok()
        .and_then(|s| s.list_snapshot().ok())
        .unwrap_or_default();
    let rs_groups = signal(rs_snapshot.groups);
    let rs_items = signal(rs_snapshot.items);
    let selected_rs = signal(String::new());
    let selected_out = signal("direct".to_owned());

    let svc = SingboxOverwriteService::open().ok();
    let base_outbound_tags: Vec<String> = svc
        .as_ref()
        .map(SingboxOverwriteService::load_outbound_tags)
        .unwrap_or_default();
    let base_dns_tags: Vec<String> = svc
        .as_ref()
        .map(SingboxOverwriteService::load_dns_server_tags)
        .unwrap_or_else(|| vec!["local".into(), "proxy".into()]);

    let mut outbound_options: Vec<SelectItem> = vec![
        SelectItem::new("direct", t!("rules.direct")),
        SelectItem::new("proxy", t!("rules.proxy")),
        SelectItem::new("reject", t!("rules.reject")),
    ];
    for tag in &base_outbound_tags {
        if !matches!(tag.as_str(), "direct" | "proxy" | "reject" | "block") {
            outbound_options.push(SelectItem::new(tag.clone(), tag.clone()));
        }
    }

    let final_memo = computed(move || read_str(&final_read, "/route/final", "final"));
    let resolver_memo =
        computed(move || read_str(&resolver_read, "/route/default_domain_resolver/server", ""));

    let final_tags_source = base_outbound_tags;
    let final_options_memo = computed(move || {
        let mut tags = vec!["final".to_owned(), "proxy".to_owned(), "direct".to_owned()];
        for tag in &final_tags_source {
            if !matches!(tag.as_str(), "reject" | "block")
                && !tags.iter().any(|existing| existing == tag)
            {
                tags.push(tag.clone());
            }
        }
        let current = final_memo.get();
        if !current.is_empty() && !tags.iter().any(|existing| existing == &current) {
            tags.push(current);
        }
        vec![tags]
    });

    let resolver_options_memo = computed(move || {
        let mut tags = vec![String::new()];
        for tag in &base_dns_tags {
            if !tags.iter().any(|existing| existing == tag) {
                tags.push(tag.clone());
            }
        }
        let current = resolver_memo.get();
        if !current.is_empty() && !tags.iter().any(|existing| existing == &current) {
            tags.push(current);
        }
        vec![tags]
    });

    let route_rules_memo = computed(move || {
        parse_active_json(&rules_list_state)
            .and_then(|v| v.pointer("/route/rules").and_then(Value::as_array).cloned())
            .unwrap_or_default()
    });
    let used_rs_memo = computed(move || extract_used_rule_sets(&route_rules_memo.get()));

    view()
        .flex_col()
        .gap_4()
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_start()
                .gap_4()
                .child(view().w(px(220.0)).child(
                    field().label(|| t!("overwrite.route.final")).control(
                        view().test_id("overwrite-route-final").child(each(
                            final_options_memo,
                            |tags: &Vec<String>| tags.join("|"),
                            move |tags_sig, _| {
                                let fw = final_write.clone();
                                let items = tags_sig
                                    .get_untracked()
                                    .into_iter()
                                    .map(|tag| {
                                        let label = match tag.as_str() {
                                            "direct" => format!("direct ({})", t!("rules.direct")),
                                            "proxy" => format!("proxy ({})", t!("rules.proxy")),
                                            _ => tag.clone(),
                                        };
                                        SelectItem::new(tag, label)
                                    })
                                    .collect();
                                select(
                                    items,
                                    move || Some(final_memo.get().into()),
                                    move |chosen| {
                                        if let Some(val) = chosen {
                                            mutate_section(&fw, SingboxSliceKind::Route, |s| {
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
                ))
                .child(view().w(px(240.0)).child(
                    field().label(|| t!("overwrite.route.resolver")).control(
                        view().test_id("overwrite-route-resolver").child(each(
                            resolver_options_memo,
                            |tags: &Vec<String>| tags.join("|"),
                            move |tags_sig, _| {
                                let rw = resolver_write.clone();
                                let items = tags_sig
                                    .get_untracked()
                                    .into_iter()
                                    .map(|tag| {
                                        let label = if tag.is_empty() {
                                            t!("overwrite.route.resolver_unset")
                                        } else {
                                            tag.clone()
                                        };
                                        SelectItem::new(tag, label)
                                    })
                                    .collect();
                                select(
                                    items,
                                    move || Some(resolver_memo.get().into()),
                                    move |chosen| {
                                        if let Some(val) = chosen {
                                            let s_val = val.to_string();
                                            mutate_section(&rw, SingboxSliceKind::Route, |s| {
                                                if let Some(obj) = s.as_object_mut() {
                                                    if s_val.trim().is_empty() {
                                                        obj.remove("default_domain_resolver");
                                                    } else {
                                                        obj.insert(
                                                            "default_domain_resolver".into(),
                                                            json!({ "server": s_val }),
                                                        );
                                                    }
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
        .child(toggle_row(
            move || read_bool(&auto_read, "/route/auto_detect_interface", true),
            || t!("overwrite.route.auto_detect"),
            "overwrite-route-auto-detect",
            move |v| {
                mutate_section(&auto_write, SingboxSliceKind::Route, |s| {
                    if let Some(obj) = s.as_object_mut() {
                        obj.insert("auto_detect_interface".into(), Value::Bool(v));
                    }
                });
            },
        ))
        .child(
            view()
                .flex_col()
                .gap_2()
                .child(
                    text(|| t!("overwrite.route.rulesets_title"))
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM),
                )
                .child(each(
                    route_rules_memo,
                    |r: &Value| r.to_string(),
                    move |rule, idx| {
                        let r = rule.get_untracked();
                        let st = rules_del_state.clone();
                        let summary = format_route_rule_summary(&r);
                        view()
                            .flex_row()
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
                                text(summary)
                                    .text_size(px(12.5))
                                    .text_color(move || theme().foreground),
                            )
                            .child(
                                button(ButtonVariant::Ghost)
                                    .size(ButtonSize::Sm)
                                    .label(|| t!("rules.delete"))
                                    .on_press(move || {
                                        mutate_section(&st, SingboxSliceKind::Route, |s| {
                                            let i = idx.get();
                                            if let Some(arr) =
                                                s.get_mut("rules").and_then(Value::as_array_mut)
                                                && i < arr.len()
                                            {
                                                arr.remove(i);
                                            }
                                        });
                                    }),
                            )
                    },
                ))
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(220.0))
                                .child(ruleset_picker_popover(
                                    PickerIds {
                                        trigger: "overwrite-route-picker-trigger",
                                        root: "overwrite-route-picker",
                                        tabs: "overwrite-route-picker-tabs",
                                        tab_single: "overwrite-route-picker-tab-single",
                                        tab_group: "overwrite-route-picker-tab-group",
                                        search: "overwrite-route-picker-search",
                                        pick_prefix: "overwrite-route",
                                    },
                                    rs_groups,
                                    rs_items,
                                    used_rs_memo,
                                    selected_rs,
                                    true,
                                    move |tok| selected_rs.set(tok),
                                )),
                        )
                        .child(select(
                            outbound_options,
                            move || Some(selected_out.get().into()),
                            move |v| {
                                if let Some(v) = v {
                                    selected_out.set(v.to_string());
                                }
                            },
                        ))
                        .child(
                            button(ButtonVariant::Outline)
                                .test_id("overwrite-route-rule-add")
                                .size(ButtonSize::Md)
                                .prefix(|| icon_sized(Icon::Plus, Tone::Muted, 14.0))
                                .label(|| t!("overwrite.route.add_rule"))
                                .on_press(move || {
                                    let target = selected_rs.get().trim().to_owned();
                                    if target.is_empty() {
                                        return;
                                    }
                                    if contains_token(&used_rs_memo.get_untracked(), &target) {
                                        show_toast(t!(
                                            "rulesets.picker.already_configured",
                                            target = target
                                        ));
                                        return;
                                    }
                                    let out = selected_out.get();
                                    let entry = if out == "reject" {
                                        json!({ "rule_set": target, "action": "reject" })
                                    } else {
                                        json!({ "rule_set": target, "outbound": out })
                                    };
                                    mutate_section(
                                        &rules_add_state,
                                        SingboxSliceKind::Route,
                                        |s| {
                                            if let Some(obj) = s.as_object_mut() {
                                                let arr = obj
                                                    .entry("rules")
                                                    .or_insert_with(|| Value::Array(Vec::new()));
                                                if let Some(arr) = arr.as_array_mut() {
                                                    arr.push(entry);
                                                }
                                            }
                                        },
                                    );
                                    selected_rs.set(String::new());
                                }),
                        ),
                ),
        )
        .child(alert_banner(
            AlertTone::Info,
            text(move || {
                let rules_len = parse_active_json(&stats_state)
                    .and_then(|v| {
                        v.pointer("/route/rules")
                            .and_then(Value::as_array)
                            .map(Vec::len)
                    })
                    .unwrap_or(0);
                let sets_len = parse_active_json(&stats_state)
                    .and_then(|v| {
                        v.pointer("/route/rule_set")
                            .and_then(Value::as_array)
                            .map(Vec::len)
                    })
                    .unwrap_or(0);
                t!(
                    "overwrite.route.summary",
                    rules = rules_len,
                    rule_sets = sets_len
                )
            })
            .text_size(px(12.5))
            .text_color(move || theme().foreground),
        ))
}

fn format_route_rule_summary(rule: &Value) -> String {
    let target = rule
        .get("rule_set")
        .map(|v| match v {
            Value::String(s) => format!("rule_set: {s}"),
            Value::Array(arr) => format!(
                "rule_set: {}",
                arr.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            _ => v.to_string(),
        })
        .unwrap_or_else(|| rule.to_string());
    let dest = rule
        .get("outbound")
        .and_then(Value::as_str)
        .or_else(|| rule.get("action").and_then(Value::as_str))
        .unwrap_or("—");
    format!("{target}  →  {dest}")
}
