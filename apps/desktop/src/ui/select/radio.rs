use super::motion;
use nsh_base::{radio as base_radio, radio_group as base_radio_group, theme};
use nsh_core::prelude::*;

/// A named radio group with one Tab stop and arrow-key selection.
pub fn radio_group(label: impl Fn() -> String + 'static, children: impl IntoElement) -> AnyElement {
    base_radio_group()
        .accessibility_label(move || Some(SharedString::from(label())))
        .flex_col()
        .gap_2()
        .child(children)
        .into_element()
}

/// 单选行（标签在右，整行可点；hover/pressed/focus-visible 与可见选中
/// 圆点；`test_id` 供测试与自动化）。
pub fn radio_row(
    checked: impl Fn() -> bool + 'static,
    label: impl Fn() -> String + 'static,
    test_id: &'static str,
    on_select: impl Fn() + 'static,
) -> AnyElement {
    let is_checked = std::rc::Rc::new(checked);
    let checked_for_bg = is_checked.clone();
    let checked_for_prop = is_checked.clone();
    let checked_for_ring = is_checked.clone();
    let checked_for_dot = is_checked.clone();
    let reduced = crate::ui::prefs::prefs().reduced;
    base_radio()
        .test_id(test_id)
        .checked(move || checked_for_prop())
        .cursor(Cursor::Default)
        .min_h(px(40.0))
        .hit_slop(EdgeInsets::all(px(4.0)))
        .py(px(6.0))
        .px(px(8.0))
        .rounded(move || theme().radius)
        .bg(move || {
            if checked_for_bg() {
                theme().accent
            } else {
                theme().card.opacity(0.0)
            }
        })
        .transition_colors()
        .duration(move || motion::motion_duration(motion::INSTANT_MS, reduced.get()))
        .text_color(move || {
            if is_checked() {
                theme().accent_foreground
            } else {
                theme().foreground
            }
        })
        .hover(|s| {
            s.bg(move || theme().accent)
                .text_color(move || theme().accent_foreground)
        })
        .active(|s| {
            s.bg(move || {
                theme()
                    .color("accent-active")
                    .unwrap_or_else(|| theme().accent)
            })
            .text_color(move || {
                theme()
                    .color("accent-active-foreground")
                    .unwrap_or_else(|| theme().accent_foreground)
            })
        })
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .on_change(move |_: &bool| on_select())
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    view()
                        .size(px(16.0))
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .border(px(1.5))
                        .border_color(move || {
                            if checked_for_ring() {
                                theme().primary
                            } else {
                                theme().input
                            }
                        })
                        .bg(move || theme().card)
                        .child(when(
                            move || checked_for_dot(),
                            || {
                                view()
                                    .size(px(8.0))
                                    .rounded_full()
                                    .bg(move || theme().primary)
                            },
                        )),
                )
                .child(text(label).text_size(px(14.0))),
        )
        .into_element()
}
