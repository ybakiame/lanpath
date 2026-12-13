//! 语义滑块：`nsh_base::slider` 的薄封装，轨道、进度段与圆形拇指全部由语义
//! token 驱动，支持键盘方向键调节与禁用降对比反馈。

use std::rc::Rc;

use nsh_base::theme;
use nsh_core::prelude::*;

/// 水平数值滑块：拖动触发 `on_change`，松手/按键确认触发 `on_change_end`。
#[allow(clippy::too_many_arguments)]
pub fn slider(
    value: impl Fn() -> f64 + 'static,
    min: f64,
    max: f64,
    step: f64,
    disabled: impl Fn() -> bool + 'static,
    label: impl Fn() -> String + 'static,
    test_id: &'static str,
    on_change: impl Fn(f64) + 'static,
    on_change_end: impl Fn(f64) + 'static,
) -> AnyElement {
    let disabled = Rc::new(disabled);
    let container_disabled = disabled.clone();
    let reduced = super::prefs::prefs().reduced;
    view()
        .test_id(test_id)
        .flex_1()
        .min_w(px(140.0))
        .style_when(move || container_disabled(), |s| s.opacity(0.45))
        .child(shared_ui::slider(
            (min, max, step),
            value,
            move || disabled(),
            move || label().into(),
            on_change,
            on_change_end,
            shared_ui::SliderStyle {
                colors: || {
                    let p = theme();
                    shared_ui::SliderColors {
                        track: p.muted,
                        border: p.border,
                        primary: p.primary,
                        thumb: p.card,
                    }
                },
                thickness: 6.0,
                duration: move || {
                    super::motion::motion_duration(super::motion::INSTANT_MS, reduced.get())
                },
            },
        ))
        .into_element()
}
