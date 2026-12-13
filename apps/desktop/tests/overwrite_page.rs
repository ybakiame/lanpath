//! sing-box 配置切片页端到端回归：默认初始化、表单编辑 + JSON 源码同步、
//! 受管端口与控制 API 保存、恢复默认确认、离页未保存保护。

mod common;

use std::time::Duration;

use common::{data_root, start_app_desktop as start_app};

#[test]
fn overwrite_page_initializes_slices_edits_form_and_json_and_saves_bindings() {
    let (dir, entries) = data_root();
    let mut app = start_app(entries).0;
    common::wait_ready(&mut app);

    // 初始化后 5 个默认切片文件已落盘。
    for name in [
        "log.json",
        "dns.json",
        "route.json",
        "outbounds.json",
        "experimental.json",
    ] {
        assert!(
            dir.path().join("overwrite/sing-box").join(name).is_file(),
            "missing overwrite/sing-box/{name}"
        );
    }

    common::navigate(&mut app, "配置切片");
    app.wait_for("id:overwrite-mixed-port").unwrap();
    app.wait_for("id:overwrite-slice-group").unwrap();

    // 1. 修改受管端口并保存到 app.toml；默认未定制切片顶栏展示「更多」菜单，内置文档入口与禁用的恢复默认项。
    assert!(!app.screen().matches("id:overwrite-actions").unwrap());
    app.press("id:overwrite-slice-log >> text:日志").unwrap();
    app.wait_for("id:overwrite-more").unwrap();
    app.press("id:overwrite-more").unwrap();
    app.wait_for("id:overwrite-more-menu").unwrap();
    app.wait_for("id:overwrite-docs").unwrap();
    app.wait_for("id:overwrite-reset").unwrap();
    let _ = app.press("id:overwrite-reset");
    assert!(!app.screen().matches("id:overwrite-reset-dialog").unwrap());
    app.press("id:overwrite-more").unwrap();
    app.wait_for_gone("id:overwrite-more-menu", std::time::Duration::from_secs(3))
        .unwrap();
    app.press("id:overwrite-general >> text:通用").unwrap();
    app.clear("id:overwrite-mixed-port").unwrap();
    app.type_text("id:overwrite-mixed-port", "17911").unwrap();
    app.press("id:overwrite-bindings-save").unwrap();
    app.wait_for("本地端口与控制 API 已保存，下次启动或重启核心时生效。")
        .unwrap();
    let saved_cfg = lanpath_client::ClientConfig::load_for_requests(dir.path()).unwrap();
    assert_eq!(saved_cfg.mixed_port, 17911);

    // 2. 在表单模式下修改 log.json 的 output 并保存。
    app.press("id:overwrite-slice-log >> text:日志").unwrap();
    app.type_text("id:overwrite-log-output", "logs/custom.log")
        .unwrap();
    app.wait_for_gone("id:toast-overlay", Duration::from_secs(7))
        .unwrap();
    app.press("id:overwrite-save").unwrap();
    app.wait_for("已保存 log.json，下次启动或重启核心时应用。")
        .unwrap();
    let log_text = std::fs::read_to_string(dir.path().join("overwrite/sing-box/log.json")).unwrap();
    assert!(log_text.contains("logs/custom.log"), "{log_text}");

    // JSON 模式下通过更多菜单格式化。
    app.press("id:overwrite-mode-json >> text:JSON").unwrap();
    app.wait_for("id:overwrite-json-editor").unwrap();
    app.wait_for("JSON 结构有效").unwrap();
    app.press("id:overwrite-more").unwrap();
    app.wait_for("id:overwrite-path").unwrap();
    app.press("id:overwrite-format").unwrap();
    app.wait_for_gone("id:overwrite-more-menu", Duration::from_secs(3))
        .unwrap();
    app.press("id:overwrite-mode-form >> text:表单").unwrap();
    app.press("id:overwrite-slice-dns >> text:DNS").unwrap();
    app.wait_for("id:overwrite-dns-presets-open").unwrap();
    // 从「推荐…」弹窗一键添加国内 DNS 预设并替换内置 local 上游
    app.press("id:overwrite-dns-presets-open").unwrap();
    app.wait_for("id:overwrite-dns-presets-dialog").unwrap();
    app.wait_for("id:overwrite-dns-preset-add-dnspod-doh")
        .unwrap();
    app.press("id:overwrite-dns-preset-add-dnspod-doh").unwrap();
    app.press("id:overwrite-dns-preset-replace-ali-udp")
        .unwrap();
    app.press("id:overwrite-dns-presets-close").unwrap();
    app.wait_for_gone("id:overwrite-dns-presets-dialog", Duration::from_secs(5))
        .unwrap();
    // 从「添加上游」弹窗手动添加自定义上游
    app.press("id:overwrite-dns-add-open").unwrap();
    app.wait_for("id:workspace-sheet-header").unwrap();
    let header = app
        .screen()
        .layout_nodes()
        .into_iter()
        .find(|n| n.test_id.as_deref() == Some("workspace-sheet-header"))
        .unwrap()
        .bounds;
    assert!((header.size.width.0 - 440.).abs() < 2.);
    assert!((header.origin.x.0 + header.size.width.0 - 1100.).abs() < 2.);
    app.wait_for("id:overwrite-dns-server-dialog").unwrap();
    app.type_text("id:overwrite-dns-new-tag", "cf").unwrap();
    app.type_text("id:overwrite-dns-new-server", "1.1.1.1")
        .unwrap();
    app.press("id:overwrite-dns-add").unwrap();
    app.wait_for_gone("id:overwrite-dns-server-dialog", Duration::from_secs(5))
        .unwrap();
    app.wait_for_gone("id:toast-overlay", Duration::from_secs(7))
        .unwrap();
    app.press("id:overwrite-save").unwrap();
    app.wait_for("已保存 dns.json，下次启动或重启核心时应用。")
        .unwrap();
    let dns_text = std::fs::read_to_string(dir.path().join("overwrite/sing-box/dns.json")).unwrap();
    assert!(dns_text.contains("\"1.1.1.1\""), "{dns_text}");
    assert!(dns_text.contains("\"dnspod-doh\""), "{dns_text}");
    assert!(dns_text.contains("\"udp\""), "{dns_text}");

    // 4. 已定制切片从右上角「更多」菜单可触发恢复默认，弹出二次确认；恢复后菜单关闭且弹窗收起。
    app.press("id:overwrite-more").unwrap();
    app.wait_for("id:overwrite-more-menu").unwrap();
    app.press("id:overwrite-reset").unwrap();
    app.wait_for("id:overwrite-reset-dialog").unwrap();
    app.press("id:overwrite-reset-confirm").unwrap();
    app.wait_for_gone("id:overwrite-reset-dialog", Duration::from_secs(5))
        .unwrap();
    let dns_after =
        std::fs::read_to_string(dir.path().join("overwrite/sing-box/dns.json")).unwrap();
    assert!(!dns_after.contains("\"1.1.1.1\""), "{dns_after}");
    assert!(!app.screen().matches("id:overwrite-more-menu").unwrap());

    // 5. 切到出站切片：从「快捷地区…」弹窗添加 HK 地区分组、在弹窗编辑器新建带正则筛选的 AI 策略组并保存。
    app.press("id:overwrite-slice-outbounds >> text:出站")
        .unwrap();
    app.wait_for("id:overwrite-outbound-presets-open").unwrap();
    app.press("id:overwrite-outbound-presets-open").unwrap();
    app.wait_for("id:overwrite-outbound-presets-dialog")
        .unwrap();
    app.wait_for("id:overwrite-outbound-preset-HK").unwrap();
    app.press("id:overwrite-outbound-preset-HK").unwrap();
    app.press("id:overwrite-outbound-presets-close").unwrap();
    app.wait_for_gone(
        "id:overwrite-outbound-presets-dialog",
        Duration::from_secs(5),
    )
    .unwrap();
    app.press("id:overwrite-outbound-open-add").unwrap();
    app.wait_for("id:overwrite-outbound-editor-dialog").unwrap();
    app.wait_for("id:overwrite-outbound-draft-tag").unwrap();
    app.type_text("id:overwrite-outbound-draft-tag", "AI")
        .unwrap();
    app.type_text("id:overwrite-outbound-filter-include", "US|JP")
        .unwrap();
    app.press("id:overwrite-outbound-member-HK").unwrap();
    app.press("id:overwrite-outbound-editor-save").unwrap();
    app.wait_for_gone(
        "id:overwrite-outbound-editor-dialog",
        Duration::from_secs(5),
    )
    .unwrap();
    app.wait_for_gone("id:toast-overlay", Duration::from_secs(7))
        .unwrap();
    app.press("id:overwrite-save").unwrap();
    app.wait_for("已保存 outbounds.json，下次启动或重启核心时应用。")
        .unwrap();
    let out_text =
        std::fs::read_to_string(dir.path().join("overwrite/sing-box/outbounds.json")).unwrap();
    assert!(out_text.contains("\"tag\": \"HK\""), "{out_text}");
    assert!(out_text.contains("\"tag\": \"AI\""), "{out_text}");
    assert!(out_text.contains("\"_filter\""), "{out_text}");

    // 6. 前往「规则」页支持直接指向自定义出站策略组 AI。
    common::navigate(&mut app, "规则");
    app.wait_for("批量输入").unwrap();
    app.press("批量输入").unwrap();
    app.type_text("id:rules-batch", "suffix openai.com -> AI")
        .unwrap();
    app.press("id:rules-save").unwrap();
    assert!(
        !app.screen()
            .matches("规则已保存，下次启动或重启核心时应用。")
            .unwrap()
    );
    let saved_rules = lanpath_client::rules::load_rules(dir.path()).unwrap();
    assert!(saved_rules.iter().any(|r| {
        r.target == "openai.com"
            && r.action == lanpath_client::RuleAction::Outbound { tag: "AI".into() }
    }));
}

#[test]
fn route_and_dns_ruleset_pickers_separate_tabs_filter_search_and_exclude_configured() {
    use lanpath_client::rulesets::{
        MANIFEST_VERSION, RuleSetEntry, RuleSetGroup, RuleSetManifest, RuleSetRemoteState,
        RuleSetSource,
    };

    let (dir, entries) = data_root();
    common::init_root_then(&entries, dir.path(), |root| {
        let manifest = RuleSetManifest {
            version: MANIFEST_VERSION,
            items: vec![
                RuleSetEntry {
                    id: "rs-cn".into(),
                    tag: "geosite-cn".into(),
                    name: "中国大陆".into(),
                    category: "cn".into(),
                    source: RuleSetSource::Manual {
                        content: "{\"version\":2,\"rules\":[]}".into(),
                    },
                    remote_state: RuleSetRemoteState::default(),
                    created_at: 0,
                },
                RuleSetEntry {
                    id: "rs-openai".into(),
                    tag: "geosite-openai".into(),
                    name: "OpenAI 服务".into(),
                    category: "ai".into(),
                    source: RuleSetSource::Manual {
                        content: "{\"version\":2,\"rules\":[]}".into(),
                    },
                    remote_state: RuleSetRemoteState::default(),
                    created_at: 0,
                },
            ],
            groups: vec![RuleSetGroup {
                id: "grp-direct".into(),
                tag: "direct-cn".into(),
                name: "直连合集".into(),
                description: String::new(),
                member_tags: vec!["geosite-cn".into()],
                created_at: 0,
            }],
        };
        let rs_dir = root.join("rulesets");
        std::fs::create_dir_all(&rs_dir).unwrap();
        std::fs::write(
            rs_dir.join("manifest.json"),
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();
    });

    let mut app = start_app(entries).0;
    common::wait_ready(&mut app);

    common::navigate(&mut app, "配置切片");
    app.wait_for("id:overwrite-slice-route").unwrap();
    app.press("id:overwrite-slice-route >> text:路由").unwrap();
    app.wait_for("id:overwrite-route-final").unwrap();
    app.wait_for("id:overwrite-route-resolver").unwrap();
    app.wait_for("id:overwrite-route-rule-open-add").unwrap();

    // 常态无内联规则选择器，点击「添加规则」打开弹窗，再点规则集触发器弹出 Popover。
    assert!(
        !app.screen()
            .matches("id:overwrite-route-rule-dialog")
            .unwrap()
    );
    app.press("id:overwrite-route-rule-open-add").unwrap();
    app.wait_for("id:overwrite-route-picker-trigger").unwrap();
    assert!(!app.screen().matches("id:overwrite-route-picker").unwrap());

    // 点击触发按钮弹出 Popover：默认「单个规则集」Tab 只显示单个规则集，不混入 @分组。
    app.press("id:overwrite-route-picker-trigger").unwrap();
    app.wait_for("id:overwrite-route-picker").unwrap();
    app.wait_for("id:overwrite-route-pick-set-geosite-cn")
        .unwrap();
    app.wait_for("id:overwrite-route-pick-set-geosite-openai")
        .unwrap();
    assert!(
        !app.screen()
            .matches("id:overwrite-route-pick-group-direct-cn")
            .unwrap()
    );

    // 检索框按名称/标签过滤。
    app.type_text("id:overwrite-route-picker-search", "openai")
        .unwrap();
    app.wait_for("id:overwrite-route-pick-set-geosite-openai")
        .unwrap();
    assert!(
        !app.screen()
            .matches("id:overwrite-route-pick-set-geosite-cn")
            .unwrap()
    );
    app.clear("id:overwrite-route-picker-search").unwrap();
    app.wait_for("id:overwrite-route-pick-set-geosite-cn")
        .unwrap();

    // 点选 geosite-cn 后 Popover 自动收起；保存添加到列表并以结构化名称展示。
    app.press("id:overwrite-route-pick-set-geosite-cn").unwrap();
    app.wait_for_gone(
        "id:overwrite-route-picker",
        std::time::Duration::from_secs(3),
    )
    .unwrap();
    app.press("id:overwrite-route-rule-add").unwrap();
    app.wait_for_gone(
        "id:overwrite-route-rule-dialog",
        std::time::Duration::from_secs(3),
    )
    .unwrap();
    app.wait_for("geosite-cn · 中国大陆").unwrap();

    // 再次打开「添加规则」弹窗：geosite-cn 已自动排除；切到「规则集分组」Tab 添加 @direct-cn。
    app.press("id:overwrite-route-rule-open-add").unwrap();
    app.wait_for("id:overwrite-route-picker-trigger").unwrap();
    app.press("id:overwrite-route-picker-trigger").unwrap();
    app.wait_for("id:overwrite-route-picker").unwrap();
    app.wait_for("id:overwrite-route-pick-set-geosite-openai")
        .unwrap();
    assert!(
        !app.screen()
            .matches("id:overwrite-route-pick-set-geosite-cn")
            .unwrap()
    );

    app.press("id:overwrite-route-picker-tab-group").unwrap();
    app.wait_for("id:overwrite-route-pick-group-direct-cn")
        .unwrap();
    assert!(
        !app.screen()
            .matches("id:overwrite-route-pick-set-geosite-openai")
            .unwrap()
    );
    app.press("id:overwrite-route-pick-group-direct-cn")
        .unwrap();
    app.wait_for_gone(
        "id:overwrite-route-picker",
        std::time::Duration::from_secs(3),
    )
    .unwrap();
    app.press("id:overwrite-route-rule-add").unwrap();
    app.wait_for_gone(
        "id:overwrite-route-rule-dialog",
        std::time::Duration::from_secs(3),
    )
    .unwrap();
    app.wait_for("@direct-cn · 直连合集").unwrap();

    // 切到 DNS 切片：默认内置 clash_mode 分流展示可读模式文案而非原始 JSON，且弹窗内选择器排除已配置项。
    app.press("id:overwrite-slice-dns >> text:DNS").unwrap();
    app.wait_for("直连模式 (direct)").unwrap();
    app.wait_for("全局模式 (global)").unwrap();
    app.press("id:overwrite-dns-rule-open-add").unwrap();
    app.wait_for("id:overwrite-dns-picker-trigger").unwrap();
    app.press("id:overwrite-dns-picker-trigger").unwrap();
    app.wait_for("id:overwrite-dns-pick-set-geosite-cn")
        .unwrap();
}

#[test]
fn reverting_one_section_keeps_other_drafts() {
    let (_dir, entries) = common::data_root();
    let mut app = start_app(entries).0;
    common::wait_ready(&mut app);
    common::navigate(&mut app, "配置切片");
    app.clear("id:overwrite-mixed-port").unwrap();
    app.type_text("id:overwrite-mixed-port", "17922").unwrap();
    app.press("id:overwrite-slice-log >> text:日志").unwrap();
    app.type_text("id:overwrite-log-output", "logs/draft.log")
        .unwrap();
    app.wait_for("通用 •").unwrap();
    app.wait_for("日志 •").unwrap();
    common::assert_action_height(&app, &["overwrite-revert", "overwrite-save"], 32.);
    app.press("id:overwrite-slice-dns >> text:DNS").unwrap();
    app.wait_for_gone("id:overwrite-actions", Duration::from_secs(2))
        .unwrap();
    app.press("id:overwrite-slice-log >> text:日志 •").unwrap();
    app.wait_for("id:overwrite-actions").unwrap();
    app.press("id:overwrite-revert").unwrap();
    app.wait_for_gone("id:overwrite-actions", Duration::from_secs(2))
        .unwrap();
    app.press("id:overwrite-general >> text:通用 •").unwrap();
    app.wait_for("id:overwrite-bindings-save").unwrap();
    app.press("id:overwrite-revert").unwrap();
    app.wait_for_gone("id:overwrite-actions", Duration::from_secs(2))
        .unwrap();
    app.wait_for("通用").unwrap();
}

#[test]
fn recommended_dns_cards_scroll_between_region_and_footer() {
    let (_dir, entries) = data_root();
    let mut app = start_app(entries).0;
    common::wait_ready(&mut app);
    app.set_viewport(nsh_core::Size::new(
        nsh_core::Points(960.),
        nsh_core::Points(640.),
    ))
    .unwrap();
    common::navigate(&mut app, "配置切片");
    app.press("id:overwrite-slice-dns >> text:DNS").unwrap();
    app.press("id:overwrite-dns-presets-open").unwrap();
    app.wait_for("id:dns-preset-card").unwrap();
    for region in [
        "id:overwrite-dns-region-international >> text:海外代理",
        "id:overwrite-dns-region-domestic >> text:国内直连",
    ] {
        app.press(region).unwrap();
        let nodes = app.screen().layout_nodes();
        let bounds = |id: &str| {
            nodes
                .iter()
                .find(|n| n.test_id.as_deref() == Some(id))
                .unwrap()
                .bounds
        };
        let list = bounds("dns-preset-scroll");
        let footer = bounds("overwrite-dns-presets-close");
        let card = bounds("dns-preset-card");
        let tabs = bounds("overwrite-dns-preset-region");
        assert!(list.size.height.0 > 0. && list.origin.y.0 >= tabs.origin.y.0 + tabs.size.height.0);
        assert!(list.origin.y.0 + list.size.height.0 <= footer.origin.y.0);
        assert!(card.size.width.0 > 0. && card.size.width.0 <= list.size.width.0 + 1.);
        assert!(
            nodes
                .iter()
                .filter(|n| n.test_id.as_deref() == Some("dns-preset-card"))
                .any(|n| n.bounds.origin.y.0 + n.bounds.size.height.0
                    > list.origin.y.0 + list.size.height.0)
        );
    }
    app.press("id:overwrite-dns-presets-close").unwrap();
    app.wait_for_gone("id:overwrite-dns-presets-dialog", Duration::from_secs(3))
        .unwrap();
}

#[test]
fn clash_secret_is_required_and_generation_only_changes_the_draft() {
    let (dir, entries) = data_root();
    let mut app = start_app(entries).0;
    common::wait_ready(&mut app);
    common::navigate(&mut app, "配置切片");
    let saved = || {
        lanpath_client::ClientConfig::load(dir.path())
            .unwrap()
            .clash_api_secret
    };
    let initial = saved();
    assert_eq!(initial.len(), 32);
    app.clear("id:overwrite-clash-api-secret").unwrap();
    app.wait_for("Clash API 密钥不能为空").unwrap();
    app.type_text("id:overwrite-clash-api-secret", "   ")
        .unwrap();
    let _ = app.press("id:overwrite-bindings-save");
    assert!(saved() == initial);
    app.press("id:overwrite-toggle-secret").unwrap();
    app.wait_for("id:overwrite-toggle-secret >> text:隐藏")
        .unwrap();
    app.press("id:overwrite-generate-secret").unwrap();
    app.wait_for("id:overwrite-toggle-secret >> text:显示")
        .unwrap();
    app.wait_for_gone("Clash API 密钥不能为空", Duration::from_secs(2))
        .unwrap();
    assert!(saved() == initial);
    app.press("id:overwrite-bindings-save").unwrap();
    app.wait_for_gone("id:overwrite-actions", Duration::from_secs(2))
        .unwrap();
    let generated = saved();
    assert!(generated != initial && generated.len() == 32);
    app.clear("id:overwrite-clash-api-secret").unwrap();
    app.type_text("id:overwrite-clash-api-secret", "custom-test-secret")
        .unwrap();
    app.wait_for_gone("id:toast-overlay", Duration::from_secs(7))
        .unwrap();
    app.press("id:overwrite-bindings-save").unwrap();
    app.wait_for_gone("id:overwrite-actions", Duration::from_secs(2))
        .unwrap();
    assert!(saved() == "custom-test-secret");
}
