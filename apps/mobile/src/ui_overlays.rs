//! 移动端弹层与选择控件：原生 Portal 模态弹窗（`mobile_modal`）、下拉选择器（`mobile_select`）与全局 Toast。

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use nsh_base::{
    Anchor, ToastManager, ToastMotion, ToastOptions, ToastStackState, button,
    dialog as base_dialog, theme, toast, toast_stack,
};
use nsh_core::prelude::*;
use nsh_core::time::now;

use crate::ui_motion::{
    BASE_MS, ICON_CLOSE, INSTANT_MS, PRESS_SCALE_COMPACT, duration, vector_icon,
};

/// 移动端居中模态弹窗（通过 `nsh_base::dialog` 挂载到顶层弹层，脱离页面文档流，带原生入场动效）。
pub fn mobile_modal(
    test_id: impl Into<String>,
    title: impl Fn() -> String + 'static,
    on_close: impl Fn() + 'static,
    body: impl IntoElement,
    footer: Option<AnyElement>,
) -> AnyElement {
    let test_id = test_id.into();
    let close_id = format!("{test_id}-close");
    let title = Rc::new(title);
    let label_title = title.clone();
    let on_close: Rc<dyn Fn()> = Rc::new(on_close);
    let cancel_cb = on_close.clone();

    let enter = motion().entering(
        MotionSpec::new(KeyframeTiming::new(duration(BASE_MS)).easing(Easing::EaseOut))
            .values(MotionChannel::Opacity, [0.0, 1.0])
            .values(
                MotionChannel::Scale,
                [if reduce_motion() { 1.0 } else { 0.96 }, 1.0],
            )
            .values(
                MotionChannel::TranslateY,
                [if reduce_motion() { 0.0 } else { 8.0 }, 0.0],
            ),
    );

    let mut panel = view()
        .test_id(&test_id)
        .w(move || px((window().width.0 - 32.0).clamp(280.0, 420.0)))
        .max_h(move || px((window().height.0 - 96.0).max(260.0)))
        .flex_col()
        .rounded(crate::theme::panel_radius)
        .border(px(1.0))
        .border_color(move || theme().border.opacity(0.42_f32))
        .bg(move || theme().popover)
        .text_color(move || theme().popover_foreground)
        .shadow_xl()
        .bind_motion(&enter)
        .child(
            view()
                .flex_row()
                .flex_none()
                .items_center()
                .justify_between()
                .gap_2()
                .pl_4()
                .pr_3()
                .py_3()
                .border_b(px(1.0))
                .border_color(move || theme().border.opacity(0.32_f32))
                .child(
                    text(move || title())
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(17.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground)
                        .truncate(),
                )
                .child(
                    button()
                        .test_id(&close_id)
                        .accessibility_label(|| Some(SharedString::from(t!("common.close"))))
                        .on_press(move || on_close())
                        .size(px(36.0))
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
                        .child(vector_icon(ICON_CLOSE, 18.0, move || {
                            theme().muted_foreground
                        })),
                ),
        )
        .child(
            scroll()
                .flex_shrink(1.0_f32)
                .min_h(px(0.0))
                .child(view().flex_col().gap_3().p_4().child(body)),
        );

    if let Some(footer_el) = footer {
        panel = panel.child(
            view()
                .flex_none()
                .px_4()
                .py_3()
                .border_t(px(1.0))
                .border_color(move || theme().border.opacity(0.32_f32))
                .child(footer_el),
        );
    }

    base_dialog()
        .flex_1()
        .animation(ModalAnimation::None)
        .close_on_escape(true)
        .label(move || SharedString::from(label_title()))
        .on_cancel(move || cancel_cb())
        .child(
            view()
                .size_full()
                .flex_1()
                .items_center()
                .justify_center()
                .p_4()
                .bg(move || {
                    theme()
                        .color("modal-scrim")
                        .unwrap_or_else(|| rgba(0x00000088).into())
                })
                .child(panel),
        )
        .into_element()
}

/// 统一的 48dp 选择器触发框（供下拉选择与规则集/分组选择器共用）。
pub fn select_trigger_row(
    test_id: &'static str,
    display_text: impl Fn() -> String + 'static,
    is_placeholder: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    button()
        .test_id(test_id)
        .on_press(on_press)
        .w_full()
        .min_h(px(48.0))
        .px_3()
        .py_2()
        .rounded(move || theme().radius)
        .bg(move || theme().background)
        .border(px(1.0))
        .border_color(move || theme().border.opacity(0.55_f32))
        .transition_colors()
        .duration(move || duration(INSTANT_MS))
        .active(|s| s.bg(move || theme().accent.opacity(0.45_f32)))
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            text(display_text)
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(15.0))
                .text_color(move || {
                    if is_placeholder() {
                        theme().muted_foreground
                    } else {
                        theme().foreground
                    }
                })
                .truncate(),
        )
        .child(crate::ui_motion::vector_icon(
            nsh_icon_lucide::Lucide::ChevronDown,
            14.0,
            move || theme().muted_foreground,
        ))
        .into_element()
}

/// 移动端下拉选择器：常态显示紧凑触发框，点击弹出居中选项列表弹窗。
pub fn mobile_select(
    test_id: &'static str,
    title: impl Fn() -> String + Clone + 'static,
    placeholder: impl Fn() -> String + Clone + 'static,
    options: impl Fn() -> Vec<(String, String)> + Clone + 'static,
    selected: impl Fn() -> String + Clone + 'static,
    on_select: impl Fn(String) + 'static,
) -> AnyElement {
    let open = signal(false);
    let on_select: Rc<dyn Fn(String)> = Rc::new(on_select);

    let opts_for_label = options.clone();
    let sel_for_label = selected.clone();
    let ph_for_label = placeholder;
    let sel_for_ph = selected.clone();
    let opts_for_ph = options.clone();

    let display_text = move || {
        let cur = sel_for_label();
        let list = opts_for_label();
        if let Some((_, label)) = list.into_iter().find(|(val, _)| val == &cur) {
            label
        } else if cur.trim().is_empty() {
            ph_for_label()
        } else {
            cur
        }
    };
    let is_placeholder = move || {
        let cur = sel_for_ph();
        cur.trim().is_empty() && !opts_for_ph().iter().any(|(val, _)| val.is_empty())
    };

    view()
        .flex_col()
        .child(select_trigger_row(
            test_id,
            display_text,
            is_placeholder,
            move || {
                open.set(true);
                haptic(Haptic::Selection);
            },
        ))
        .child(when(
            move || open.get(),
            move || {
                let title_fn = title.clone();
                let opts_fn = options.clone();
                let sel_fn = selected.clone();
                let choose_cb = on_select.clone();
                let modal_id = format!("{test_id}-modal");
                let body = view().flex_col().gap_2().child(each(
                    opts_fn,
                    |(val, label): &(String, String)| format!("{val}:{label}"),
                    move |opt_sig, _| {
                        let (val, label) = opt_sig.get_untracked();
                        let val_check = val.clone();
                        let val_click = val.clone();
                        let sel_check = sel_fn.clone();
                        let cb = choose_cb.clone();
                        let opt_id = if val.is_empty() {
                            format!("{test_id}-opt-empty")
                        } else {
                            format!("{test_id}-opt-{val}")
                        };
                        let is_selected = move || sel_check() == val_check;
                        let is_sel_border = is_selected.clone();
                        let is_sel_fg = is_selected.clone();
                        let is_sel_mark = is_selected.clone();
                        button()
                            .test_id(&opt_id)
                            .on_press(move || {
                                cb(val_click.clone());
                                open.set(false);
                                haptic(Haptic::Selection);
                            })
                            .w_full()
                            .min_h(px(46.0))
                            .px_3()
                            .py_2()
                            .rounded(crate::theme::small_radius)
                            .bg(move || {
                                if is_selected() {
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
                                    theme().border.opacity(0.35_f32)
                                }
                            })
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                text(label)
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .text_size(px(14.5))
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
                            .child(when(is_sel_mark, || {
                                crate::ui_motion::vector_icon(
                                    nsh_icon_lucide::Lucide::Check,
                                    15.0,
                                    move || theme().primary,
                                )
                            }))
                    },
                ));
                mobile_modal(modal_id, title_fn, move || open.set(false), body, None)
            },
        ))
        .into_element()
}

#[derive(Default)]
struct ToastBus {
    revision: Option<Signal<u64>>,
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
    notify_toasts();
}

// 在释放总线借用后通知视图，允许同步读取新快照。
fn notify_toasts() {
    if let Some(revision) = with_toast_bus(|bus| bus.revision) {
        revision.set(revision.get_untracked().wrapping_add(1));
    }
}

/// 空栈时卸载浮层及其定时器，下一条消息通过 revision 唤醒。
pub fn toast_host() -> AnyElement {
    let revision = signal(0_u64);
    with_toast_bus(|bus| {
        bus.manager
            .get_or_insert_with(|| ToastManager::new(ToastMotion::sonner()));
        bus.revision = Some(revision);
    });
    cleanup(|| with_toast_bus(|bus| *bus = ToastBus::default()));
    let state = ToastStackState::new();
    let shown = computed(move || {
        let _ = revision.get();
        with_toast_bus(|bus| {
            bus.manager.as_ref().map_or_else(Vec::new, |m| {
                m.visible(3)
                    .map(|(id, text, status)| (*id, text.clone(), status))
                    .collect()
            })
        })
    });
    when(
        move || !shown.with(Vec::is_empty),
        move || {
            set_interval(Duration::from_millis(60), move || {
                let changed = with_toast_bus(|bus| {
                    bus.manager
                        .as_mut()
                        .is_some_and(|manager| manager.advance(now(), state.is_expanded()).changed)
                });
                if changed {
                    notify_toasts();
                }
            });
            view()
                .test_id("mobile-toast-overlay")
                .absolute()
                .left(px(16.0))
                .right(px(16.0))
                .bottom(move || px(98.0) + safe_area().bottom)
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
                                        notify_toasts();
                                    })
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .rounded(crate::theme::panel_radius)
                                    .px_4()
                                    .py_3()
                                    .bg(move || theme().popover)
                                    .text_color(move || theme().popover_foreground)
                                    .border(px(1.0))
                                    .border_color(move || theme().border.opacity(0.45_f32))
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
