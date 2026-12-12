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
            "# personal rules\nsuffix Example.COM. -> regional\nprocess chrome.exe -> regional",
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
        .edit(&first, "domain www.example.com -> alternate")
        .unwrap();
    service.toggle(&first).unwrap();
    let reloaded = Rules::for_root(dir.path()).unwrap().load().unwrap();
    let edited = reloaded.iter().find(|r| r.id == first).unwrap();
    assert_eq!(edited.target, "www.example.com");
    assert_eq!(edited.action.outbound_tag(), "alternate");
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
    assert!(document.iter().any(|r| r.target == "lanpath-direct"));
}

#[test]
fn builtin_sets_group_all_match_types_and_preserve_bindings() {
    let dir = tempfile::tempdir().unwrap();
    let service = Rules::for_root(dir.path()).unwrap();
    let initial = service.load().unwrap();
    assert_eq!(initial.len(), 3);
    assert_eq!(initial[2].action, RuleAction::Reject);
    let source = |name: &str| -> Value {
        serde_json::from_slice(
            &std::fs::read(
                dir.path()
                    .join(format!("rulesets/files/lanpath-{name}.json")),
            )
            .unwrap(),
        )
        .unwrap()
    };
    for name in ["direct", "proxy", "block"] {
        assert_eq!(source(name), json!({"version":2,"rules":[]}));
    }
    let empty = service.builtin_lists().unwrap();
    service.move_rule(&initial[1].id, -1).unwrap();
    let before = service.toggle(&initial[0].id).unwrap();
    let input = "suffix Kimi.com. -> direct\nsuffix kimi.com -> direct\nsuffix codebuddy.cn -> direct\ndomain www.example.org -> direct\nkeyword abc -> proxy\ncidr 10.0.0.0/8 -> proxy\nprocess browser.exe -> block\nport 443 -> reject\nport 100-200 -> block";
    assert_eq!(service.add_lines(input, true).unwrap(), before);
    assert!(
        !service
            .insert_rules(parse_lines(input).unwrap(), false)
            .unwrap()
            .1
    );
    assert_eq!(
        source("direct")["rules"],
        json!([{"domain":["www.example.org"]},{"domain_suffix":["kimi.com","codebuddy.cn"]}])
    );
    assert_eq!(
        source("proxy")["rules"],
        json!([{"domain_keyword":["abc"]},{"ip_cidr":["10.0.0.0/8"]}])
    );
    assert_eq!(
        source("block")["rules"],
        json!([{"port":[443]},{"port_range":["100:200"]},{"process_name":["browser.exe"]}])
    );
    let saved = service.builtin_lists().unwrap();
    assert!(service.save_builtins(&empty, empty.clone()).is_err());
    assert!(service.remove("lanpath-direct").is_err());
    let mut changed = saved.clone();
    changed[0].push_str("\nsuffix wot-ui.cn");
    service.save_builtins(&saved, changed.clone()).unwrap();
    assert_eq!(service.builtin_lists().unwrap(), changed);
    assert_eq!(service.save_builtins(&changed, empty).unwrap(), before);
    assert_eq!(source("direct")["rules"], json!([]));
    assert_eq!(
        service
            .add_lines("ruleset geo -> direct\ndomain custom.example -> corp", true)
            .unwrap()
            .len(),
        5
    );
}

#[test]
fn source_versions_track_sing_box_releases() {
    for (v, n) in [
        ("1.8.3", 1),
        ("1.10.0", 2),
        ("v1.11.2", 3),
        ("1.12.8", 3),
        ("1.13.1", 4),
        ("1.14.4", 5),
        ("", 2),
    ] {
        assert_eq!(builtins::format_version(v), n);
    }
}

#[test]
fn existing_rules_get_default_files_and_missing_entries_are_repaired() {
    use lanpath_client::rulesets::RuleSetStore;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let service = Rules::for_root(root).unwrap();
    let store = RuleSetStore::new(root.to_owned());
    let existing = parse_lines("domain existing.example -> corp").unwrap();
    persist_rules(root, &existing).unwrap();
    store.save(&[]).unwrap();
    crate::storage_init::initialize(root).unwrap();
    let initialized = service.load().unwrap();
    assert_eq!(initialized.len(), 4);
    assert_eq!(initialized[0], existing[0]);
    let ordered = service.move_rule("lanpath-block", -1).unwrap();
    assert_eq!(ordered[2].id, "lanpath-block");
    let before = service.toggle("lanpath-proxy").unwrap();
    let document = std::fs::read(root.join(RULES_FILE)).unwrap();
    service
        .add_lines("suffix kimi.com -> direct\nport 443 -> proxy", true)
        .unwrap();
    let mut manifest = store.load_manifest().unwrap();
    manifest.items.retain(|entry| entry.tag != "lanpath-direct");
    std::fs::write(
        store.manifest_path(),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    std::fs::remove_file(root.join("rulesets/files/lanpath-proxy.json")).unwrap();
    let sets = crate::rulesets::RuleSetsService::for_root(root).unwrap();
    for _ in 0..2 {
        let snapshot = sets.list_snapshot().unwrap();
        assert_eq!(snapshot.items.len(), 3);
        for (row, (tag, _, _)) in snapshot.items.iter().zip(builtins::LISTS) {
            assert_eq!(row.entry.tag, tag);
            assert!(row.has_file);
        }
    }
    assert_eq!(
        service.builtin_lists().unwrap(),
        ["suffix kimi.com", "port 443", ""]
    );
    assert_eq!(service.load().unwrap(), before);
    assert_eq!(std::fs::read(root.join(RULES_FILE)).unwrap(), document);
}
