//! 规则集分组（`@<tag>`）管理面板：与桌面端 `rulesets/manifest.json` 完全互通，
//! 支持移动端新建、编辑、成员勾选与删除分组，并在自定义规则及配置合成中按 `@<tag>` 自动展开。

use lanpath_client::rulesets::{RuleSetGroup, RuleSetStore};
use nsh_base::theme;
use nsh_core::prelude::*;
use uuid::Uuid;

use crate::app_state::MobileState;
use crate::rulesets_view::{RuleSetsUiState, unix_now};
use crate::ui::{
    Tone, card, danger_button, pill, primary_button, secondary_button, segment_chip, show_toast,
    text_field,
};

#[derive(Clone, Copy)]
struct GroupEditorState {
    open: Signal<bool>,
    editing_id: Signal<Option<String>>,
    draft_tag: Signal<String>,
    draft_name: Signal<String>,
    draft_desc: Signal<String>,
    draft_members: Signal<Vec<String>>,
}

pub fn groups_panel(app: MobileState, ui: RuleSetsUiState) -> AnyElement {
    let ed = GroupEditorState {
        open: signal(false),
        editing_id: signal(None),
        draft_tag: signal(String::new()),
        draft_name: signal(String::new()),
        draft_desc: signal(String::new()),
        draft_members: signal(Vec::new()),
    };

    card()
        .test_id("mobile-ruleset-groups")
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_col()
                        .gap_1()
                        .child(
                            text(|| t!("more.rulesets.groups_title"))
                                .text_size(px(16.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            text(|| t!("more.rulesets.groups_hint"))
                                .text_size(px(12.5))
                                .text_color(move || theme().muted_foreground),
                        ),
                )
                .child(primary_button(
                    "mobile-ruleset-group-add",
                    || t!("more.rulesets.group_add"),
                    || false,
                    move || open_new(ed),
                )),
        )
        .child(when(
            move || ed.open.get(),
            move || group_editor(app, ui, ed),
        ))
        .child(when(
            move || ui.groups.get().is_empty() && !ed.open.get(),
            || {
                text(|| t!("more.rulesets.group_empty"))
                    .text_size(px(13.5))
                    .text_color(move || theme().muted_foreground)
            },
        ))
        .child(each(
            ui.groups,
            |g| format!("{}:{}:{}", g.id, g.tag, g.member_tags.join(",")),
            move |group_sig, _| group_row(app, ui, ed, group_sig),
        ))
        .into_element()
}

fn group_editor(app: MobileState, ui: RuleSetsUiState, ed: GroupEditorState) -> impl IntoElement {
    view()
        .test_id("mobile-ruleset-group-editor")
        .flex_col()
        .gap_2()
        .p_3()
        .rounded(px(12.0))
        .bg(move || theme().muted)
        .child(
            text(move || {
                if ed.editing_id.get().is_some() {
                    t!("more.rulesets.group_edit_title")
                } else {
                    t!("more.rulesets.group_add_title")
                }
            })
            .text_size(px(14.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(move || theme().foreground),
        )
        .child(text_field(
            "mobile-ruleset-group-tag",
            ed.draft_tag,
            || t!("more.rulesets.group_tag_placeholder"),
            false,
        ))
        .child(text_field(
            "mobile-ruleset-group-name",
            ed.draft_name,
            || t!("more.rulesets.group_name_placeholder"),
            false,
        ))
        .child(text_field(
            "mobile-ruleset-group-desc",
            ed.draft_desc,
            || t!("more.rulesets.group_desc_placeholder"),
            false,
        ))
        .child(
            text(|| t!("more.rulesets.group_members_label"))
                .text_size(px(13.0))
                .text_color(move || theme().muted_foreground),
        )
        .child(when(
            move || ui.items.get().is_empty(),
            || {
                text(|| t!("more.rulesets.group_no_members"))
                    .text_size(px(12.5))
                    .text_color(move || theme().muted_foreground)
            },
        ))
        .child(view().flex_row().flex_wrap().gap_2().child(each(
            ui.items,
            |item| item.id.clone(),
            move |item_sig, _| {
                let tag = item_sig.get().tag;
                let tag_sel = tag.clone();
                let tag_lbl = tag.clone();
                let tag_click = tag;
                segment_chip(
                    "mobile-ruleset-group-member-chip",
                    move || {
                        ed.draft_members
                            .get()
                            .iter()
                            .any(|m| m.eq_ignore_ascii_case(&tag_sel))
                    },
                    move || tag_lbl.clone(),
                    move || toggle_member(ed, &tag_click),
                )
            },
        )))
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(secondary_button(
                    "mobile-ruleset-group-cancel",
                    || t!("common.cancel"),
                    || false,
                    move || {
                        ed.open.set(false);
                        ed.editing_id.set(None);
                    },
                )))
                .child(view().flex_1().child(primary_button(
                    "mobile-ruleset-group-save",
                    || t!("common.save"),
                    || false,
                    move || save_group(app, ui, ed),
                ))),
        )
}

fn group_row(
    app: MobileState,
    ui: RuleSetsUiState,
    ed: GroupEditorState,
    group_sig: ReadSignal<RuleSetGroup>,
) -> impl IntoElement {
    let initial = group_sig.get();
    let group_edit = initial.clone();
    let id_del = initial.id;

    view()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded(px(12.0))
        .bg(move || theme().background)
        .border(px(1.0))
        .border_color(move || theme().border)
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(move || group_sig.get().display_name().to_owned())
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(pill(Tone::Primary, move || group_sig.get().ref_token())),
        )
        .child(
            text(move || {
                let g = group_sig.get();
                if g.member_tags.is_empty() {
                    t!("more.rulesets.group_empty_members")
                } else {
                    g.member_tags.join(" · ")
                }
            })
            .text_size(px(12.5))
            .text_color(move || theme().muted_foreground),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(secondary_button(
                    "mobile-ruleset-group-edit",
                    || t!("subscriptions.edit"),
                    || false,
                    move || open_edit(ed, &group_edit),
                )))
                .child(danger_button(
                    "mobile-ruleset-group-delete",
                    || t!("common.delete"),
                    || false,
                    move || delete_group(app, ui, &id_del),
                )),
        )
}

fn open_new(ed: GroupEditorState) {
    ed.editing_id.set(None);
    ed.draft_tag.set(String::new());
    ed.draft_name.set(String::new());
    ed.draft_desc.set(String::new());
    ed.draft_members.set(Vec::new());
    ed.open.set(true);
}

fn open_edit(ed: GroupEditorState, group: &RuleSetGroup) {
    ed.editing_id.set(Some(group.id.clone()));
    ed.draft_tag.set(group.tag.clone());
    ed.draft_name.set(group.name.clone());
    ed.draft_desc.set(group.description.clone());
    ed.draft_members.set(group.member_tags.clone());
    ed.open.set(true);
}

fn toggle_member(ed: GroupEditorState, tag: &str) {
    let mut members = ed.draft_members.get();
    if let Some(pos) = members.iter().position(|t| t.eq_ignore_ascii_case(tag)) {
        members.remove(pos);
    } else {
        members.push(tag.to_owned());
    }
    ed.draft_members.set(members);
    haptic(Haptic::Selection);
}

fn save_group(app: MobileState, ui: RuleSetsUiState, ed: GroupEditorState) {
    let tag = ed.draft_tag.get().trim().trim_start_matches('@').to_owned();
    let name = ed.draft_name.get().trim().to_owned();
    let description = ed.draft_desc.get().trim().to_owned();
    let mut member_tags = Vec::new();
    for m in ed.draft_members.get() {
        let trimmed = m.trim().to_owned();
        if !trimmed.is_empty()
            && !member_tags
                .iter()
                .any(|x: &String| x.eq_ignore_ascii_case(&trimmed))
        {
            member_tags.push(trimmed);
        }
    }

    let store = RuleSetStore::new(app.data_dir());
    let mut manifest = store.load_manifest().unwrap_or_default();
    if let Some(edit_id) = ed.editing_id.get()
        && let Some(existing) = manifest.groups.iter_mut().find(|g| g.id == edit_id)
    {
        existing.tag = tag;
        existing.name = name;
        existing.description = description;
        existing.member_tags = member_tags;
    } else {
        manifest.groups.push(RuleSetGroup {
            id: Uuid::new_v4().to_string(),
            tag,
            name,
            description,
            member_tags,
            created_at: unix_now(),
        });
    }

    match store.save_manifest(&manifest) {
        Ok(()) => {
            ui.groups.set(manifest.groups);
            ed.open.set(false);
            ed.editing_id.set(None);
            haptic(Haptic::Notification(HapticNotification::Success));
            show_toast(t!("more.rulesets.toast.group_saved"));
        }
        Err(err) => {
            haptic(Haptic::Notification(HapticNotification::Warning));
            show_toast(err.to_string());
        }
    }
}

fn delete_group(app: MobileState, ui: RuleSetsUiState, id: &str) {
    let store = RuleSetStore::new(app.data_dir());
    let mut manifest = store.load_manifest().unwrap_or_default();
    manifest.groups.retain(|g| g.id != id);
    match store.save_manifest(&manifest) {
        Ok(()) => {
            ui.groups.set(manifest.groups);
            haptic(Haptic::Selection);
            show_toast(t!("more.rulesets.toast.group_deleted"));
        }
        Err(err) => {
            haptic(Haptic::Notification(HapticNotification::Error));
            show_toast(err.to_string());
        }
    }
}
