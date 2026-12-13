mod common;
use common::{data_root, start_app};

#[test]
fn quick_add_batch_failure_disable_and_reopen_use_real_storage() {
    let (dir, entries) = data_root();
    let mut app = start_app(entries.clone()).0;
    common::wait_ready(&mut app);
    common::navigate(&mut app, "规则");
    app.type_text("id:rules-target", "example.com").unwrap();
    app.submit("id:rules-target").unwrap();
    assert!(
        !app.screen()
            .matches("规则已保存，下次启动或重启核心时应用。")
            .unwrap()
    );
    let read_rules = || -> Vec<lanpath_client::LocalRule> {
        lanpath_client::rules::load_rules(dir.path()).unwrap()
    };
    assert!(dir.path().join("rules.toml").is_file());
    assert!(!dir.path().join("rules.json").exists());
    assert_eq!(read_rules().len(), 3);
    let source = |action: &str| {
        std::fs::read_to_string(
            dir.path()
                .join(format!("rulesets/files/lanpath-{action}.json")),
        )
        .unwrap()
    };
    assert!(source("proxy").contains("example.com"));
    assert!(!dir.path().join("local_override.json").exists());
    app.press("批量输入").unwrap();
    app.type_text(
        "id:rules-batch",
        "domain batch.example.com -> direct\ncidr invalid -> proxy",
    )
    .unwrap();
    app.press("添加规则").unwrap();
    app.wait_for("text:/第 2 行/").unwrap();
    assert!(!source("direct").contains("batch.example.com"));
    app.clear("id:rules-batch").unwrap();
    app.type_text("id:rules-batch", "domain batch.example.com -> direct")
        .unwrap();
    app.press("添加规则").unwrap();
    app.type_text("id:rules-search", " SUFFIX ").unwrap();
    app.wait_for("#2").unwrap();
    assert!(!app.screen().matches("text:#1").unwrap());
    app.clear("id:rules-search").unwrap();
    app.wait_for("text:#1").unwrap();
    let mut cards: Vec<_> = app
        .screen()
        .layout_nodes()
        .into_iter()
        .filter(|n| n.test_id.as_deref() == Some("rule-card"))
        .map(|n| n.bounds)
        .collect();
    cards.sort_by(|a, b| a.origin.y.0.total_cmp(&b.origin.y.0));
    assert!(cards.len() >= 2);
    let gap = cards[1].origin.y.0 - cards[0].origin.y.0 - cards[0].size.height.0;
    assert!((gap - 8.).abs() < 0.5, "rule card gap {gap}");
    app.press("text:停用 >> nth=0").unwrap();
    assert!(
        !read_rules()
            .iter()
            .find(|r| r.target == "lanpath-direct")
            .unwrap()
            .enabled
    );
    drop(app);
    let mut reopened = start_app(entries).0;
    common::wait_ready(&mut reopened);
    common::navigate(&mut reopened, "规则");
    reopened
        .type_text("id:rules-search", "batch.example.com")
        .unwrap();
    reopened.wait_for("Direct · 1 条条件").unwrap();
}
#[test]
fn diagnostics_domain_prefills_quick_rule_and_checks_saved_order() {
    let (_dir, entries) = data_root();
    let mut app = start_app(entries).0;
    common::wait_ready(&mut app);
    common::navigate(&mut app, "诊断");
    app.clear("id:diagnostics-target").unwrap();
    app.type_text("id:diagnostics-target", "docs.example.com")
        .unwrap();
    app.press("为此域名添加规则").unwrap();
    assert_eq!(
        app.screen().input_text("id:rules-target").unwrap(),
        Some("docs.example.com")
    );
    app.press("添加规则").unwrap();
    common::navigate(&mut app, "诊断");
    app.clear("id:diagnostics-target").unwrap();
    app.type_text("id:diagnostics-target", "docs.example.com")
        .unwrap();
    app.press("检查本地规则").unwrap();
    app.wait_for("text:/首个可判定出口：proxy/").unwrap();
    app.wait_for("text:/8.8.8.8/").unwrap();
    app.press("id:diagnostics-order").unwrap();
    app.wait_for("id:diagnostics-order-list").unwrap();
    app.wait_for("text:/rule_set.*lanpath-proxy/").unwrap();
    app.clear("id:diagnostics-target").unwrap();
    assert!(!app.screen().matches("text:/首个可判定出口/").unwrap());
    app.type_text("id:diagnostics-target", "https://example.com/path")
        .unwrap();
    app.submit("id:diagnostics-target").unwrap();
    app.wait_for("text:/请输入域名/").unwrap();
    assert!(app.screen().enabled("开始诊断").unwrap());
}
#[test]
fn override_editor_exposes_only_typescript() {
    let (_dir, entries) = data_root();
    let mut app = common::start_app_desktop(entries).0;
    common::wait_ready(&mut app);
    common::open_profiles(&mut app);
    app.press("id:profiles-create").unwrap();
    app.wait_for("id:profile-js").unwrap();
    assert!(!app.screen().texts().iter().any(|t| t.contains("YAML")));
    app.type_text("id:profile-name", "TS 模板").unwrap();
    common::replace_script(&mut app, "function main(config: any) { return config; }");
    app.press("保存").unwrap();
    app.wait_for_gone("id:profile-name", std::time::Duration::from_secs(5))
        .unwrap();
}

#[test]
fn builtin_lists_keep_drafts_across_tabs_and_use_one_rule_each() {
    let (dir, entries) = data_root();
    let mut app = start_app(entries).0;
    common::wait_ready(&mut app);
    common::navigate(&mut app, "规则");
    assert!(!app.screen().matches("id:rules-open-builtins").unwrap());
    app.press("text:编辑 >> nth=0").unwrap();
    app.type_text("id:builtins-input", "kimi.com\ncodebuddy.cn")
        .unwrap();
    app.press("id:builtins-block >> role:tab").unwrap();
    app.type_text("id:builtins-input", "ads.example").unwrap();
    app.press("id:builtins-save").unwrap();
    assert!(
        !app.screen()
            .matches("规则已保存，下次启动或重启核心时应用。")
            .unwrap()
    );
    let rules = lanpath_client::rules::load_rules(dir.path()).unwrap();
    assert_eq!(rules.len(), 3);
    assert_eq!(rules[0].target, "lanpath-direct");
    assert_eq!(rules[2].target, "lanpath-block");
    app.type_text("id:rules-search", "codebuddy.cn").unwrap();
    app.wait_for("Direct · 2 条条件").unwrap();
}
