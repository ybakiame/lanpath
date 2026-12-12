//! 新增订阅对话框。校验失败保留草稿，提交后刷新已保存的订阅。
use nsh_base::theme;
use nsh_core::prelude::*;

use super::SubscriptionPageState;
use crate::ui::button::{ButtonSize, ButtonVariant, button};
use crate::ui::input;

pub(super) fn add_dialog(
    state: SubscriptionPageState,
    open: Signal<bool>,
    owner: Owner,
) -> AnyElement {
    let name = state.draft_name;
    let url = state.draft_url;
    let ua = state.draft_user_agent;
    let error = state.form_error;
    let confirm = signal(false);
    let focus = element_ref();
    let close = move || {
        name.set(String::new());
        url.set(String::new());
        ua.set(String::new());
        error.set(None);
        confirm.set(false);
        open.set(false);
    };
    let cancel = move || {
        if name.get().is_empty() && url.get().is_empty() && ua.get().is_empty() {
            close()
        } else {
            confirm.set(true)
        }
    };
    let submit = move || {
        if open.get() && !confirm.get() && run_add(&state, owner, name.get(), url.get(), ua.get()) {
            state.search.set(String::new());
            close();
        }
    };
    let body = scroll().flex_1().min_h(px(0.)).child(
        view()
            .flex_col()
            .gap_4()
            .child(field_input(
                "subscription-name",
                name,
                submit.clone(),
                || t!("subscription.name_placeholder"),
                focus,
            ))
            .child(field_input(
                "subscription-url",
                url,
                submit.clone(),
                || t!("subscription.url_placeholder"),
                element_ref(),
            ))
            .child(field_input(
                "subscription-user-agent",
                ua,
                submit.clone(),
                || t!("subscription.ua_placeholder"),
                element_ref(),
            ))
            .child(when(
                move || error.get().is_some(),
                move || {
                    text(move || error.get().unwrap_or_default())
                        .text_color(move || theme().destructive)
                },
            )),
    );
    let footer = view()
        .flex_row()
        .justify_end()
        .gap_2()
        .child(
            button(ButtonVariant::Outline)
                .size(ButtonSize::Md)
                .test_id("subscription-add-cancel")
                .label(|| t!("common.cancel"))
                .on_press(cancel),
        )
        .child(
            button(ButtonVariant::Primary)
                .size(ButtonSize::Md)
                .test_id("subscription-add-submit")
                .label(|| t!("subscription.open_add"))
                .on_press(submit),
        );
    view()
        .test_id("subscription-add-dialog")
        .child(crate::ui::dialog::sized_form(
            || t!("subscription.add"),
            (480., 432.),
            focus,
            cancel,
            body,
            footer,
        ))
        .child(
            crate::ui::confirm_dialog(move || confirm.get())
                .test_id("subscription-add-discard")
                .title(|| t!("subscription.discard_title"))
                .description(|| t!("subscription.discard_description"))
                .destructive()
                .confirm_label(|| t!("subscription.discard_confirm"))
                .cancel_label(|| t!("subscription.discard_cancel"))
                .on_cancel(move || confirm.set(false))
                .on_confirm(close),
        )
        .into_element()
}

fn field_input(
    test_id: &'static str,
    value: Signal<String>,
    submit: impl Fn() + 'static,
    placeholder: impl Fn() -> String + 'static,
    focus: ElementRef,
) -> impl IntoElement {
    let on_change = move |text: String| value.set(text);
    let label = std::rc::Rc::new(placeholder);
    let accessible = label.clone();
    input::field().label(move || label()).control(
        input::input(value)
            .element_ref(focus)
            .test_id(test_id)
            .accessible_name(move || accessible())
            .on_change(on_change)
            .on_submit(submit),
    )
}

/// 同步校验并新增（业务层互斥，刷新在途也可安全新增）；成功后由调用方
/// 清空表单，页面接着自动刷新。返回是否新增成功。
fn run_add(
    state: &SubscriptionPageState,
    owner: Owner,
    name: String,
    url: String,
    user_agent: String,
) -> bool {
    let Some(service) = state.service.clone() else {
        state
            .form_error
            .set(Some(t!("subscription.root_unavailable")));
        return false;
    };
    match service.add(&name, &url, Some(&user_agent)) {
        Ok(subscription) => {
            state.form_error.set(None);
            state.reload();
            owner.run(|| {
                let started = super::spawn_refresh(state.clone(), subscription.id);
                state.post_notice(if started {
                    t!("subscription.adding_refreshing")
                } else {
                    t!("subscription.added_refresh_busy")
                });
            });
            true
        }
        Err(error) => {
            state.form_error.set(Some(t!(
                "subscription.add_failed",
                error = error.to_string()
            )));
            false
        }
    }
}

pub(super) fn add_card(open: Signal<bool>) -> AnyElement {
    use crate::ui::icon::{Icon, Tone, icon_sized};
    nsh_base::button()
        .test_id("subscription-open-add")
        .accessibility_label(t!("subscription.add"))
        .w_full()
        .flex_1()
        .min_w(px(0.))
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .rounded(move || {
            theme()
                .number("radius-lg")
                .map(px)
                .unwrap_or(theme().radius)
        })
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().card)
        .hover(|s| {
            s.bg(theme().primary.opacity(0.09))
                .border_color(theme().primary)
        })
        .on_press(move || open.set(true))
        .child(icon_sized(Icon::Plus, Tone::Primary, 24.))
        .child(text(|| t!("subscription.add")).text_color(move || theme().primary))
        .into_element()
}
