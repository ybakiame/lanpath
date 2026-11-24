//! 移动端 NSH 通用组件：遵循 DESIGN.md §9（正文 16sp、辅助 14sp、触控目标 ≥ 48dp）。

use std::cell::{Cell, RefCell};
use std::time::Duration;

use nsh_base::{
    Anchor, ToastManager, ToastMotion, ToastOptions, ToastStackState, ToastTransitionStatus,
    button, input, switch as base_switch, theme, toast, toast_stack,
};
use nsh_core::prelude::*;
use nsh_core::time::now;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Success,
    Warning,
    Danger,
    Primary,
}

/// 移动端卡片容器。
pub fn card() -> View {
    view()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded(px(14.0))
        .bg(move || theme().card)
        .border(px(1.0))
        .border_color(move || theme().border)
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

/// 按延迟区间着色的节点延迟徽章（<150ms 绿 / ≤450ms 琥珀 / >450ms 或超时红 / 未测灰）。
pub fn delay_pill(delay: impl Fn() -> Option<Option<u16>> + Clone + 'static) -> AnyElement {
    let d_bg = delay.clone();
    let d_fg = delay.clone();
    let bg = move || match d_bg() {
        Some(Some(ms)) if ms < 150 => theme().color("success").unwrap_or(theme().primary),
        Some(Some(ms)) if ms <= 450 => theme().color("warning").unwrap_or(theme().secondary),
        Some(_) => theme().destructive,
        None => theme().secondary,
    };
    let fg = move || match d_fg() {
        Some(Some(ms)) if ms < 150 => theme()
            .color("success-foreground")
            .unwrap_or(theme().primary_foreground),
        Some(Some(ms)) if ms <= 450 => theme()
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
        .rounded_full()
        .bg(bg)
        .child(
            text(move || match delay() {
                Some(Some(ms)) => format!("{ms} ms"),
                Some(None) => t!("proxies.timeout"),
                None => "—".into(),
            })
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg),
        )
        .into_element()
}

/// 主按钮（最小高度 48dp，适合移动端主操作）。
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
        .rounded(px(12.0))
        .bg(move || theme().primary)
        .opacity(move || if disabled_op() { 0.42_f32 } else { 1.0_f32 })
        .child(
            text(label)
                .text_size(px(16.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().primary_foreground),
        )
        .into_element()
}

/// 次按钮（最小高度 48dp）。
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
        .rounded(px(12.0))
        .bg(move || theme().secondary)
        .border(px(1.0))
        .border_color(move || theme().border)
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
        .rounded(px(12.0))
        .bg(move || theme().destructive)
        .opacity(move || if disabled_op() { 0.42_f32 } else { 1.0_f32 })
        .child(
            text(label)
                .text_size(px(16.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    theme()
                        .color("destructive-foreground")
                        .unwrap_or(theme().primary_foreground)
                }),
        )
        .into_element()
}

/// 分段切换/筛选标签按钮（最小高度 44dp）。
pub fn segment_chip(
    test_id: &'static str,
    selected: impl Fn() -> bool + Clone + 'static,
    label: impl Fn() -> String + 'static,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    let selected_bg = selected.clone();
    button()
        .test_id(test_id)
        .on_press(on_press)
        .flex_row()
        .items_center()
        .justify_center()
        .min_h(px(44.0))
        .px_3()
        .py_2()
        .rounded(px(10.0))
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
        .rounded(px(10.0))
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
        .rounded(px(10.0))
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

#[derive(Default)]
struct ToastBus {
    manager: Option<ToastManager<u64, SharedString>>,
    next_id: Cell<u64>,
}

thread_local! {
    static TOAST_BUS: RefCell<ToastBus> = RefCell::new(ToastBus::default());
}

fn with_toast_bus<R>(f: impl FnOnce(&mut ToastBus) -> R) -> R {
    TOAST_BUS.with(|bus| f(&mut bus.borrow_mut()))
}

/// 发送一条全局 Toast 通知（4 秒自动消失）。
pub fn show_toast(message: impl Into<SharedString>) {
    with_toast_bus(|bus| {
        let manager = bus
            .manager
            .get_or_insert_with(|| ToastManager::new(ToastMotion::sonner()));
        let id = bus.next_id.get().wrapping_add(1).max(1);
        bus.next_id.set(id);
        manager.push(
            id,
            message.into(),
            ToastOptions::timeout(Some(Duration::from_secs(4))),
            now(),
        );
    });
}

/// 全局 Toast 浮层宿主：显示在底部导航栏之上，空栈时不拦截触摸。
pub fn toast_host() -> AnyElement {
    with_toast_bus(|bus| bus.manager = Some(ToastManager::new(ToastMotion::sonner())));
    let shown = signal(Vec::<(u64, SharedString, ToastTransitionStatus)>::new());
    let state = ToastStackState::new();
    let sync = move || {
        shown.set(with_toast_bus(|bus| {
            bus.manager.as_ref().map_or_else(Vec::new, |m| {
                m.visible(3)
                    .map(|(id, text, status)| (*id, text.clone(), status))
                    .collect()
            })
        }));
    };
    set_interval(Duration::from_millis(60), move || {
        let changed = with_toast_bus(|bus| match bus.manager.as_mut() {
            Some(manager) => manager.advance(now(), state.is_expanded()).changed,
            None => false,
        });
        if changed {
            sync();
        }
    });
    when(
        move || !shown.get().is_empty(),
        move || {
            view()
                .test_id("mobile-toast-overlay")
                .absolute()
                .left(px(16.0))
                .right(px(16.0))
                .bottom(move || px(88.0) + safe_area().bottom)
                .z_index(1000)
                .child(
                    toast_stack()
                        .placement(Anchor::BottomCenter)
                        .state(state)
                        .w_full()
                        .child(each(
                            shown,
                            |(id, _, _)| *id,
                            move |item, _| {
                                let id = move || item.get().0;
                                toast()
                                    .transition_status(move || item.get().2)
                                    .accessibility_label(move || Some(item.get().1))
                                    .on_dismiss_request(move || {
                                        with_toast_bus(|bus| {
                                            if let Some(manager) = bus.manager.as_mut() {
                                                manager.dismiss(&id(), now());
                                            }
                                        });
                                    })
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .rounded(px(12.0))
                                    .px_4()
                                    .py_3()
                                    .bg(move || theme().popover)
                                    .text_color(move || theme().popover_foreground)
                                    .border(px(1.0))
                                    .border_color(move || theme().border)
                                    .shadow_lg()
                                    .child(
                                        view()
                                            .size(px(8.0))
                                            .flex_none()
                                            .rounded_full()
                                            .bg(move || theme().primary),
                                    )
                                    .child(
                                        text(move || item.get().1)
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .text_size(px(14.0)),
                                    )
                            },
                        )),
                )
        },
    )
    .into_element()
}
