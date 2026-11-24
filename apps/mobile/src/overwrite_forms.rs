//! sing-box 切片可视化表单：`log.json`、`route.json` 与 `experimental.json`（对齐桌面端）。

use lanpath_client::singbox_overwrite::SingboxSliceKind;
use nsh_base::theme;
use nsh_core::prelude::*;
use serde_json::{Map, Value, json};

use crate::app_state::MobileState;
use crate::overwrite_view::{
    OverwriteUiState, load_dns_server_tags, load_outbound_tags, load_route_final_tags,
    mutate_section, parse_active_json, read_bool, read_str, toggle_row,
};
use crate::ruleset_picker::{contains_token, extract_used_rule_sets, ruleset_picker_field};
use crate::ui::{card, danger_button, live_text_field, primary_button, segment_chip, show_toast};
use crate::ui_overlays::mobile_select;

pub fn log_form(ui: OverwriteUiState) -> AnyElement {
    let output_sig = signal(read_str(ui, "/log/output", ""));
    effect(move || {
        if ui.selected.get() == SingboxSliceKind::Log {
            let cur = read_str(ui, "/log/output", "");
            if output_sig.get_untracked() != cur {
                output_sig.set(cur);
            }
        }
    });
    let levels = ["trace", "debug", "info", "warn", "error"];

    card()
        .test_id("mobile-overwrite-log-form")
        .child(
            text(|| t!("more.overwrite.log_level"))
                .text_size(px(13.5))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .children(levels.into_iter().map(move |lvl| {
                    segment_chip(
                        "mobile-overwrite-log-level",
                        move || read_str(ui, "/log/level", "info") == lvl,
                        move || lvl.to_owned(),
                        move || {
                            mutate_section(ui, SingboxSliceKind::Log, |s| {
                                if let Some(obj) = s.as_object_mut() {
                                    obj.insert("level".into(), Value::String(lvl.to_owned()));
                                }
                            });
                            haptic(Haptic::Selection);
                        },
                    )
                })),
        )
        .child(
            text(|| t!("more.overwrite.log_output"))
                .text_size(px(13.5))
                .text_color(move || theme().muted_foreground),
        )
        .child(live_text_field(
            "mobile-overwrite-log-output",
            output_sig,
            || "logs/sing-box.log".into(),
            move |val| {
                mutate_section(ui, SingboxSliceKind::Log, |s| {
                    if let Some(obj) = s.as_object_mut() {
                        if val.trim().is_empty() {
                            obj.remove("output");
                        } else {
                            obj.insert("output".into(), Value::String(val));
                        }
                    }
                });
            },
        ))
        .child(toggle_row(
            "mobile-overwrite-log-ts",
            || t!("more.overwrite.log_timestamp"),
            move || read_bool(ui, "/log/timestamp", true),
            move |v| {
                mutate_section(ui, SingboxSliceKind::Log, |s| {
                    if let Some(obj) = s.as_object_mut() {
                        obj.insert("timestamp".into(), Value::Bool(v));
                    }
                });
            },
        ))
        .child(toggle_row(
            "mobile-overwrite-log-disabled",
            || t!("more.overwrite.log_disabled"),
            move || read_bool(ui, "/log/disabled", false),
            move |v| {
                mutate_section(ui, SingboxSliceKind::Log, |s| {
                    if let Some(obj) = s.as_object_mut() {
                        if v {
                            obj.insert("disabled".into(), Value::Bool(true));
                        } else {
                            obj.remove("disabled");
                        }
                    }
                });
            },
        ))
        .into_element()
}

pub fn route_form(app: MobileState, ui: OverwriteUiState) -> AnyElement {
    let data_dir = app.data_dir();
    let final_dir = data_dir.clone();
    let resolver_dir = data_dir.clone();
    let draft_rs = signal(String::new());
    let draft_out = signal("direct".to_owned());

    let route_rules = move || {
        parse_active_json(ui)
            .and_then(|v| v.pointer("/route/rules").and_then(Value::as_array).cloned())
            .unwrap_or_default()
    };

    view()
        .flex_col()
        .gap_3()
        .child(
            card()
                .test_id("mobile-overwrite-route-form")
                .child(
                    text(|| t!("more.overwrite.route_final"))
                        .text_size(px(13.5))
                        .text_color(move || theme().muted_foreground),
                )
                .child(mobile_select(
                    "mobile-overwrite-route-final",
                    || t!("more.overwrite.route_final"),
                    || "final".into(),
                    move || {
                        let mut tags = load_route_final_tags(&final_dir);
                        let current = read_str(ui, "/route/final", "final");
                        if !current.is_empty() && !tags.iter().any(|t| t == &current) {
                            tags.push(current);
                        }
                        tags.into_iter()
                            .map(|tag| {
                                let label = match tag.as_str() {
                                    "direct" => {
                                        format!("direct ({})", t!("more.rules.action_direct"))
                                    }
                                    "proxy" => format!("proxy ({})", t!("more.rules.action_proxy")),
                                    _ => tag.clone(),
                                };
                                (tag, label)
                            })
                            .collect()
                    },
                    move || read_str(ui, "/route/final", "final"),
                    move |val| {
                        mutate_section(ui, SingboxSliceKind::Route, |s| {
                            if let Some(obj) = s.as_object_mut() {
                                obj.insert("final".into(), Value::String(val));
                            }
                        });
                    },
                ))
                .child(
                    text(|| t!("more.overwrite.route_resolver"))
                        .text_size(px(13.5))
                        .text_color(move || theme().muted_foreground),
                )
                .child(mobile_select(
                    "mobile-overwrite-route-resolver",
                    || t!("more.overwrite.route_resolver"),
                    || t!("more.overwrite.route_resolver_unset"),
                    move || {
                        let mut opts =
                            vec![(String::new(), t!("more.overwrite.route_resolver_unset"))];
                        let mut tags = load_dns_server_tags(&resolver_dir);
                        let current = read_str(ui, "/route/default_domain_resolver/server", "");
                        if !current.is_empty() && !tags.iter().any(|t| t == &current) {
                            tags.push(current);
                        }
                        opts.extend(tags.into_iter().map(|tag| (tag.clone(), tag)));
                        opts
                    },
                    move || read_str(ui, "/route/default_domain_resolver/server", ""),
                    move |val| {
                        mutate_section(ui, SingboxSliceKind::Route, |s| {
                            if let Some(obj) = s.as_object_mut() {
                                if val.trim().is_empty() {
                                    obj.remove("default_domain_resolver");
                                } else {
                                    obj.insert(
                                        "default_domain_resolver".into(),
                                        json!({ "server": val }),
                                    );
                                }
                            }
                        });
                    },
                ))
                .child(toggle_row(
                    "mobile-overwrite-route-auto",
                    || t!("more.overwrite.route_auto_detect"),
                    move || read_bool(ui, "/route/auto_detect_interface", true),
                    move |v| {
                        mutate_section(ui, SingboxSliceKind::Route, |s| {
                            if let Some(obj) = s.as_object_mut() {
                                obj.insert("auto_detect_interface".into(), Value::Bool(v));
                            }
                        });
                    },
                )),
        )
        .child(route_rules_card(
            ui,
            data_dir,
            route_rules,
            draft_rs,
            draft_out,
        ))
        .into_element()
}

fn route_rules_card(
    ui: OverwriteUiState,
    data_dir: std::path::PathBuf,
    route_rules: impl Fn() -> Vec<Value> + Copy + 'static,
    draft_rs: Signal<String>,
    draft_out: Signal<String>,
) -> impl IntoElement {
    let out_dir = data_dir.clone();
    card()
        .child(
            text(|| t!("more.overwrite.route_rules_title"))
                .text_size(px(15.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(each(
            route_rules,
            |r: &Value| r.to_string(),
            move |rule_sig, idx| {
                let summary = format_route_rule_summary(&rule_sig.get_untracked());
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .p_2()
                    .rounded(px(10.0))
                    .bg(move || theme().background)
                    .border(px(1.0))
                    .border_color(move || theme().border)
                    .child(
                        text(summary)
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(12.5))
                            .text_color(move || theme().foreground),
                    )
                    .child(danger_button(
                        "mobile-overwrite-route-rule-del",
                        || t!("common.delete"),
                        || false,
                        move || {
                            mutate_section(ui, SingboxSliceKind::Route, |s| {
                                let i = idx.get();
                                if let Some(arr) = s.get_mut("rules").and_then(Value::as_array_mut)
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
        .child(ruleset_picker_field(
            "mobile-overwrite-route-picker",
            data_dir,
            draft_rs,
            move || extract_used_rule_sets(&route_rules()),
            move |tok| draft_rs.set(tok),
        ))
        .child(mobile_select(
            "mobile-overwrite-route-out-select",
            || t!("more.overwrite.route_select_outbound"),
            || t!("more.overwrite.route_select_outbound"),
            move || {
                load_outbound_tags(&out_dir)
                    .into_iter()
                    .map(|tag| {
                        let label = match tag.as_str() {
                            "direct" => format!("direct ({})", t!("more.rules.action_direct")),
                            "proxy" => format!("proxy ({})", t!("more.rules.action_proxy")),
                            "reject" => format!("reject ({})", t!("more.rules.action_reject")),
                            _ => tag.clone(),
                        };
                        (tag, label)
                    })
                    .collect()
            },
            move || draft_out.get(),
            move |val| draft_out.set(val),
        ))
        .child(primary_button(
            "mobile-overwrite-route-rule-add",
            || t!("more.overwrite.route_add_rule"),
            || false,
            move || {
                let target = draft_rs.get().trim().to_owned();
                if target.is_empty() {
                    show_toast(t!("more.rules.toast.invalid"));
                    return;
                }
                if contains_token(&extract_used_rule_sets(&route_rules()), &target) {
                    show_toast(t!(
                        "more.rulesets.picker_already_configured",
                        target = target
                    ));
                    return;
                }
                let out = draft_out.get();
                let entry = if out == "reject" {
                    json!({ "rule_set": target, "action": "reject" })
                } else {
                    json!({ "rule_set": target, "outbound": out })
                };
                mutate_section(ui, SingboxSliceKind::Route, |s| {
                    if let Some(obj) = s.as_object_mut() {
                        let arr = obj
                            .entry("rules")
                            .or_insert_with(|| Value::Array(Vec::new()));
                        if let Some(arr) = arr.as_array_mut() {
                            arr.push(entry);
                        }
                    }
                });
                draft_rs.set(String::new());
                haptic(Haptic::Selection);
            },
        ))
}

pub fn experimental_form(ui: OverwriteUiState) -> AnyElement {
    let path_sig = signal(read_str(ui, "/experimental/cache_file/path", ""));
    let id_sig = signal(read_str(ui, "/experimental/cache_file/cache_id", ""));
    effect(move || {
        if ui.selected.get() == SingboxSliceKind::Experimental {
            let p = read_str(ui, "/experimental/cache_file/path", "");
            if path_sig.get_untracked() != p {
                path_sig.set(p);
            }
            let id = read_str(ui, "/experimental/cache_file/cache_id", "");
            if id_sig.get_untracked() != id {
                id_sig.set(id);
            }
        }
    });

    card()
        .test_id("mobile-overwrite-exp-form")
        .child(
            text(|| t!("more.overwrite.exp_clash_hint"))
                .text_size(px(13.0))
                .text_color(move || theme().muted_foreground),
        )
        .child(toggle_row(
            "mobile-overwrite-exp-cache",
            || t!("more.overwrite.exp_cache_enabled"),
            move || read_bool(ui, "/experimental/cache_file/enabled", false),
            move |v| {
                mutate_cache_file(ui, |m| {
                    m.insert("enabled".into(), Value::Bool(v));
                })
            },
        ))
        .child(live_text_field(
            "mobile-overwrite-exp-path",
            path_sig,
            || "runtime/db/cache.db".into(),
            move |val| {
                mutate_cache_file(ui, |m| {
                    m.insert("path".into(), Value::String(val));
                });
            },
        ))
        .child(live_text_field(
            "mobile-overwrite-exp-id",
            id_sig,
            || "cache_id".into(),
            move |val| {
                mutate_cache_file(ui, |m| {
                    if val.trim().is_empty() {
                        m.remove("cache_id");
                    } else {
                        m.insert("cache_id".into(), Value::String(val));
                    }
                });
            },
        ))
        .child(toggle_row(
            "mobile-overwrite-exp-fakeip",
            || t!("more.overwrite.exp_store_fakeip"),
            move || read_bool(ui, "/experimental/cache_file/store_fakeip", false),
            move |v| {
                mutate_cache_file(ui, |m| {
                    m.insert("store_fakeip".into(), Value::Bool(v));
                })
            },
        ))
        .child(toggle_row(
            "mobile-overwrite-exp-rdrc",
            || t!("more.overwrite.exp_store_rdrc"),
            move || read_bool(ui, "/experimental/cache_file/store_rdrc", false),
            move |v| {
                mutate_cache_file(ui, |m| {
                    m.insert("store_rdrc".into(), Value::Bool(v));
                })
            },
        ))
        .into_element()
}

fn mutate_cache_file(ui: OverwriteUiState, f: impl FnOnce(&mut Map<String, Value>)) {
    mutate_section(ui, SingboxSliceKind::Experimental, |s| {
        if let Some(exp) = s.as_object_mut() {
            let cf = exp
                .entry("cache_file")
                .or_insert_with(|| Value::Object(Map::new()));
            if let Some(map) = cf.as_object_mut() {
                f(map);
            }
        }
    });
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
    format!("{target} → {dest}")
}
