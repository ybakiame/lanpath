use super::*;
use lanpath_client::RuleAction;
use serde_json::json;

#[test]
fn batch_validation_reports_line_and_saves_nothing_on_failure() {
    let dir = tempfile::tempdir().unwrap();
    let rules = Rules::for_root(dir.path()).unwrap();
    let before = rules.load().unwrap();
    let error = rules
        .add_lines("suffix example.com -> proxy\ncidr invalid -> direct", true)
        .unwrap_err();
    assert!(error.to_string().contains("第 2 行"));
    assert_eq!(rules.load().unwrap(), before);
}
#[test]
fn add_edit_disable_reorder_and_remove_persist() {
    let dir = tempfile::tempdir().unwrap();
    let service = Rules::for_root(dir.path()).unwrap();
    let added = service
        .add_lines(
            "# personal rules\nsuffix Example.COM. -> proxy\nprocess chrome.exe -> direct",
            true,
        )
        .unwrap();
    let first = added
        .iter()
        .find(|r| r.target == "example.com")
        .unwrap()
        .id
        .clone();
    let second = added
        .iter()
        .find(|r| r.target == "chrome.exe")
        .unwrap()
        .id
        .clone();
    assert_eq!(added[0].id, first);
    service.move_rule(&second, -1).unwrap();
    assert_eq!(service.load().unwrap()[0].id, second);
    service
        .edit(&first, "domain www.example.com -> reject")
        .unwrap();
    service.toggle(&first).unwrap();
    let reloaded = Rules::for_root(dir.path()).unwrap().load().unwrap();
    let edited = reloaded.iter().find(|r| r.id == first).unwrap();
    assert_eq!(edited.target, "www.example.com");
    assert_eq!(edited.action, RuleAction::Reject);
    assert!(!edited.enabled);
    service.remove(&first).unwrap();
    assert!(!service.load().unwrap().iter().any(|r| r.id == first));
}
#[test]
fn rules_reach_sing_box_config_in_order() {
    let rules = parse_lines("suffix example.com -> proxy\ncidr 10.0.0.0/8 -> direct\nport 8000-9000 -> reject\nprocess test.exe -> direct").unwrap();
    let mut singbox = json!({"route":{"rules":[]},"outbounds":[]});
    lanpath_client::apply_singbox_rules(&mut singbox, &rules);
    normalize_singbox_ports(&mut singbox);
    assert_eq!(
        singbox["route"]["rules"][0]["domain_suffix"],
        json!("example.com")
    );
    assert_eq!(
        singbox["route"]["rules"][2]["port_range"],
        json!(["8000:9000"])
    );
    assert_eq!(singbox["route"]["rules"][2]["action"], "reject");
}
#[test]
fn suffix_boundaries_and_unknown_context_do_not_claim_real_routing() {
    let rules = parse_lines("process chrome.exe -> direct\nsuffix example.com -> proxy").unwrap();
    let trace = trace::local(&rules, "www.example.com");
    assert_eq!(trace.via, "proxy");
    assert_eq!(trace.uncertain, 1);
    assert!(trace::local(&rules, "notexample.com").index.is_none());
    let cidr = parse_lines("cidr 10.0.0.0/8 -> direct\ncidr 2001:db8::/32 -> reject").unwrap();
    assert_eq!(trace::local(&cidr, "10.2.3.4").via, "direct");
    assert_eq!(trace::local(&cidr, "2001:db8::1").via, "reject");
}
#[test]
fn invalid_ports_networks_and_domains_are_rejected() {
    for line in [
        "port 0 -> direct",
        "port 100-2 -> direct",
        "cidr ::/129 -> proxy",
        "suffix https://example.com -> direct",
        "suffix example.com -> ",
        "suffix example.com -> bad target",
    ] {
        assert!(parse_lines(line).is_err(), "{line}");
    }
    let custom = parse_lines("suffix openai.com -> AI").unwrap();
    assert_eq!(custom.len(), 1);
    assert_eq!(
        custom[0].action,
        lanpath_client::RuleAction::Outbound { tag: "AI".into() }
    );
}
#[test]
fn rules_share_the_existing_backup_document() {
    let dir = tempfile::tempdir().unwrap();
    let rules = Rules::for_root(dir.path()).unwrap();
    rules
        .add_lines("domain example.com -> direct", true)
        .unwrap();
    let raw = std::fs::read_to_string(dir.path().join(RULES_FILE)).unwrap();
    let document = lanpath_client::rules::parse_rules_toml(&raw).unwrap();
    assert!(document.iter().any(|r| r.target == "example.com"));
}

#[test]
fn domain_lists_preserve_order_toggle_and_existing_rules() {
    let dir = tempfile::tempdir().unwrap();
    let service = Rules::for_root(dir.path()).unwrap();
    let first = service
        .add_lines("domain existing.example -> proxy", false)
        .unwrap();
    let empty = service.domain_lists().unwrap();
    let draft = [
        "Kimi.com.\nkimi.com\ncodebuddy.cn".into(),
        "proxy.example".into(),
        "ads.example".into(),
    ];
    let rows = service.save_domains(&empty, draft).unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(first[0], rows[0]);
    assert_eq!(rows[3].action, RuleAction::Reject);
    let path = dir
        .path()
        .join("rulesets/files/lanpath-domains-direct.json");
    let raw: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        raw["rules"][0]["domain_suffix"],
        json!(["kimi.com", "codebuddy.cn"])
    );
    let saved = service.domain_lists().unwrap();
    service.move_rule(&rows[1].id, -1).unwrap();
    service.toggle(&rows[1].id).unwrap();
    let mut update = saved.clone();
    update[0].push_str("\nwot-ui.cn");
    let result = service.save_domains(&saved, update.clone()).unwrap();
    assert_eq!(rows[1].id, result[0].id);
    assert!(!result[0].enabled);
    assert!(service.save_domains(&saved, empty.clone()).is_err());
    let mut invalid = update.clone();
    invalid[2] = "https://bad".into();
    assert!(service.save_domains(&update, invalid).is_err());
    assert_eq!(service.domain_lists().unwrap(), update);
    let left = service.save_domains(&update, empty).unwrap();
    assert_eq!(left, first);
    assert!(!path.exists());
}

#[test]
fn domain_lists_do_not_overwrite_manual_sets_or_remove_referenced_files() {
    use lanpath_client::rulesets::{RuleSetEntry, RuleSetSource, RuleSetStore};
    let dir = tempfile::tempdir().unwrap();
    let service = Rules::for_root(dir.path()).unwrap();
    let empty = service.domain_lists().unwrap();
    let mut draft = empty.clone();
    draft[0] = "kimi.com".into();
    let rows = service.save_domains(&empty, draft.clone()).unwrap();
    service
        .add_lines("ruleset lanpath-domains-direct -> reject", false)
        .unwrap();
    assert!(service.remove(&rows[0].id).is_err());
    assert_eq!(service.domain_lists().unwrap(), draft);
    let store = RuleSetStore::new(dir.path().to_owned());
    let mut manifest = store.load_manifest().unwrap();
    manifest.items.push(RuleSetEntry {
        id: "independent".into(),
        tag: "lanpath-domains-proxy".into(),
        name: "user".into(),
        category: "custom".into(),
        source: RuleSetSource::Manual {
            content: r#"{"version":2,"rules":[{"domain":["test.example"]}]}"#.into(),
        },
        remote_state: Default::default(),
        created_at: 1,
    });
    store.save_manifest(&manifest).unwrap();
    let mut changed = draft.clone();
    changed[1] = "proxy.example".into();
    assert!(service.save_domains(&draft, changed).is_err());
    assert_eq!(store.load_manifest().unwrap(), manifest);
}
