//! The VPN and the offline check use the same rule order and Android DNS policy.
use crate::{platform::current_platform, storage, vpn_service::mobile_panel_features};
use lanpath_client::{
    PanelFeatures, apply_panel_features, clash_get_connections,
    rules::{
        dns, load_rules, normalize_singbox_ports,
        trace::{Plan, RuleTrace},
    },
    rulesets::{RuleSetFormat, RuleSetManifest, RuleSetStore},
    singbox_overwrite::SingboxOverwriteStore,
};
use lanpath_common::{LanpathError, LanpathResult};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

pub(crate) fn prepare(
    root: &Path,
    value: Value,
    features: &PanelFeatures,
    offline: bool,
) -> LanpathResult<(Plan, RuleSetManifest)> {
    let (local, manifest) = {
        let _guard = storage::lock();
        (
            load_rules(root)?,
            RuleSetStore::new(root.to_owned()).load_manifest()?,
        )
    };
    let mut plan = Plan::new(&local, value, &manifest.groups);
    normalize_singbox_ports(&mut plan.config);
    // Keep the saved rule numbers in diagnostic messages, excluding the TUN machinery.
    let saved = offline.then(|| plan.config["route"].clone());
    apply_panel_features(&mut plan.config, features);
    if let Some(route) = saved {
        plan.config["route"] = route;
    }
    dns::align_mobile(&mut plan.config, &manifest.items, features.dns_mode)?;
    Ok((plan, manifest))
}

fn offline_check(root: &Path, target: String) -> LanpathResult<RuleTrace> {
    let config = storage::load_config(root)?;
    let slices = SingboxOverwriteStore::new(root.to_owned()).load_bundle_resilient();
    if !slices.warnings.is_empty() {
        return Err(LanpathError::Config(slices.warnings.join("\n")));
    }
    let features = mobile_panel_features(root, &slices, &config);
    let mut value = slices.route;
    value["dns"] = slices.dns["dns"].clone();
    value["outbounds"] = slices.outbounds["outbounds"].clone();
    let (plan, manifest) = prepare(root, value, &features, true)?;
    let mut hits = plan.local_hits(&manifest, &target);
    let needed = plan.remaining(&hits);
    let store = RuleSetStore::new(root.to_owned());
    let platform = current_platform();
    for entry in manifest.items.iter().filter(|e| needed.contains(&e.tag)) {
        let format = entry.file_format();
        let file = store.backing_file_path(&entry.id, format);
        if file.parent() != Some(store.files_dir().as_path()) || file.is_symlink() {
            continue;
        }
        if let Ok(bytes) = std::fs::read(file)
            && let Some(hit) =
                platform.match_rule_set(&bytes, format == RuleSetFormat::Binary, &target)
        {
            hits.insert(entry.tag.clone(), hit);
        }
    }
    Ok(plan.inspect(&manifest, target, config.normalized_rule_mode(), &hits))
}

pub(crate) async fn inspect(root: PathBuf, target: String) -> LanpathResult<RuleTrace> {
    let check_root = root.clone();
    let mut trace = tokio::task::spawn_blocking(move || offline_check(&check_root, target))
        .await
        .map_err(|e| LanpathError::Client(e.to_string()))??;
    if current_platform().vpn_status().running {
        let cfg = storage::load_config(&root)?;
        if let Ok(Ok(conns)) = tokio::time::timeout(
            Duration::from_secs(2),
            clash_get_connections(cfg.clash_api_port, &cfg.clash_api_secret),
        )
        .await
        {
            trace.live = conns
                .into_iter()
                .filter(|c| {
                    c.target.eq_ignore_ascii_case(&trace.target)
                        || c.host.eq_ignore_ascii_case(&trace.target)
                })
                .max_by_key(|c| c.start)
                .map(|c| {
                    [c.rule, c.rule_payload, c.outbound]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · ")
                });
        }
    }
    Ok(trace)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lanpath_client::{
        rules::{builtins, syntax::parse_lines, trace::decide},
        singbox_overwrite::SingboxSliceKind,
    };
    use serde_json::json;
    use std::collections::HashMap;

    #[test]
    fn direct_and_block_use_local_policy_without_a_subscription() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        storage::ensure_initialized(root).unwrap();
        builtins::insert(
            root,
            5,
            parse_lines(
                "suffix kimi.com -> direct\ndomain ads.example -> block\nport 443 -> direct",
            )
            .unwrap(),
            true,
        )
        .unwrap();
        for (host, route, dns) in [
            ("www.kimi.com", "direct", "local"),
            ("ads.example", "reject", "reject"),
        ] {
            let trace = offline_check(root, host.into()).unwrap();
            assert_eq!(trace.route.via, route);
            assert_eq!(trace.dns.via, dns);
            assert_eq!(trace.dns.uncertain, 0);
        }
        assert_eq!(
            offline_check(root, "notkimi.com".into()).unwrap().dns.via,
            "proxy"
        );
        let store = SingboxOverwriteStore::new(root.to_owned());
        let mut custom = store.load_value(SingboxSliceKind::Dns).unwrap();
        custom["dns"]["rules"] = json!([{"domain":"www.kimi.com","server":"proxy"}]);
        store.save_value(SingboxSliceKind::Dns, &custom).unwrap();
        let trace = offline_check(root, "www.kimi.com".into()).unwrap();
        assert_eq!(trace.dns.via, "proxy");
        assert_eq!(trace.route.via, "direct");
    }

    #[test]
    fn overlapping_default_files_report_the_winner_and_only_the_matching_domain() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        storage::ensure_initialized(root).unwrap();
        builtins::insert(
            root,
            5,
            parse_lines(
                "suffix cn -> direct\nsuffix elsewhere.org -> direct\ndomain overlap.cn -> proxy",
            )
            .unwrap(),
            false,
        )
        .unwrap();
        let trace = offline_check(root, "overlap.cn".into()).unwrap();
        assert_eq!(trace.warnings, [(1, 2, false)]);
        assert_eq!(trace.dns.matched, "domain_suffix · cn");
        assert_eq!(trace.route.via, "direct");
        assert!(
            offline_check(root, "different.cn".into())
                .unwrap()
                .warnings
                .is_empty()
        );
    }

    #[test]
    fn fakeip_keeps_non_cn_a_queries_and_mode_precedence() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        storage::ensure_initialized(root).unwrap();
        let mut cfg = storage::load_config(root).unwrap();
        cfg.dns_fakeip_enabled = true;
        let bundle = SingboxOverwriteStore::new(root.to_owned()).load_bundle_resilient();
        let features = mobile_panel_features(root, &bundle, &cfg);
        let mut value = bundle.route.clone();
        value["route"]["rules"] = json!([{"domain":"force.example","outbound":"proxy"},{"domain_suffix":"example","outbound":"direct"}]);
        value["outbounds"] = bundle.outbounds["outbounds"].clone();
        lanpath_client::core_config::inject_android_dns(&mut value);
        let (plan, _) = prepare(root, value, &features, false).unwrap();
        let dns = &plan.config["dns"];
        let hits = HashMap::from([("geolocation-!cn".into(), true)]);
        assert_eq!(decide(dns, "force.example", "rule", &hits).via, "fakeip");
        assert_eq!(decide(dns, "direct.example", "rule", &hits).via, "local");
        assert_eq!(decide(dns, "outside.org", "rule", &hits).via, "fakeip");
        assert_eq!(decide(dns, "direct.example", "global", &hits).via, "proxy");
        assert_eq!(decide(dns, "force.example", "direct", &hits).via, "local");
        let route = plan.config["route"]["rules"].as_array().unwrap();
        assert!(
            route
                .iter()
                .position(|r| r["clash_mode"] == "direct")
                .unwrap()
                < route
                    .iter()
                    .position(|r| r.get("rule_set").is_some())
                    .unwrap()
        );
        assert!(route.iter().all(|r| r["action"] != "resolve"));
    }
}
