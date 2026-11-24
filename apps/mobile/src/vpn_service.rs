//! Android sing-box 配置合成与 VPN 启停编排。

use std::fs;
use std::path::Path;

use lanpath_client::config_slices::DnsMode;
use lanpath_client::singbox_overwrite::{
    SingboxOverwriteBundle, SingboxOverwriteStore, SingboxSliceKind,
    build_core_config_from_overwrite,
};
use lanpath_client::{
    CachedSubscriptionContent, ClientConfig, EffectiveOverrides, PanelFeatures, RemoteFetchContext,
    SubscriptionStore, apply_panel_features, clash_select_proxy, compose_singbox_config,
    fetch_subscription_for_config,
};
use lanpath_common::{LanpathError, LanpathResult};
use serde_json::Value;

use crate::platform::{StartVpnOutcome, current_platform};
use crate::storage::{ensure_initialized, load_config};

/// 一次移动端配置合成的产物。
#[derive(Debug, Clone)]
pub struct ComposedMobileConfig {
    pub config_json: String,
    pub subscription_name: String,
    pub node_count: usize,
    pub clash_api_port: u16,
    pub clash_api_secret: String,
}

/// 为当前生效订阅合成 Android libbox 可直接消费的 sing-box JSON 配置。
pub async fn compose_active_singbox_config(root: &Path) -> LanpathResult<ComposedMobileConfig> {
    ensure_initialized(root)?;
    let cfg = load_config(root)?;
    let store = SubscriptionStore::new(root.to_path_buf());
    let subscriptions = store.load()?;
    let active_id = cfg
        .active_subscription_id
        .or_else(|| subscriptions.iter().find(|s| s.enabled).map(|s| s.id))
        .ok_or_else(|| LanpathError::Client("尚未配置有效订阅，请先在「订阅」页添加订阅".into()))?;
    let selected = subscriptions
        .into_iter()
        .find(|s| s.id == active_id && s.enabled)
        .ok_or_else(|| LanpathError::Client("当前选中的订阅不存在或已停用".into()))?;

    let nodes = match store.load_cached_content(selected.id) {
        Some(cached) if !cached.singbox_nodes.is_empty() => cached.singbox_nodes,
        _ => {
            let fetched =
                fetch_subscription_for_config(&cfg, &selected.url, selected.user_agent.as_deref())
                    .await?;
            let cached = CachedSubscriptionContent {
                format: fetched.format,
                singbox_nodes: fetched.singbox_nodes.clone(),
            };
            store.write_cached_content(selected.id, &cached)?;
            fetched.singbox_nodes
        }
    };
    let node_count = nodes.len();

    let overwrite = SingboxOverwriteStore::new(root.to_path_buf()).load_bundle_resilient();
    let profile_config =
        build_core_config_from_overwrite(&nodes, &EffectiveOverrides::default(), &overwrite)
            .await?;
    let mut value = compose_singbox_config(&profile_config, cfg.mixed_port, None)?;

    let features = mobile_panel_features(root, &overwrite, &cfg);
    apply_panel_features(&mut value, &features);
    if let Ok(rules) = lanpath_client::rules::load_rules(root)
        && !rules.is_empty()
    {
        lanpath_client::rules::apply_singbox_rules(&mut value, &rules);
    }

    // 同步展开规则集分组（含 rules.toml 中的 @group）与本地受管规则集引用。
    let ruleset_store = lanpath_client::rulesets::RuleSetStore::new(root.to_path_buf());
    if let Ok(mut manifest) = ruleset_store.load_manifest()
        && (!manifest.groups.is_empty() || !manifest.items.is_empty())
    {
        let _ = lanpath_client::rulesets::expand_rule_set_groups(&mut value, &manifest.groups);
        if !manifest.items.is_empty() {
            let requests = RemoteFetchContext::cache_only();
            let _ = lanpath_client::rulesets::prepare_referenced_missing(
                root,
                &value,
                &mut manifest.items,
                &requests,
            )
            .await;
            let _ = lanpath_client::rulesets::apply_managed_rule_sets(
                root,
                &mut value,
                &manifest.items,
            );
        }
    }
    strip_dashboard_downloads(&mut value);

    let config_json = serde_json::to_string_pretty(&value)?;
    // 落盘到 logs/last_start_config.json，便于 MobileFiles.exportLogs 一并打包排查。
    let _ = fs::write(root.join("logs/last_start_config.json"), &config_json);

    Ok(ComposedMobileConfig {
        config_json,
        subscription_name: selected.name,
        node_count,
        clash_api_port: cfg.clash_api_port,
        clash_api_secret: cfg.clash_api_secret,
    })
}

/// 合成配置并触发 Android VPN 启动（需要授权时会弹出一次性系统授权对话框）。
pub async fn start_vpn(root: &Path) -> LanpathResult<(StartVpnOutcome, ComposedMobileConfig)> {
    let composed = compose_active_singbox_config(root).await?;
    let outcome = current_platform().request_vpn_start(
        &composed.config_json,
        true,
        Some(&composed.subscription_name),
    )?;
    Ok((outcome, composed))
}

/// 停止运行中的 VPN 服务。
pub fn stop_vpn() -> LanpathResult<()> {
    current_platform().stop_vpn()
}

/// VPN 就绪后回放保存在 `app.toml` 中的策略组节点选择。
pub async fn replay_saved_selections(root: &Path) {
    let Ok(cfg) = load_config(root) else {
        return;
    };
    if cfg.group_selections.is_empty() {
        return;
    }
    for _ in 0..8 {
        if lanpath_client::clash_get_proxies(cfg.clash_api_port, &cfg.clash_api_secret)
            .await
            .is_ok()
        {
            for (group, member) in &cfg.group_selections {
                let _ =
                    clash_select_proxy(cfg.clash_api_port, &cfg.clash_api_secret, group, member)
                        .await;
            }
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    }
}

fn mobile_panel_features(
    root: &Path,
    overwrite: &SingboxOverwriteBundle,
    cfg: &ClientConfig,
) -> PanelFeatures {
    let dns_mode = if overwrite.is_slice_customized(SingboxSliceKind::Dns) {
        DnsMode::Takeover
    } else {
        DnsMode::FollowSystem
    };
    PanelFeatures {
        tun_enabled: true,
        tun_stack: "go".to_owned(),
        tun_auto_route: true,
        clash_api_enabled: true,
        clash_api_port: cfg.clash_api_port,
        clash_api_secret: cfg.clash_api_secret.clone(),
        clash_api_ui: cfg.clash_api_ui.clone(),
        rule_mode: cfg.normalized_rule_mode().to_owned(),
        ipv6_enabled: cfg.ipv6_enabled,
        dns_fakeip_enabled: cfg.dns_fakeip_enabled,
        data_dir: root.join("runtime/db").to_string_lossy().into_owned(),
        dns_mode,
        github_proxy_prefix: cfg.github_proxy_prefix.clone(),
    }
}

fn strip_dashboard_downloads(value: &mut Value) {
    if let Some(clash_api) = value
        .pointer_mut("/experimental/clash_api")
        .and_then(Value::as_object_mut)
    {
        clash_api.remove("external_ui");
        clash_api.remove("external_ui_download_url");
        clash_api.remove("external_ui_download_detour");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lanpath_client::SubFormat;

    #[tokio::test]
    async fn compose_active_singbox_config_injects_tun_clash_api_and_runtime_db() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        ensure_initialized(root).unwrap();

        let store = SubscriptionStore::new(root.to_path_buf());
        let sub = store
            .add("测试订阅", "https://example.com/sub", true, None)
            .unwrap();
        store
            .write_cached_content(
                sub.id,
                &CachedSubscriptionContent {
                    format: SubFormat::ClashYaml,
                    singbox_nodes: vec![serde_json::json!({
                        "type": "socks",
                        "tag": "HK-01",
                        "server": "198.51.100.1",
                        "server_port": 1080
                    })],
                },
            )
            .unwrap();

        let mut cfg = load_config(root).unwrap();
        cfg.active_subscription_id = Some(sub.id);
        cfg.save().unwrap();

        lanpath_client::rules::persist_rules(
            root,
            &[lanpath_client::rules::LocalRule {
                id: "r1".into(),
                name: String::new(),
                enabled: true,
                match_type: lanpath_client::rules::RuleMatchType::DomainSuffix,
                target: "example.com".into(),
                action: lanpath_client::rules::RuleAction::Direct,
                advanced: Default::default(),
                note: String::new(),
                created_at: 1,
                sort_order: 0,
                builtin: false,
            }],
        )
        .unwrap();

        let composed = compose_active_singbox_config(root).await.unwrap();
        assert_eq!(composed.subscription_name, "测试订阅");
        assert_eq!(composed.node_count, 1);
        let parsed: Value = serde_json::from_str(&composed.config_json).unwrap();
        let inbounds = parsed["inbounds"].as_array().unwrap();
        assert!(inbounds.iter().any(|i| i["type"] == "tun"));
        assert!(parsed.pointer("/experimental/clash_api").is_some());
        let route_rules = parsed
            .pointer("/route/rules")
            .and_then(Value::as_array)
            .unwrap();
        assert!(
            route_rules.iter().any(|r| {
                r.get("domain_suffix").is_some_and(|v| {
                    v == "example.com"
                        || v.as_array()
                            .is_some_and(|arr| arr.iter().any(|item| item == "example.com"))
                })
            }),
            "expected custom rule from rules.toml to be injected into route.rules"
        );
        assert!(root.join("logs/last_start_config.json").is_file());
    }

    #[tokio::test]
    async fn rules_toml_group_reference_expands_and_injects_managed_ruleset() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        ensure_initialized(root).unwrap();

        let store = SubscriptionStore::new(root.to_path_buf());
        let sub = store
            .add("分组测试", "https://example.com/sub", true, None)
            .unwrap();
        store
            .write_cached_content(
                sub.id,
                &CachedSubscriptionContent {
                    format: SubFormat::ClashYaml,
                    singbox_nodes: vec![serde_json::json!({
                        "type": "socks",
                        "tag": "HK-01",
                        "server": "198.51.100.1",
                        "server_port": 1080
                    })],
                },
            )
            .unwrap();
        let mut cfg = load_config(root).unwrap();
        cfg.active_subscription_id = Some(sub.id);
        cfg.save().unwrap();

        let rs_store = lanpath_client::rulesets::RuleSetStore::new(root.to_path_buf());
        let mut manifest = lanpath_client::rulesets::RuleSetManifest::default();
        manifest.items.push(lanpath_client::rulesets::RuleSetEntry {
            id: "rs-cn".into(),
            tag: "geosite-cn".into(),
            name: "CN".into(),
            category: "direct".into(),
            source: lanpath_client::rulesets::RuleSetSource::Manual {
                content: r#"{"version":2,"rules":[{"domain_suffix":["cn"]}]}"#.into(),
            },
            remote_state: Default::default(),
            created_at: 1,
        });
        manifest
            .groups
            .push(lanpath_client::rulesets::RuleSetGroup {
                id: "grp-direct".into(),
                tag: "direct-cn".into(),
                name: "国内直连".into(),
                description: String::new(),
                member_tags: vec!["geosite-cn".into()],
                created_at: 1,
            });
        rs_store.save_manifest(&manifest).unwrap();

        lanpath_client::rules::persist_rules(
            root,
            &[lanpath_client::rules::LocalRule {
                id: "r-group".into(),
                name: String::new(),
                enabled: true,
                match_type: lanpath_client::rules::RuleMatchType::RuleSet,
                target: "@direct-cn".into(),
                action: lanpath_client::rules::RuleAction::Direct,
                advanced: Default::default(),
                note: String::new(),
                created_at: 1,
                sort_order: 0,
                builtin: false,
            }],
        )
        .unwrap();

        let composed = compose_active_singbox_config(root).await.unwrap();
        let parsed: Value = serde_json::from_str(&composed.config_json).unwrap();
        let route_rules = parsed["route"]["rules"].as_array().unwrap();
        assert!(route_rules.iter().any(|r| {
            r.get("rule_set").is_some_and(|v| {
                v == "geosite-cn"
                    || v.as_array()
                        .is_some_and(|arr| arr.iter().any(|x| x == "geosite-cn"))
            })
        }));
        let rule_sets = parsed["route"]["rule_set"].as_array().unwrap();
        assert!(rule_sets.iter().any(|rs| rs["tag"] == "geosite-cn"));
    }
}
