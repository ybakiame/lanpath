//! 移动端高密度交互组件：顶栏纯图标按钮、紧凑筛选标签、行内操作与居中空态视图。

use std::rc::Rc;

use nsh_base::{PopoverEvent, button, popover as base_popover, theme};
use nsh_core::prelude::*;

use crate::ui::Tone;
use crate::ui_motion::{
    FAST_MS, ICON_MORE_HORIZONTAL, INSTANT_MS, PRESS_SCALE_COMPACT, duration, vector_icon,
};

/// 40×40dp 无底色圆形图标按钮（供顶栏搜索、清空、排序、刷新、新增等高频操作使用）。
pub fn icon_button(
    test_id: &'static str,
    icon: nsh_icon_lucide::Icon,
    a11y: impl Fn() -> String + 'static,
    active: impl Fn() -> bool + Clone + 'static,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    let active_bg = active.clone();
    button()
        .test_id(test_id)
        .accessibility_label(move || Some(SharedString::from(a11y())))
        .on_press(on_press)
        .size(px(40.0))
        .flex_none()
        .rounded_full()
        .items_center()
        .justify_center()
        .bg(move || {
            if active_bg() {
                theme().primary.opacity(0.16_f32)
            } else {
                theme().background.opacity(0.0_f32)
            }
        })
        .transition_transform()
        .transition_colors()
        .duration(move || duration(INSTANT_MS))
        .active(|s| {
            s.scale(crate::ui_motion::pressed(PRESS_SCALE_COMPACT))
                .bg(move || theme().accent.opacity(0.45_f32))
        })
        .child(vector_icon(icon, 20.0, move || {
            if active() {
                theme().primary
            } else {
                theme().foreground
            }
        }))
        .into_element()
}

/// 34dp 紧凑筛选标签（用于连接过滤条、日志分类条、代理分组横条等高密度场景）。
pub fn compact_chip(
    test_id: &'static str,
    selected: impl Fn() -> bool + Clone + 'static,
    label: impl Fn() -> String + 'static,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    let sel_bg = selected.clone();
    let sel_border = selected.clone();
    button()
        .test_id(test_id)
        .selected(selected.clone())
        .on_press(on_press)
        .flex_row()
        .items_center()
        .justify_center()
        .min_h(px(34.0))
        .px(px(13.0))
        .py(px(6.0))
        .rounded(move || theme().radius)
        .border(px(1.0))
        .border_color(move || {
            if sel_border() {
                theme().primary.opacity(0.45_f32)
            } else {
                theme().border.opacity(0.28_f32)
            }
        })
        .bg(move || {
            if sel_bg() {
                theme().primary.opacity(0.18_f32)
            } else {
                theme().card
            }
        })
        .transition_colors()
        .duration(move || duration(FAST_MS))
        .active(|s| s.bg(move || theme().accent.opacity(0.55_f32)))
        .child(
            text(label)
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if selected() {
                        theme().primary
                    } else {
                        theme().muted_foreground
                    }
                }),
        )
        .into_element()
}

/// 行内按钮保留 48dp 触控高度，水平内边距适合并排操作。
pub fn compact_action(
    test_id: &'static str,
    tone: Tone,
    label: impl Fn() -> String + 'static,
    disabled: impl Fn() -> bool + Clone + 'static,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    let disabled_op = disabled.clone();
    let bg = move || match tone {
        Tone::Primary => theme().primary,
        Tone::Danger => theme().destructive.opacity(0.16_f32),
        Tone::Success => theme()
            .color("success")
            .unwrap_or(theme().primary)
            .opacity(0.16_f32),
        Tone::Warning => theme()
            .color("warning")
            .unwrap_or(theme().secondary)
            .opacity(0.16_f32),
        Tone::Neutral => theme().secondary,
    };
    let fg = move || match tone {
        Tone::Primary => theme().primary_foreground,
        Tone::Danger => theme().destructive,
        Tone::Success => theme().color("success").unwrap_or(theme().primary),
        Tone::Warning => theme().color("warning").unwrap_or(theme().foreground),
        Tone::Neutral => theme().secondary_foreground,
    };
    button()
        .test_id(test_id)
        .disabled(disabled)
        .on_press(on_press)
        .flex_row()
        .items_center()
        .justify_center()
        .min_h(px(48.0))
        .px(px(11.0))
        .py(px(5.0))
        .rounded(crate::theme::small_radius)
        .bg(bg)
        .transition_transform()
        .transition_colors()
        .duration(move || duration(INSTANT_MS))
        .active(|s| {
            s.scale(crate::ui_motion::pressed(PRESS_SCALE_COMPACT))
                .bg(move || theme().accent.opacity(0.6_f32))
        })
        .opacity(move || if disabled_op() { 0.42_f32 } else { 1.0_f32 })
        .child(
            text(label)
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(fg),
        )
        .into_element()
}

/// 居中极简空态展示：柔和圆形图标徽章 + 标题 + 可选引导说明。
pub fn empty_state(
    test_id: &'static str,
    icon: nsh_icon_lucide::Icon,
    title: impl Fn() -> String + 'static,
    hint: Option<Box<dyn Fn() -> String>>,
) -> AnyElement {
    let mut box_el = view()
        .test_id(test_id)
        .w_full()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .py(px(56.0))
        .px_6()
        .child(
            view()
                .size(px(64.0))
                .rounded_full()
                .items_center()
                .justify_center()
                .bg(move || theme().primary.opacity(0.12_f32))
                .child(vector_icon(icon, 26.0, move || theme().primary)),
        )
        .child(
            text(title)
                .text_size(px(15.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        );
    if let Some(hint_fn) = hint {
        box_el = box_el.child(
            text(hint_fn)
                .text_size(px(13.0))
                .text_color(move || theme().muted_foreground),
        );
    }
    box_el.into_element()
}

pub(crate) fn navigation_cell(
    test_id: &'static str,
    icon: nsh_icon_lucide::Icon,
    title: impl Fn() -> String + 'static,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    button()
        .test_id(test_id)
        .on_press(on_press)
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .min_h(px(52.0))
        .px_4()
        .py_1()
        .transition_colors()
        .duration(move || duration(INSTANT_MS))
        .active(|s| s.bg(move || theme().accent.opacity(0.45_f32)))
        .child(crate::ui_motion::vector_icon(icon, 20., move || {
            theme().primary
        }))
        .child(
            text(title)
                .flex_1()
                .min_w(px(0.))
                .text_size(px(15.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().foreground),
        )
        .child(crate::ui_motion::vector_icon(
            nsh_icon_lucide::Lucide::ChevronRight,
            20.0,
            move || theme().muted_foreground,
        ))
        .into_element()
}

/// 弹出菜单行按文字高度自适应，保留紧凑的上下留白。
pub(crate) fn menu_action(
    id: &str,
    icon: Option<nsh_icon_lucide::Icon>,
    label: impl Fn() -> String + 'static,
    destructive: bool,
    disabled: impl Fn() -> bool + Copy + 'static,
    action: impl Fn() + 'static,
) -> AnyElement {
    let ink = move || {
        if disabled() {
            theme().muted_foreground.opacity(0.55_f32)
        } else if destructive {
            theme().destructive
        } else {
            theme().popover_foreground
        }
    };
    let mut item = button()
        .test_id(id)
        .disabled(disabled)
        .on_press(move || {
            if !disabled() {
                haptic(Haptic::Selection);
                action();
            }
        })
        .w_full()
        .min_h(px(34.))
        .px(px(12.))
        .py(px(3.))
        .rounded(crate::theme::small_radius)
        .flex_row()
        .items_center()
        .gap_2()
        .transition_colors()
        .duration(move || duration(INSTANT_MS))
        .active(|s| s.bg(move || theme().accent.opacity(0.45_f32)));
    if let Some(glyph) = icon {
        item = item.child(vector_icon(glyph, 16., ink));
    }
    item.child(
        text(label)
            .text_size(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(ink),
    )
    .into_element()
}

/// 列表行尾 `···` 弹出菜单的单条动作定义。
pub struct RowAction {
    pub test_id: String,
    pub label: String,
    pub destructive: bool,
    pub disabled: bool,
    pub on_press: Rc<dyn Fn()>,
}

/// 列表行尾点击点锚定 `···` 弹出菜单（替代全列表行内实心红色删除大按钮）。
pub fn row_more_popover(
    trigger_id: String,
    menu_id: String,
    actions: Vec<RowAction>,
) -> AnyElement {
    let open = signal(false);
    let trigger = button()
        .test_id(&trigger_id)
        .accessibility_label(|| Some(SharedString::from(t!("more.overwrite.more_actions"))))
        .size(px(48.0))
        .flex_none()
        .rounded_full()
        .items_center()
        .justify_center()
        .bg(move || {
            if open.get() {
                theme().primary.opacity(0.14_f32)
            } else {
                theme().background.opacity(0.0_f32)
            }
        })
        .transition_transform()
        .transition_colors()
        .duration(move || duration(INSTANT_MS))
        .active(|s| {
            s.scale(crate::ui_motion::pressed(PRESS_SCALE_COMPACT))
                .bg(move || theme().accent.opacity(0.45_f32))
        })
        .child(vector_icon(ICON_MORE_HORIZONTAL, 18.0, move || {
            if open.get() {
                theme().primary
            } else {
                theme().muted_foreground
            }
        }));

    let mut list = view().test_id(&menu_id).flex_col();
    for action in actions {
        list = list.child(menu_action(
            &action.test_id,
            None,
            move || action.label.clone(),
            action.destructive,
            move || action.disabled,
            move || {
                open.set(false);
                (action.on_press)();
            },
        ));
    }

    base_popover()
        .open(move || Some(open.get()))
        .placement(Placement::Bottom)
        .align(Align::End)
        .offset(px(4.0))
        .margin(px(12.0))
        .on_open_change(move |ev: &PopoverEvent| {
            if let PopoverEvent::OpenChange(next, _) = ev {
                open.set(*next);
            }
        })
        .popup_style(|s| {
            s.p(px(4.0))
                .min_w(px(148.0))
                .rounded(crate::theme::panel_radius)
                .border(px(1.0))
                .border_color(move || theme().border.opacity(0.42_f32))
                .bg(move || theme().popover)
                .text_color(move || theme().popover_foreground)
                .shadow_lg()
        })
        .trigger(trigger)
        .child(list)
        .into_element()
}
