//! sing-box 切片可视化表单：`log.json`、`route.json` 与 `experimental.json`（对齐桌面端）。

use lanpath_client::singbox_overwrite::SingboxSliceKind;
use nsh_base::theme;
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::app_state::MobileState;
use crate::overwrite_route_rules::route_rules_card;
use crate::overwrite_view::{
    OverwriteUiState, load_dns_server_tags, load_route_final_tags, mutate_section,
    parse_active_json, read_bool, read_str, toggle_row,
};
use crate::ui::{card, live_text_field, segment_chip};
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
                    view()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            text(|| t!("more.overwrite.route_final"))
                                .text_size(px(13.5))
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            text(|| t!("more.overwrite.route_final_hint"))
                                .text_size(px(12.0))
                                .text_color(move || theme().muted_foreground),
                        ),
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
                    view()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            text(|| t!("more.overwrite.route_resolver"))
                                .text_size(px(13.5))
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            text(|| t!("more.overwrite.route_resolver_hint"))
                                .text_size(px(12.0))
                                .text_color(move || theme().muted_foreground),
                        ),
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
