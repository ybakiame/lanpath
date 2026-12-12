//! 规则集与 `@分组` 弹出面板 + Tab 选择器（对齐桌面端 `rulesets_view/picker.rs`）：
//! - 常态仅渲染紧凑触发框，不占用页面垂直空间；
//! - 点击弹出模态面板：顶部「单个规则集 (N) / 规则集分组 (N)」Tab、实时搜索框、
//!   可滚动候选列表（自动排除已配置项），并支持手动采用自定义标签兜底。

use std::path::PathBuf;
use std::rc::Rc;

use lanpath_client::rulesets::{RuleSetEntry, RuleSetGroup, RuleSetStore};
use nsh_base::{button, theme};
use nsh_core::prelude::*;
use serde_json::Value;

use crate::ui::{secondary_button, segment_chip, text_field};
use crate::ui_overlays::{mobile_modal, select_trigger_row};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PickerTab {
    Single,
    Group,
}

#[derive(Clone, PartialEq)]
struct PickerCandidate {
    token: String,
    id_suffix: String,
    title: String,
    subtitle: String,
    search_blob: String,
}

/// 从 sing-box 路由 / DNS 规则数组中提取全部已引用的 `rule_set` 标识（去重）。
pub fn extract_used_rule_sets(rules: &[Value]) -> Vec<String> {
    let mut used = Vec::new();
    for rule in rules {
        let Some(rs) = rule.get("rule_set") else {
            continue;
        };
        match rs {
            Value::String(s) => push_unique(&mut used, s),
            Value::Array(arr) => {
                for item in arr {
                    if let Some(s) = item.as_str() {
                        push_unique(&mut used, s);
                    }
                }
            }
            _ => {}
        }
    }
    used
}

/// 大小写不敏感判断某规则集 / 分组标识是否已存在。
pub fn contains_token(list: &[String], token: &str) -> bool {
    let needle = token.trim();
    !needle.is_empty() && list.iter().any(|item| item.eq_ignore_ascii_case(needle))
}

fn push_unique(target: &mut Vec<String>, raw: &str) {
    let trimmed = raw.trim();
    if !trimmed.is_empty() && !contains_token(target, trimmed) {
        target.push(trimmed.to_owned());
    }
}

/// 弹出面板 + Tab 版规则集 / `@分组` 选择器。
pub fn ruleset_picker_field(
    test_id: &'static str,
    data_dir: PathBuf,
    selected: Signal<String>,
    excluded: impl Fn() -> Vec<String> + Clone + 'static,
    on_pick: impl Fn(String) + 'static,
) -> AnyElement {
    let open = signal(false);
    let tab = signal(PickerTab::Single);
    let query = signal(String::new());
    let items_sig = signal(Vec::<RuleSetEntry>::new());
    let groups_sig = signal(Vec::<RuleSetGroup>::new());
    let on_pick: Rc<dyn Fn(String)> = Rc::new(on_pick);

    let open_dir = data_dir;
    let trigger = select_trigger_row(
        test_id,
        move || {
            let cur = selected.get();
            if cur.trim().is_empty() {
                t!("more.rulesets.picker_placeholder")
            } else {
                cur
            }
        },
        move || selected.get().trim().is_empty(),
        move || {
            let manifest = RuleSetStore::new(open_dir.clone())
                .load_manifest()
                .unwrap_or_default();
            let default_tab = if manifest.items.is_empty() && !manifest.groups.is_empty() {
                PickerTab::Group
            } else {
                PickerTab::Single
            };
            items_sig.set(manifest.items);
            groups_sig.set(manifest.groups);
            tab.set(default_tab);
            query.set(String::new());
            open.set(true);
            haptic(Haptic::Selection);
        },
    );

    view()
        .flex_col()
        .child(trigger)
        .child(when(
            move || open.get(),
            move || {
                picker_modal(
                    test_id,
                    open,
                    tab,
                    query,
                    items_sig,
                    groups_sig,
                    selected,
                    excluded.clone(),
                    on_pick.clone(),
                )
            },
        ))
        .into_element()
}

#[allow(clippy::too_many_arguments)]
fn picker_modal(
    test_id: &'static str,
    open: Signal<bool>,
    tab: Signal<PickerTab>,
    query: Signal<String>,
    items_sig: Signal<Vec<RuleSetEntry>>,
    groups_sig: Signal<Vec<RuleSetGroup>>,
    selected: Signal<String>,
    excluded: impl Fn() -> Vec<String> + Clone + 'static,
    on_pick: Rc<dyn Fn(String)>,
) -> AnyElement {
    let excl_singles = excluded.clone();
    let available_singles = computed(move || {
        let excl = excl_singles();
        items_sig.with(|list| {
            list.iter()
                .filter(|entry| !contains_token(&excl, &entry.tag))
                .map(|entry| {
                    let tag = entry.tag.clone();
                    let name = entry.display_name().to_owned();
                    let subtitle = if name.eq_ignore_ascii_case(&tag) {
                        String::new()
                    } else {
                        name.clone()
                    };
                    let search_blob = format!("{tag} {name}").to_ascii_lowercase();
                    PickerCandidate {
                        id_suffix: format!("set-{tag}"),
                        title: tag.clone(),
                        token: tag,
                        subtitle,
                        search_blob,
                    }
                })
                .collect::<Vec<_>>()
        })
    });

    let excl_groups = excluded.clone();
    let available_groups = computed(move || {
        let excl = excl_groups();
        groups_sig.with(|list| {
            list.iter()
                .filter(|g| !contains_token(&excl, &g.ref_token()))
                .map(|g| {
                    let token = g.ref_token();
                    let name = g.display_name().to_owned();
                    let subtitle = if name.eq_ignore_ascii_case(&g.tag) || name.is_empty() {
                        t!(
                            "more.rulesets.picker_group_members",
                            count = g.member_tags.len()
                        )
                    } else {
                        format!("{name} · {}", g.member_tags.len())
                    };
                    let search_blob =
                        format!("{} {} {} {}", token, g.tag, name, g.member_tags.join(" "))
                            .to_ascii_lowercase();
                    PickerCandidate {
                        id_suffix: format!("group-{}", g.tag),
                        title: token.clone(),
                        token,
                        subtitle,
                        search_blob,
                    }
                })
                .collect::<Vec<_>>()
        })
    });

    let filtered = computed(move || {
        let q = query.get().trim().to_ascii_lowercase();
        let pool = match tab.get() {
            PickerTab::Single => available_singles.get(),
            PickerTab::Group => available_groups.get(),
        };
        if q.is_empty() {
            pool
        } else {
            pool.into_iter()
                .filter(|c| c.search_blob.contains(&q))
                .collect()
        }
    });

    let pick_for_list = on_pick.clone();
    let pick_for_custom = on_pick;
    let excl_custom = excluded;

    let body = view()
        .flex_col()
        .gap_3()
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(segment_chip(
                    "mobile-picker-tab-single",
                    move || tab.get() == PickerTab::Single,
                    move || {
                        t!(
                            "more.rulesets.picker_tab_single",
                            count = available_singles.with(Vec::len)
                        )
                    },
                    move || {
                        tab.set(PickerTab::Single);
                        haptic(Haptic::Selection);
                    },
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-picker-tab-group",
                    move || tab.get() == PickerTab::Group,
                    move || {
                        t!(
                            "more.rulesets.picker_tab_group",
                            count = available_groups.with(Vec::len)
                        )
                    },
                    move || {
                        tab.set(PickerTab::Group);
                        haptic(Haptic::Selection);
                    },
                ))),
        )
        .child(text_field(
            "mobile-picker-search",
            query,
            || t!("more.rulesets.picker_search"),
            false,
        ))
        .child(when(
            move || filtered.with(Vec::is_empty),
            move || {
                let pick_custom = pick_for_custom.clone();
                let excl_check = excl_custom.clone();
                view()
                    .flex_col()
                    .gap_2()
                    .py_2()
                    .child(
                        text(move || {
                            let (source_empty, avail_empty) = match tab.get() {
                                PickerTab::Single => (
                                    items_sig.with(Vec::is_empty),
                                    available_singles.with(Vec::is_empty),
                                ),
                                PickerTab::Group => (
                                    groups_sig.with(Vec::is_empty),
                                    available_groups.with(Vec::is_empty),
                                ),
                            };
                            if source_empty {
                                match tab.get() {
                                    PickerTab::Single => t!("more.rulesets.picker_empty_single"),
                                    PickerTab::Group => t!("more.rulesets.picker_empty_group"),
                                }
                            } else if avail_empty && query.get().trim().is_empty() {
                                t!("more.rulesets.picker_all_configured")
                            } else {
                                t!("more.rulesets.picker_no_match")
                            }
                        })
                        .text_size(px(13.0))
                        .text_color(move || theme().muted_foreground),
                    )
                    .child(when(
                        move || {
                            let q = query.get();
                            let trimmed = q.trim();
                            !trimmed.is_empty() && !contains_token(&excl_check(), trimmed)
                        },
                        move || {
                            let pick_custom = pick_custom.clone();
                            secondary_button(
                                "mobile-picker-use-custom",
                                move || {
                                    t!(
                                        "more.rulesets.picker_use_custom",
                                        value = query.get().trim().to_owned()
                                    )
                                },
                                || false,
                                move || {
                                    let val = query.get().trim().to_owned();
                                    if !val.is_empty() {
                                        pick_custom(val);
                                        open.set(false);
                                        haptic(Haptic::Selection);
                                    }
                                },
                            )
                        },
                    ))
            },
        ))
        .child(when(
            move || !filtered.with(Vec::is_empty),
            move || {
                let pick_list = pick_for_list.clone();
                view().flex_col().gap_2().child(each(
                    filtered,
                    |c: &PickerCandidate| c.token.clone(),
                    move |cand_sig, _| {
                        let c = cand_sig.get_untracked();
                        let tok = c.token.clone();
                        let tok_sel = c.token.clone();
                        let title = c.title.clone();
                        let subtitle = c.subtitle.clone();
                        let has_sub = !subtitle.is_empty();
                        let pick = pick_list.clone();
                        let row_id = format!("{test_id}-pick-{}", c.id_suffix);
                        let is_sel = move || selected.get().eq_ignore_ascii_case(&tok_sel);
                        let is_sel_border = is_sel.clone();
                        let is_sel_fg = is_sel.clone();
                        button()
                            .selected(is_sel.clone())
                            .test_id(&row_id)
                            .on_press(move || {
                                pick(tok.clone());
                                open.set(false);
                                haptic(Haptic::Selection);
                            })
                            .w_full()
                            .min_h(px(46.0))
                            .px_3()
                            .py_2()
                            .rounded(move || theme().radius)
                            .bg(move || {
                                if is_sel() {
                                    theme().accent
                                } else {
                                    theme().background
                                }
                            })
                            .border(px(1.0))
                            .border_color(move || {
                                if is_sel_border() {
                                    theme().primary
                                } else {
                                    theme().border
                                }
                            })
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                text(title)
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(move || {
                                        if is_sel_fg() {
                                            theme().primary
                                        } else {
                                            theme().foreground
                                        }
                                    })
                                    .truncate(),
                            )
                            .child(when(
                                move || has_sub,
                                move || {
                                    text(subtitle.clone())
                                        .text_size(px(12.0))
                                        .text_color(move || theme().muted_foreground)
                                        .truncate()
                                },
                            ))
                    },
                ))
            },
        ));

    mobile_modal(
        format!("{test_id}-modal"),
        || t!("more.rulesets.picker_title"),
        move || open.set(false),
        body,
        None,
    )
}
