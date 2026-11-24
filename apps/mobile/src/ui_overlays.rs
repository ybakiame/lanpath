//! 移动端弹层与选择控件：原生 Portal 模态弹窗（`mobile_modal`）与下拉选择器（`mobile_select`）。

use std::rc::Rc;

use nsh_base::{button, dialog as base_dialog, theme};
use nsh_core::prelude::*;

/// 移动端居中模态弹窗（通过 `nsh_base::dialog` 挂载到顶层弹层，脱离页面文档流）。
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

    let mut panel = view()
        .test_id(&test_id)
        .w(move || px((window().width.0 - 32.0).clamp(280.0, 420.0)))
        .max_h(move || px((window().height.0 - 96.0).max(260.0)))
        .flex_col()
        .rounded(px(16.0))
        .border(px(1.0))
        .border_color(move || theme().border)
        .bg(move || theme().card)
        .text_color(move || theme().foreground)
        .shadow_xl()
        .child(
            view()
                .flex_row()
                .flex_none()
                .items_center()
                .justify_between()
                .gap_2()
                .px_4()
                .py_3()
                .border_b(px(1.0))
                .border_color(move || theme().border)
                .child(
                    text(move || title())
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(17.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(
                    button()
                        .test_id(&close_id)
                        .on_press(move || on_close())
                        .min_h(px(34.0))
                        .px_3()
                        .py(px(6.0))
                        .rounded(px(8.0))
                        .bg(move || theme().secondary)
                        .items_center()
                        .justify_center()
                        .child(
                            text(|| t!("common.close"))
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().secondary_foreground),
                        ),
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
                .border_color(move || theme().border)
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
        .rounded(px(10.0))
        .bg(move || theme().background)
        .border(px(1.0))
        .border_color(move || theme().input)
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
        .child(
            text("▾")
                .text_size(px(14.0))
                .text_color(move || theme().muted_foreground),
        )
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
                            .rounded(px(10.0))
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
                                    theme().border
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
                                text("✓")
                                    .text_size(px(15.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(move || theme().primary)
                            }))
                    },
                ));
                mobile_modal(modal_id, title_fn, move || open.set(false), body, None)
            },
        ))
        .into_element()
}
