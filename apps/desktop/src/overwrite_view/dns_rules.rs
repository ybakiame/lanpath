//! `dns.json` 规则集与模式分流列表 + 新增/编辑弹窗 + 桌面规则列表共用展示辅助。

use std::rc::Rc;

use lanpath_client::singbox_overwrite::{
    RuleMatchKind, SingboxSliceKind, parse_dns_rule_summary, resolve_ruleset_display_name,
};
use nsh_base::{SelectItem, theme};
use nsh_core::prelude::*;
use serde_json::{Value, json};

use super::forms::{mutate_section, parse_active_json, read_str};
use super::state::OverwriteState;
use crate::rulesets::RuleSetsSnapshot;
use crate::rulesets_view::picker::{
    PickerIds, contains_token, extract_used_rule_sets, ruleset_picker_popover,
};
use crate::ui::button::{ButtonSize, ButtonVariant, button};
use crate::ui::dialog::{DialogSize, form_dialog};
use crate::ui::feedback::show_toast;
use crate::ui::icon::{Icon, Tone, icon_sized};
use crate::ui::input::field;
use crate::ui::layout::section_title;
use crate::ui::select::select;
use crate::ui::{BadgeVariant, badge};

pub(super) fn rule_match_kind_label(kind: RuleMatchKind) -> String {
    match kind {
        RuleMatchKind::RuleGroup => t!("overwrite.rule_kind.group"),
        RuleMatchKind::RuleSet => t!("overwrite.rule_kind.set"),
        RuleMatchKind::ClashMode => t!("overwrite.rule_kind.mode"),
        RuleMatchKind::Protocol => t!("overwrite.rule_kind.protocol"),
        RuleMatchKind::Domain => t!("overwrite.rule_kind.domain"),
        RuleMatchKind::Ip => t!("overwrite.rule_kind.ip"),
        RuleMatchKind::Custom => t!("overwrite.rule_kind.custom"),
    }
}

pub(super) fn format_clash_mode_label(mode: &str) -> String {
    match mode {
        "direct" => t!("overwrite.mode_label.direct"),
        "global" => t!("overwrite.mode_label.global"),
        other => other.to_owned(),
    }
}

pub(super) fn route_dest_badge(target: &str) -> AnyElement {
    let variant = match target {
        "direct" => BadgeVariant::Success,
        "reject" | "block" => BadgeVariant::Warning,
        _ => BadgeVariant::Default,
    };
    let text_owned = target.to_owned();
    badge(variant, move || text_owned.clone())
}

pub(super) fn swap_slice_rule(
    state: &OverwriteState,
    kind: SingboxSliceKind,
    idx: usize,
    delta: isize,
) {
    mutate_section(state, kind, |s| {
        if let Some(arr) = s.get_mut("rules").and_then(Value::as_array_mut) {
            let next = idx as isize + delta;
            if next >= 0 && (next as usize) < arr.len() && idx < arr.len() {
                arr.swap(idx, next as usize);
            }
        }
    });
}

pub(super) struct RuleRowProps {
    pub(super) idx: ReadSignal<usize>,
    pub(super) total_len: usize,
    pub(super) kind: RuleMatchKind,
    pub(super) primary_label: String,
    pub(super) arrow_label: &'static str,
    pub(super) target_badge: AnyElement,
    pub(super) is_system_mode: bool,
    pub(super) on_edit: Option<Rc<dyn Fn()>>,
    pub(super) on_up: Rc<dyn Fn()>,
    pub(super) on_down: Rc<dyn Fn()>,
    pub(super) on_delete: Rc<dyn Fn()>,
}

pub(super) fn structured_rule_row(props: RuleRowProps) -> impl IntoElement {
    let RuleRowProps {
        idx,
        total_len,
        kind,
        primary_label,
        arrow_label,
        target_badge,
        is_system_mode,
        on_edit,
        on_up,
        on_down,
        on_delete,
    } = props;
    let can_edit = on_edit.is_some();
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
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    text(move || format!("{:02}", idx.get() + 1))
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().muted_foreground),
                )
                .child(badge(BadgeVariant::Outline, move || {
                    rule_match_kind_label(kind)
                }))
                .child(
                    text(primary_label)
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(arrow_label)
                        .text_size(px(12.0))
                        .text_color(move || theme().muted_foreground),
                )
                .child(target_badge)
                .child(when(
                    move || is_system_mode,
                    || badge(BadgeVariant::Outline, || t!("overwrite.rule_system_sync")),
                )),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .child(when(
                    move || can_edit,
                    move || {
                        let cb = on_edit.clone();
                        button(ButtonVariant::Ghost)
                            .size(ButtonSize::Sm)
                            .label(|| t!("rulesets.edit"))
                            .on_press(move || {
                                if let Some(f) = cb.as_ref() {
                                    f();
                                }
                            })
                    },
                ))
                .child(
                    button(ButtonVariant::Ghost)
                        .size(ButtonSize::Sm)
                        .disabled(move || idx.get() == 0)
                        .label(|| t!("rules.up"))
                        .on_press(move || on_up()),
                )
                .child(
                    button(ButtonVariant::Ghost)
                        .size(ButtonSize::Sm)
                        .disabled(move || idx.get() + 1 >= total_len)
                        .label(|| t!("rules.down"))
                        .on_press(move || on_down()),
                )
                .child(when(
                    move || !is_system_mode,
                    move || {
                        let on_del = on_delete.clone();
                        button(ButtonVariant::Ghost)
                            .size(ButtonSize::Sm)
                            .label(|| t!("rules.delete"))
                            .on_press(move || on_del())
                    },
                )),
        )
}

pub(super) fn dns_ruleset_rules_section(
    state: OverwriteState,
    snapshot: RuleSetsSnapshot,
    server_tags_memo: Memo<Vec<String>>,
) -> impl IntoElement {
    let rules_state = state.clone();
    let flow_state = state.clone();
    let add_state = state.clone();
    let row_state = state;

    let rules_memo = computed(move || {
        parse_active_json(&rules_state)
            .and_then(|v| v.pointer("/dns/rules").and_then(Value::as_array).cloned())
            .unwrap_or_default()
    });

    let dialog_open = signal(false);
    let editing_idx = signal(None::<usize>);
    let selected_rs = signal(String::new());
    let selected_srv = signal("local".to_owned());

    let rs_items_lookup: Vec<_> = snapshot.items.iter().map(|r| r.entry.clone()).collect();
    let rs_groups_lookup = snapshot.groups.clone();
    let rs_groups = signal(snapshot.groups);
    let rs_items = signal(snapshot.items);

    let used_other_rs_memo = computed(move || {
        let edit_i = editing_idx.get();
        let other: Vec<Value> = rules_memo
            .get()
            .into_iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != edit_i)
            .map(|(_, r)| r)
            .collect();
        extract_used_rule_sets(&other)
    });

    let srv_options_memo = computed(move || {
        let mut tags = server_tags_memo.get();
        let cur = selected_srv.get();
        if !cur.is_empty() && !tags.iter().any(|existing| existing == &cur) {
            tags.push(cur);
        }
        vec![tags]
    });

    let focus = element_ref();
    let dlg_state = add_state;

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
                        .child(section_title(|| t!("overwrite.dns.rules_title")))
                        .child(badge(BadgeVariant::Outline, move || {
                            rules_memo.with(Vec::len).to_string()
                        })),
                )
                .child(
                    button(ButtonVariant::Outline)
                        .test_id("overwrite-dns-rule-open-add")
                        .size(ButtonSize::Sm)
                        .prefix(|| icon_sized(Icon::Plus, Tone::Muted, 13.0))
                        .label(|| t!("overwrite.dns.add_rule"))
                        .on_press(move || {
                            editing_idx.set(None);
                            selected_rs.set(String::new());
                            selected_srv.set("local".to_owned());
                            dialog_open.set(true);
                        }),
                ),
        )
        .child(
            text(move || {
                let final_srv = read_str(&flow_state, "/dns/final", "proxy");
                t!("overwrite.dns.flow_hint", final_srv = final_srv)
            })
            .text_size(px(12.0))
            .text_color(move || theme().muted_foreground),
        )
        .child(when(
            move || rules_memo.with(Vec::is_empty),
            || {
                view()
                    .px_3()
                    .py_3()
                    .rounded(move || theme().radius)
                    .bg(move || theme().muted.opacity(0.25))
                    .border(px(1.0))
                    .border_color(move || theme().border.opacity(0.6))
                    .child(
                        text(|| t!("overwrite.dns.rules_empty"))
                            .text_size(px(12.5))
                            .text_color(move || theme().muted_foreground),
                    )
            },
        ))
        .child(each(
            rules_memo,
            |r: &Value| r.to_string(),
            move |rule, idx| {
                let parsed = parse_dns_rule_summary(&rule.get_untracked());
                let kind = parsed.kind;
                let primary_label = if parsed.is_system_mode {
                    format_clash_mode_label(&parsed.primary)
                } else if let Some(name) = resolve_ruleset_display_name(
                    &parsed.primary,
                    &rs_items_lookup,
                    &rs_groups_lookup,
                ) {
                    format!("{} · {name}", parsed.primary)
                } else {
                    parsed.primary.clone()
                };
                let srv = parsed.target.clone();
                let srv_edit = srv.clone();
                let editable = parsed.editable_ruleset;
                let is_system_mode = parsed.is_system_mode;
                let st_up = row_state.clone();
                let st_down = row_state.clone();
                let st_del = row_state.clone();
                let total_len = rules_memo.with(Vec::len);
                let on_edit: Option<Rc<dyn Fn()>> = editable.map(|token| {
                    Rc::new(move || {
                        editing_idx.set(Some(idx.get()));
                        selected_rs.set(token.clone());
                        selected_srv.set(srv_edit.clone());
                        dialog_open.set(true);
                    }) as Rc<dyn Fn()>
                });
                let on_delete: Rc<dyn Fn()> = Rc::new(move || {
                    mutate_section(&st_del, SingboxSliceKind::Dns, |s| {
                        let i = idx.get();
                        if let Some(arr) = s.get_mut("rules").and_then(Value::as_array_mut)
                            && i < arr.len()
                        {
                            arr.remove(i);
                        }
                    });
                });

                structured_rule_row(RuleRowProps {
                    idx,
                    total_len,
                    kind,
                    primary_label,
                    arrow_label: "→ DNS",
                    target_badge: badge(BadgeVariant::Default, move || srv.clone()),
                    is_system_mode,
                    on_edit,
                    on_up: Rc::new(move || {
                        swap_slice_rule(&st_up, SingboxSliceKind::Dns, idx.get(), -1)
                    }),
                    on_down: Rc::new(move || {
                        swap_slice_rule(&st_down, SingboxSliceKind::Dns, idx.get(), 1)
                    }),
                    on_delete,
                })
            },
        ))
        .child(when(
            move || dialog_open.get(),
            move || {
                let body = view()
                    .flex_col()
                    .gap_4()
                    .child(field().label(|| t!("overwrite.field_ruleset")).control(
                        ruleset_picker_popover(
                            PickerIds {
                                trigger: "overwrite-dns-picker-trigger",
                                root: "overwrite-dns-picker",
                                tabs: "overwrite-dns-picker-tabs",
                                tab_single: "overwrite-dns-picker-tab-single",
                                tab_group: "overwrite-dns-picker-tab-group",
                                search: "overwrite-dns-picker-search",
                                pick_prefix: "overwrite-dns",
                            },
                            rs_groups,
                            rs_items,
                            used_other_rs_memo,
                            selected_rs,
                            true,
                            move |tok| selected_rs.set(tok),
                        ),
                    ))
                    .child(
                        field().label(|| t!("overwrite.dns.target_server")).control(
                            view()
                                .w(px(220.0))
                                .test_id("overwrite-dns-rule-server")
                                .child(each(
                                    srv_options_memo,
                                    |tags: &Vec<String>| tags.join("|"),
                                    move |tags_sig, _| {
                                        let items = tags_sig
                                            .get_untracked()
                                            .into_iter()
                                            .map(|tag| SelectItem::new(tag.clone(), tag))
                                            .collect();
                                        select(
                                            items,
                                            move || Some(selected_srv.get().into()),
                                            move |chosen| {
                                                if let Some(v) = chosen {
                                                    selected_srv.set(v.to_string());
                                                }
                                            },
                                        )
                                    },
                                )),
                        ),
                    );
                let save_state = dlg_state.clone();
                let footer = view()
                    .flex_row()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(
                        button(ButtonVariant::Outline)
                            .size(ButtonSize::Md)
                            .label(|| t!("common.cancel"))
                            .on_press(move || dialog_open.set(false)),
                    )
                    .child(
                        button(ButtonVariant::Primary)
                            .test_id("overwrite-dns-rule-add")
                            .size(ButtonSize::Md)
                            .label(|| t!("common.save"))
                            .on_press(move || {
                                let target = selected_rs.get().trim().to_owned();
                                let srv = selected_srv.get().trim().to_owned();
                                if target.is_empty() || srv.is_empty() {
                                    return;
                                }
                                if contains_token(&used_other_rs_memo.get_untracked(), &target) {
                                    show_toast(t!(
                                        "rulesets.picker.already_configured",
                                        target = target
                                    ));
                                    return;
                                }
                                let edit_i = editing_idx.get();
                                let entry = json!({ "rule_set": target, "server": srv });
                                mutate_section(&save_state, SingboxSliceKind::Dns, |s| {
                                    if let Some(obj) = s.as_object_mut() {
                                        let arr = obj
                                            .entry("rules")
                                            .or_insert_with(|| Value::Array(Vec::new()));
                                        if let Some(arr) = arr.as_array_mut() {
                                            if let Some(i) = edit_i
                                                && i < arr.len()
                                            {
                                                arr[i] = entry;
                                            } else {
                                                arr.push(entry);
                                            }
                                        }
                                    }
                                });
                                selected_rs.set(String::new());
                                dialog_open.set(false);
                            }),
                    );
                view()
                    .test_id("overwrite-dns-rule-dialog")
                    .child(form_dialog(
                        move || {
                            if editing_idx.get().is_some() {
                                t!("overwrite.dns.edit_rule")
                            } else {
                                t!("overwrite.dns.add_rule")
                            }
                        },
                        DialogSize::Form,
                        focus,
                        move || dialog_open.set(false),
                        body,
                        footer,
                    ))
            },
        ))
}
