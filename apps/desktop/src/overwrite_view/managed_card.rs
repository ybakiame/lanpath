//! 跨核心受管入站端口与控制 API 卡片（持久化在 `app.toml` `[client]`）。
//!
//! 明确说明 `inbounds`（仅限 127.0.0.1 mixed）与 `experimental.clash_api` 由应用
//! 受管注入，供 sing-box / 系统代理守护 / 诊断共用，避免切片改坏端口契约。

use nsh_base::theme;
use nsh_core::prelude::*;

use super::state::OverwriteState;
use crate::ui::button::{ButtonSize, ButtonVariant, button};
use crate::ui::icon::{Icon, Tone, icon};
use crate::ui::input::{field, input};
use crate::ui::layout::{SurfaceLevel, section_title, surface};
use crate::ui::select::switch_labeled;

pub(super) fn managed_bindings_card(state: OverwriteState) -> impl IntoElement {
    let mixed_port = state.mixed_port;
    let clash_enabled = state.clash_api_enabled;
    let clash_port = state.clash_api_port;
    let clash_secret = state.clash_api_secret;
    let revealed = signal(false);
    let secret_input = move || {
        input(clash_secret)
            .test_id("overwrite-clash-api-secret")
            .accessible_name(|| t!("overwrite.bindings.clash_api_secret"))
            .placeholder(|| t!("overwrite.bindings.secret_placeholder"))
            .invalid(move || clash_secret.with(|v| v.trim().is_empty()))
            .on_change(move |v| clash_secret.set(v))
    };

    surface(SurfaceLevel::Card)
        .p_5()
        .flex_col()
        .gap_4()
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(icon(Icon::Port, Tone::Primary))
                        .child(section_title(|| t!("overwrite.bindings.title"))),
                )
                .child(crate::ui::badge(crate::ui::BadgeVariant::Outline, || {
                    t!("overwrite.bindings.scope_badge")
                })),
        )
        .child(
            text(|| t!("overwrite.bindings.hint"))
                .text_size(px(12.5))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_start()
                .gap_4()
                .child(
                    view().w(px(176.0)).child(
                        field()
                            .label(|| t!("overwrite.bindings.mixed_port"))
                            .control(
                                input(mixed_port)
                                    .test_id("overwrite-mixed-port")
                                    .accessible_name(|| t!("overwrite.bindings.mixed_port"))
                                    .placeholder(|| "17899".into())
                                    .on_change(move |v| mixed_port.set(v)),
                            ),
                    ),
                )
                .child(
                    view()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            text(|| t!("overwrite.bindings.clash_api_enabled"))
                                .text_size(px(12.0))
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            view()
                                .h(px(36.0))
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .test_id("overwrite-clash-api-enabled")
                                .child(switch_labeled(
                                    move || clash_enabled.get(),
                                    || t!("overwrite.bindings.clash_api_enabled").into(),
                                    move |enabled| clash_enabled.set(enabled),
                                )),
                        ),
                )
                .child(
                    view().w(px(176.0)).child(
                        field()
                            .label(|| t!("overwrite.bindings.clash_api_port"))
                            .control(
                                input(clash_port)
                                    .test_id("overwrite-clash-api-port")
                                    .accessible_name(|| t!("overwrite.bindings.clash_api_port"))
                                    .placeholder(|| "19090".into())
                                    .disabled(move || !clash_enabled.get())
                                    .on_change(move |v| clash_port.set(v)),
                            ),
                    ),
                ),
        )
        .child(
            field()
                .label(|| t!("overwrite.bindings.clash_api_secret"))
                .error(move || {
                    clash_secret
                        .with(|v| v.trim().is_empty())
                        .then(|| t!("overwrite.bindings.secret_required"))
                })
                .control(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(
                            view().flex_1().min_w(px(180.)).child(
                                when(move || revealed.get(), secret_input)
                                    .otherwise(move || secret_input().masked()),
                            ),
                        )
                        .child(
                            button(ButtonVariant::Outline)
                                .size(ButtonSize::Md)
                                .test_id("overwrite-toggle-secret")
                                .label(move || {
                                    if revealed.get() {
                                        t!("overwrite.bindings.hide_secret")
                                    } else {
                                        t!("overwrite.bindings.show_secret")
                                    }
                                })
                                .on_press(move || revealed.set(!revealed.get())),
                        )
                        .child(
                            button(ButtonVariant::Outline)
                                .size(ButtonSize::Md)
                                .test_id("overwrite-generate-secret")
                                .label(|| t!("overwrite.bindings.generate_secret"))
                                .on_press(move || {
                                    revealed.set(false);
                                    clash_secret.set(crate::storage_init::generate_clash_secret())
                                }),
                        ),
                ),
        )
}
