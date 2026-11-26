use super::*;
use crate::ui::layout::{AlertTone, alert_banner};

pub(super) fn summary_problems(state: AppState, page: Signal<Page>) -> impl IntoElement {
    let subscription_error = state.subscription_error;
    let core_error = state.core_error;
    let subscriptions_page = page;
    let core_page = page;
    when(
        move || subscription_error.get().is_some() || core_error.get().is_some(),
        move || {
            alert_banner(
                AlertTone::Danger,
                view()
                    .flex_col()
                    .gap_2()
                    .child(
                        text(|| t!("overview.summary.problem_title"))
                            .text_size(px(13.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(move || theme().destructive),
                    )
                    .child(when(
                        move || subscription_error.get().is_some(),
                        move || {
                            text(move || {
                                subscription_error
                                    .get()
                                    .map(|error| app_state::subscription_error_line(&error))
                                    .unwrap_or_default()
                            })
                            .test_id("overview-subscription-error")
                            .text_size(px(12.5))
                            .text_color(move || theme().destructive)
                        },
                    ))
                    .child(when(
                        move || core_error.get().is_some(),
                        move || {
                            text(move || {
                                core_error
                                    .get()
                                    .map(|error| app_state::core_error_line(&error))
                                    .unwrap_or_default()
                            })
                            .test_id("overview-core-error")
                            .text_size(px(12.5))
                            .text_color(move || theme().destructive)
                        },
                    ))
                    .child(
                        view()
                            .flex_row()
                            .gap_2()
                            .child(
                                button(ButtonVariant::Outline)
                                    .size(ButtonSize::Sm)
                                    .test_id("overview-open-subscriptions")
                                    .label(|| t!("overview.subscription.manage"))
                                    .on_press(move || subscriptions_page.set(Page::Subscription)),
                            )
                            .child(
                                button(ButtonVariant::Outline)
                                    .size(ButtonSize::Sm)
                                    .test_id("overview-open-core")
                                    .label(|| t!("overview.core.choose"))
                                    .on_press(move || core_page.set(Page::Core)),
                            ),
                    ),
            )
        },
    )
}
