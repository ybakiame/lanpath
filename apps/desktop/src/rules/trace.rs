//! 从已保存设置生成离线分流预估，运行中连接单独展示。
mod probe;
#[cfg(test)]
mod tests;
use super::Rules;
use lanpath_client::rules::trace::Plan;
pub(crate) use lanpath_client::rules::trace::{RuleTrace, conflict_count};
use lanpath_client::{
    LocalRule,
    rulesets::RuleSetStore,
    singbox_overwrite::{SingboxOverwriteStore, SingboxSliceKind},
};
use lanpath_common::LanpathResult;
use serde_json::Value;
use std::time::Duration;

impl Rules {
    fn policy_unlocked(&self) -> LanpathResult<(Vec<LocalRule>, Value)> {
        let store = SingboxOverwriteStore::new(self.root.path().to_owned());
        let mut config = store.load_value(SingboxSliceKind::Route)?;
        config["dns"] = store.load_value(SingboxSliceKind::Dns)?["dns"].clone();
        Ok((self.read_unlocked()?, config))
    }

    pub(crate) fn policy(&self) -> LanpathResult<(Vec<LocalRule>, Value)> {
        let _guard = self.root.business_guard();
        self.policy_unlocked()
    }

    pub(crate) async fn inspect(&self, target: String) -> LanpathResult<RuleTrace> {
        let root = self.root.path();
        let _activity = self.root.activity().read().await;
        let (plan, settings, manifest) = {
            let _guard = self.root.business_guard();
            let (local, config) = self.policy_unlocked()?;
            let manifest = RuleSetStore::new(root.to_owned()).load_manifest()?;
            let mut plan = Plan::new(&local, config, &manifest.groups);
            super::dns::align(&mut plan.config, &manifest.items)?;
            (
                plan,
                crate::request_settings::load_request_config(root)?,
                manifest,
            )
        };

        let mut hits = plan.local_hits(&manifest, &target);
        let remaining = plan.remaining(&hits);
        hits.extend(probe::lookup(root, &settings, &manifest.items, &remaining, &target).await);
        let live = if let Some(runtime) = crate::core_runtime::CoreRuntime::cached(root) {
            tokio::time::timeout(Duration::from_secs(2), runtime.active_connections())
                .await
                .ok()
                .flatten()
                .and_then(|list| {
                    list.connections
                        .into_iter()
                        .filter(|c| {
                            c.target.eq_ignore_ascii_case(&target)
                                || c.host.eq_ignore_ascii_case(&target)
                        })
                        .max_by_key(|c| c.start)
                })
                .map(|c| {
                    [c.rule, c.rule_payload, c.outbound]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · ")
                })
        } else {
            None
        };

        let mut trace = plan.inspect(&manifest, target, settings.normalized_rule_mode(), &hits);
        trace.live = live;
        Ok(trace)
    }
}
#[cfg(test)]
use {
    lanpath_client::rules::trace::{Decision, decide},
    serde_json::json,
    std::collections::HashMap,
};
#[cfg(test)]
pub(super) fn local(rules: &[LocalRule], target: &str) -> Decision {
    let plan = Plan::new(rules, json!({"route":{"rules":[]}}), &[]);
    decide(&plan.config["route"], target, "rule", &HashMap::new())
}
