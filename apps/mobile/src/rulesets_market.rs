//! 精选社区规则集市场卡片（MetaCubeX `meta-rules-dat@sing`）。

use lanpath_client::rulesets::{
    MarketMirror, MarketRuleSetSpec, RuleSetEntry, RuleSetRemoteState, RuleSetSource,
    market_catalog,
};
use nsh_base::theme;
use nsh_core::prelude::*;
use uuid::Uuid;

use crate::app_state::MobileState;
use crate::rulesets_view::{RuleSetsUiState, append_and_persist, unix_now};
use crate::theme::AppLanguage;
use crate::ui::{card, secondary_button, segment_chip};

pub fn market_card(app: MobileState, ui: RuleSetsUiState) -> impl IntoElement {
    let specs: Vec<MarketRuleSetSpec> = market_catalog().iter().copied().take(12).collect();
    card()
        .test_id("mobile-ruleset-market")
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    text(|| t!("more.rulesets.market_title"))
                        .text_size(px(16.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(secondary_button(
                    "mobile-ruleset-market-close",
                    || t!("common.close"),
                    || false,
                    move || ui.market_open.set(false),
                )),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(segment_chip(
                    "mobile-ruleset-mirror-jsdelivr",
                    move || ui.mirror.get() == MarketMirror::JsDelivr,
                    || "jsDelivr".into(),
                    move || ui.mirror.set(MarketMirror::JsDelivr),
                )))
                .child(view().flex_1().child(segment_chip(
                    "mobile-ruleset-mirror-github",
                    move || ui.mirror.get() == MarketMirror::GitHubRaw,
                    || "GitHub Raw".into(),
                    move || ui.mirror.set(MarketMirror::GitHubRaw),
                ))),
        )
        .child(
            view()
                .flex_col()
                .gap_2()
                .children(specs.into_iter().map(move |spec| {
                    let already = move || ui.items.get().iter().any(|e| e.tag == spec.tag);
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .p_3()
                        .rounded(px(10.0))
                        .bg(move || theme().background)
                        .border(px(1.0))
                        .border_color(move || theme().border)
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex_col()
                                .gap_1()
                                .child(
                                    text(move || {
                                        if app.prefs.get().language == AppLanguage::ZhCn {
                                            format!("{} ({})", spec.name_zh, spec.tag)
                                        } else {
                                            format!("{} ({})", spec.name_en, spec.tag)
                                        }
                                    })
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(move || theme().foreground),
                                )
                                .child(
                                    text(move || {
                                        if app.prefs.get().language == AppLanguage::ZhCn {
                                            spec.description_zh.to_owned()
                                        } else {
                                            spec.description_en.to_owned()
                                        }
                                    })
                                    .text_size(px(12.5))
                                    .text_color(move || theme().muted_foreground),
                                ),
                        )
                        .child(secondary_button(
                            "mobile-ruleset-market-add",
                            move || {
                                if already() {
                                    t!("more.rulesets.installed")
                                } else {
                                    t!("more.rulesets.install")
                                }
                            },
                            already,
                            move || install_from_market(app, ui, spec),
                        ))
                })),
        )
}

fn install_from_market(app: MobileState, ui: RuleSetsUiState, spec: MarketRuleSetSpec) {
    let name = if app.prefs.get().language == AppLanguage::ZhCn {
        spec.name_zh.to_owned()
    } else {
        spec.name_en.to_owned()
    };
    let entry = RuleSetEntry {
        id: Uuid::new_v4().to_string(),
        tag: spec.tag.to_owned(),
        name,
        category: spec.category.to_owned(),
        source: RuleSetSource::Remote {
            url: spec.url_for_mirror(ui.mirror.get()),
            format: spec.format,
        },
        remote_state: RuleSetRemoteState::default(),
        created_at: unix_now(),
    };
    append_and_persist(app, ui, entry, false);
}
