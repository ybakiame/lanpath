//! 移动端 NSH 通用组件：遵循 DESIGN.md §9（正文 16sp、辅助 14sp、触控目标 ≥ 48dp）。

use nsh_base::{button, input, switch as base_switch, theme};
use nsh_core::prelude::*;

use crate::ui_motion::{
    FAST_MS, ICON_CHEVRON_LEFT, INSTANT_MS, PRESS_SCALE, PRESS_SCALE_COMPACT, duration, vector_icon,
};
pub use crate::ui_overlays::{show_toast, toast_host};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Success,
    Warning,
    Danger,
    Primary,
}

/// 二级页面统一顶部导航栏：左侧无底色纯返回图标按钮 + 居中标题 + 右侧对称占位/操作区。
pub fn subpage_header(
    back_test_id: &'static str,
    title: impl Fn() -> String + 'static,
    trailing: Option<AnyElement>,
    on_back: impl Fn() + 'static,
) -> AnyElement {
    let mut right_slot = view()
        .min_w(px(64.0))
        .flex_none()
        .flex_row()
        .items_center()
        .justify_end();
    if let Some(el) = trailing {
        right_slot = right_slot.child(el);
    }

    view()
        .flex_row()
        .items_center()
        .justify_between()
        .min_h(px(56.0))
        .px_3()
        .py(px(6.0))
        .border_b(px(1.0))
        .border_color(move || theme().border.opacity(0.28_f32))
        .child(
            view()
                .min_w(px(64.0))
                .flex_none()
                .flex_row()
                .items_center()
                .justify_start()
                .child(
                    button()
                        .test_id(back_test_id)
                        .accessibility_label(|| Some(SharedString::from(t!("more.back"))))
                        .on_press(on_back)
                        .size(px(44.0))
                        .rounded_full()
                        .items_center()
                        .justify_center()
                        .transition_transform()
                        .transition_colors()
                        .duration(move || duration(INSTANT_MS))
                        .active(|s| {
                            s.scale(if reduce_motion() {
                                1.0
                            } else {
                                PRESS_SCALE_COMPACT
                            })
                            .bg(move || theme().accent.opacity(0.45_f32))
                        })
                        .child(vector_icon(ICON_CHEVRON_LEFT, 24.0, move || {
                            theme().foreground
                        })),
                ),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .justify_center()
                .px_2()
                .child(
                    text(title)
                        .text_size(px(18.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground)
                        .truncate(),
                ),
        )
        .child(right_slot)
        .into_element()
}

/// 移动端卡片容器（高密度紧凑内边距 + 柔和层级表面 + 极细边界）。
pub fn card() -> View {
    view()
        .flex_col()
        .gap(px(10.0))
        .p(px(14.0))
        .rounded(move || theme().number("radius-lg").map(px).unwrap_or(px(16.)))
        .bg(move || theme().card)
        .border(px(1.0))
        .border_color(move || theme().border.opacity(0.30_f32))
}

pub(crate) fn inventory_bg(style: lanpath_theme::Style, selected: bool) -> AdaptiveColor {
    use lanpath_theme::Style;
    match (selected, style) {
        (true, Style::Lanpath) => theme().primary.opacity(0.10),
        (true, Style::Midnight) => theme().accent,
        _ => theme().card,
    }
}

/// 状态胶囊徽章。
pub fn pill(tone: Tone, label: impl Fn() -> String + 'static) -> AnyElement {
    let bg = move || match tone {
        Tone::Success => theme().color("success").unwrap_or(theme().primary),
        Tone::Warning => theme().color("warning").unwrap_or(theme().secondary),
        Tone::Danger => theme().destructive,
        Tone::Primary => theme().primary,
        Tone::Neutral => theme().secondary,
    };
    let fg = move || match tone {
        Tone::Success => theme()
            .color("success-foreground")
            .unwrap_or(theme().primary_foreground),
        Tone::Warning => theme()
            .color("warning-foreground")
            .unwrap_or(theme().foreground),
        Tone::Danger => theme()
            .color("destructive-foreground")
            .unwrap_or(theme().primary_foreground),
        Tone::Primary => theme().primary_foreground,
        Tone::Neutral => theme().secondary_foreground,
    };
    view()
        .flex_row()
        .items_center()
        .px(px(10.0))
        .py(px(4.0))
        .rounded_full()
        .bg(bg)
        .child(
            text(label)
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(fg),
        )
        .into_element()
}

/// 按延迟区间着色的节点延迟徽章（<150ms 绿 / <350ms 琥珀 / ≥350ms 或超时红 / 未测灰）。
pub fn delay_pill(delay: impl Fn() -> Option<Option<u16>> + Clone + 'static) -> AnyElement {
    let d_bg = delay.clone();
    let d_fg = delay.clone();
    let bg = move || match d_bg() {
        Some(Some(ms)) if ms < 150 => theme().color("success").unwrap_or(theme().primary),
        Some(Some(ms)) if ms < 350 => theme().color("warning").unwrap_or(theme().secondary),
        Some(_) => theme().destructive,
        None => theme().secondary,
    };
    let fg = move || match d_fg() {
        Some(Some(ms)) if ms < 150 => theme()
            .color("success-foreground")
            .unwrap_or(theme().primary_foreground),
        Some(Some(ms)) if ms < 350 => theme()
            .color("warning-foreground")
            .unwrap_or(theme().foreground),
        Some(_) => theme()
            .color("destructive-foreground")
            .unwrap_or(theme().primary_foreground),
        None => theme().secondary_foreground,
    };
    view()
        .flex_row()
        .items_center()
        .px(px(10.0))
        .py(px(4.0))
        .rounded(move || {
            theme()
                .number("radius-sm")
                .map(px)
                .unwrap_or(theme().radius)
        })
        .bg(bg)
        .child(
            text(move || match delay() {
                Some(Some(ms)) => format!("{ms} ms"),
                Some(None) => t!("proxies.timeout"),
                None => t!("proxies.test_one"),
            })
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg),
        )
        .into_element()
}

/// 主按钮（最小高度 48dp，带按压缩放与过渡动效）。
pub fn primary_button(
    test_id: &'static str,
    label: impl Fn() -> String + 'static,
    disabled: impl Fn() -> bool + Clone + 'static,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    let disabled_op = disabled.clone();
    button()
        .test_id(test_id)
        .disabled(disabled)
        .on_press(on_press)
        .flex_row()
        .items_center()
        .justify_center()
        .min_h(px(48.0))
        .px_4()
        .py_3()
        .rounded(move || theme().radius)
        .bg(move || theme().primary)
        .transition_transform()
        .transition_colors()
        .duration(move || duration(FAST_MS))
        .active(|s| {
            s.scale(if reduce_motion() { 1.0 } else { PRESS_SCALE })
                .bg(move || theme().primary.opacity(0.88_f32))
        })
        .opacity(move || if disabled_op() { 0.42_f32 } else { 1.0_f32 })
        .child(
            text(label)
                .text_size(px(15.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().primary_foreground),
        )
        .into_element()
}

/// 次按钮（最小高度 48dp，轻层级填充 + 按压反馈）。
pub fn secondary_button(
    test_id: &'static str,
    label: impl Fn() -> String + 'static,
    disabled: impl Fn() -> bool + Clone + 'static,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    let disabled_op = disabled.clone();
    button()
        .test_id(test_id)
        .disabled(disabled)
        .on_press(on_press)
        .flex_row()
        .items_center()
        .justify_center()
        .min_h(px(48.0))
        .px_4()
        .py_3()
        .rounded(move || theme().radius)
        .bg(move || theme().secondary)
        .border(px(1.0))
        .border_color(move || theme().border.opacity(0.35_f32))
        .transition_transform()
        .transition_colors()
        .duration(move || duration(FAST_MS))
        .active(|s| {
            s.scale(if reduce_motion() { 1.0 } else { PRESS_SCALE })
                .bg(move || theme().accent)
        })
        .opacity(move || if disabled_op() { 0.42_f32 } else { 1.0_f32 })
        .child(
            text(label)
                .text_size(px(15.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().secondary_foreground),
        )
        .into_element()
}

/// 危险按钮（最小高度 48dp，用于断开或删除确认）。
pub fn danger_button(
    test_id: &'static str,
    label: impl Fn() -> String + 'static,
    disabled: impl Fn() -> bool + Clone + 'static,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    let disabled_op = disabled.clone();
    button()
        .test_id(test_id)
        .disabled(disabled)
        .on_press(on_press)
        .flex_row()
        .items_center()
        .justify_center()
        .min_h(px(48.0))
        .px_4()
        .py_3()
        .rounded(move || theme().radius)
        .bg(move || theme().destructive)
        .transition_transform()
        .transition_colors()
        .duration(move || duration(FAST_MS))
        .active(|s| {
            s.scale(if reduce_motion() { 1.0 } else { PRESS_SCALE })
                .bg(move || theme().destructive.opacity(0.88_f32))
        })
        .opacity(move || if disabled_op() { 0.42_f32 } else { 1.0_f32 })
        .child(
            text(label)
                .text_size(px(15.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    theme()
                        .color("destructive-foreground")
                        .unwrap_or(theme().primary_foreground)
                }),
        )
        .into_element()
}

/// 分段切换/筛选标签按钮（最小高度 48dp）。
pub fn segment_chip(
    test_id: &'static str,
    selected: impl Fn() -> bool + Clone + 'static,
    label: impl Fn() -> String + 'static,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    let selected_bg = selected.clone();
    let selected_state = selected.clone();
    button()
        .selected(selected_state)
        .test_id(test_id)
        .on_press(on_press)
        .flex_row()
        .items_center()
        .justify_center()
        .min_h(px(48.0))
        .px_3()
        .py_2()
        .rounded(move || theme().radius)
        .transition_colors()
        .duration(move || duration(FAST_MS))
        .bg(move || {
            if selected_bg() {
                theme().primary
            } else {
                theme().muted
            }
        })
        .child(
            text(label)
                .text_size(px(14.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if selected() {
                        theme().primary_foreground
                    } else {
                        theme().foreground
                    }
                }),
        )
        .into_element()
}

/// 移动端标准输入框（最小高度 48dp，16sp 字体）。
pub fn text_field(
    test_id: &'static str,
    value: Signal<String>,
    placeholder: impl Fn() -> String + 'static,
    masked: bool,
) -> AnyElement {
    let mut el = input()
        .test_id(test_id)
        .value(move || value.get())
        .placeholder(placeholder)
        .placeholder_color(|| color(theme().muted_foreground))
        .on_change(move |next: &str| value.set(next.to_owned()))
        .min_h(px(48.0))
        .px_3()
        .py_2()
        .rounded(move || theme().radius)
        .bg(move || theme().background)
        .border(px(1.0))
        .border_color(move || theme().input)
        .text_size(px(15.5))
        .text_color(move || theme().foreground);
    if masked {
        el = el.masked(true);
    }
    el.into_element()
}

/// 带实时回调的移动端输入框（输入即同步草稿，无需额外“应用”按钮）。
pub fn live_text_field(
    test_id: &'static str,
    value: Signal<String>,
    placeholder: impl Fn() -> String + 'static,
    on_change: impl Fn(String) + 'static,
) -> AnyElement {
    input()
        .test_id(test_id)
        .value(move || value.get())
        .placeholder(placeholder)
        .placeholder_color(|| color(theme().muted_foreground))
        .on_change(move |next: &str| {
            let owned = next.to_owned();
            value.set(owned.clone());
            on_change(owned);
        })
        .min_h(px(48.0))
        .px_3()
        .py_2()
        .rounded(move || theme().radius)
        .bg(move || theme().background)
        .border(px(1.0))
        .border_color(move || theme().input)
        .text_size(px(15.5))
        .text_color(move || theme().foreground)
        .into_element()
}

/// OKLCH 主题对齐的 Material 3 风格开关（52×32dp 轨道 + 动态滑块），
/// 避免 Android 12+ 壁纸动态取色与 Lanpath OKLCH 主题表面色冲突。
pub fn mobile_switch(
    test_id: &'static str,
    checked: impl Fn() -> bool + Clone + 'static,
    label: impl Fn() -> String + 'static,
    on_change: impl Fn(bool) + 'static,
) -> AnyElement {
    let checked_track = checked.clone();
    let checked_border = checked.clone();
    let checked_align = checked.clone();
    let checked_thumb_bg = checked.clone();
    let checked_thumb_w = checked.clone();
    let checked_thumb_h = checked.clone();
    base_switch()
        .test_id(test_id)
        .checked(checked)
        .accessibility_label(move || Some(SharedString::from(label())))
        .on_change(move |value: &bool| on_change(*value))
        .child(
            view()
                .flex_row()
                .items_center()
                .w(px(52.0))
                .h(px(32.0))
                .pl(move || if checked_align() { px(24.0) } else { px(5.0) })
                .rounded_full()
                .border(px(1.5))
                .border_color(move || {
                    if checked_border() {
                        theme().primary
                    } else {
                        theme().border
                    }
                })
                .bg(move || {
                    if checked_track() {
                        theme().primary
                    } else {
                        theme().muted
                    }
                })
                .child(
                    view()
                        .rounded_full()
                        .w(move || {
                            if checked_thumb_w() {
                                px(22.0)
                            } else {
                                px(18.0)
                            }
                        })
                        .h(move || {
                            if checked_thumb_h() {
                                px(22.0)
                            } else {
                                px(18.0)
                            }
                        })
                        .bg(move || {
                            if checked_thumb_bg() {
                                theme().primary_foreground
                            } else {
                                theme().muted_foreground
                            }
                        }),
                ),
        )
        .into_element()
}
