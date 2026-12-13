//! 移动端 NSH 界面端到端 headless 测试：通过 `MockMobilePlatform` 验证
//! 底部导航、VPN 授权拒签与重试、订阅管理、日志导出与语言热切换。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lanpath_client::{CachedSubscriptionContent, SubFormat, SubscriptionStore};
use lanpath_common::LanpathResult;
use nsh::platform::{
    MobilePlatform, StartVpnOutcome, VpnStatus, install_platform, record_vpn_permission_result,
};
use nsh::storage::{ensure_initialized, load_config};
use nsh_core::{Points, Size};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;

struct MockState {
    data_dir: PathBuf,
    running: bool,
    authorized: bool,
    notification_granted: bool,
    last_error: Option<String>,
    started_configs: Vec<String>,
    exported_logs: usize,
}

struct MockPlatform {
    state: Arc<Mutex<MockState>>,
}

impl MobilePlatform for MockPlatform {
    fn installed_apps(&self) -> LanpathResult<Vec<nsh::platform::InstalledApp>> {
        Ok((0..81)
            .map(|i| nsh::platform::InstalledApp {
                label: format!("Demo {i:02}"),
                package_name: format!("com.example.app{i:02}"),
                is_system: false,
            })
            .collect())
    }
    fn data_dir(&self) -> PathBuf {
        self.state.lock().unwrap().data_dir.clone()
    }

    fn vpn_status(&self) -> VpnStatus {
        let s = self.state.lock().unwrap();
        VpnStatus {
            running: s.running,
            last_error: s.last_error.clone(),
            core_version: "1.15.0-alpha.16".into(),
            notification_granted: s.notification_granted,
        }
    }

    fn request_vpn_start(
        &self,
        config_json: &str,
        _show_selection: bool,
        _subscription_name: Option<&str>,
    ) -> LanpathResult<StartVpnOutcome> {
        let mut s = self.state.lock().unwrap();
        s.started_configs.push(config_json.to_owned());
        if s.authorized {
            s.running = true;
            s.last_error = None;
            Ok(StartVpnOutcome::Started)
        } else {
            Ok(StartVpnOutcome::PermissionRequested)
        }
    }

    fn stop_vpn(&self) -> LanpathResult<()> {
        let mut s = self.state.lock().unwrap();
        s.running = false;
        Ok(())
    }

    fn update_vpn_notification(
        &self,
        _show_selection: bool,
        _subscription_name: Option<&str>,
    ) -> LanpathResult<()> {
        Ok(())
    }

    fn request_notification_permission(&self) -> LanpathResult<()> {
        self.state.lock().unwrap().notification_granted = true;
        Ok(())
    }

    fn export_logs(&self) -> LanpathResult<String> {
        let mut s = self.state.lock().unwrap();
        s.exported_logs += 1;
        Ok("Download/Lanpath/Lanpath-logs-test.zip".into())
    }

    fn export_backup(&self, filename: &str, _bytes: &[u8]) -> LanpathResult<String> {
        Ok(format!("Download/Lanpath/{filename}"))
    }

    fn request_pick_backup(&self) -> LanpathResult<()> {
        Ok(())
    }
}

fn start_mobile_app() -> (Headless, tempfile::TempDir, Arc<Mutex<MockState>>) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    ensure_initialized(&root).unwrap();

    // 预置一条可用订阅与本地节点缓存，并写入一条模拟 libbox 日志。
    let store = SubscriptionStore::new(root.clone());
    let sub = store
        .add("主力订阅", "https://example.com/sub.yaml", true, None)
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
    let mut cfg = load_config(&root).unwrap();
    cfg.active_subscription_id = Some(sub.id);
    cfg.save().unwrap();
    std::fs::write(root.join("logs/libbox.log"), "[2026-11-23] libbox ready\n").unwrap();

    let state = Arc::new(Mutex::new(MockState {
        data_dir: root,
        running: false,
        authorized: false,
        notification_granted: false,
        last_error: None,
        started_configs: Vec::new(),
        exported_logs: 0,
    }));
    install_platform(Arc::new(MockPlatform {
        state: Arc::clone(&state),
    }));

    let mut cfg = EngineConfig::new(nsh::root());
    cfg.viewport = Size::new(Points(412.0), Points(915.0));
    let app = Headless::start(cfg).expect("start mobile headless app");
    (app, dir, state)
}

#[test]
fn mobile_mvp_vpn_permission_navigation_logs_and_language_flow() {
    let (mut app, _dir, state) = start_mobile_app();

    // 1. 概览首屏展示真实核心版本、生效订阅与通知权限提醒。
    app.wait_for("未连接").unwrap();
    app.wait_for("text:/主力订阅/").unwrap();
    app.wait_for("通知权限未开启").unwrap();

    // 点击允许通知后，通知提示卡片消失。
    app.press("id:mobile-grant-notifications").unwrap();
    app.wait_for_gone("id:mobile-notification-card", Duration::from_secs(5))
        .unwrap();

    // 2. 首次启动 VPN 触发系统授权；用户取消授权后进入“尚未授权 VPN”且不循环弹窗。
    app.press("id:mobile-vpn-start").unwrap();
    app.wait_for_within("等待系统 VPN 授权…", Duration::from_secs(5))
        .unwrap();
    record_vpn_permission_result(false);
    app.wait_for_within("尚未授权 VPN", Duration::from_secs(5))
        .unwrap();

    // 3. 再次点击启动且已授权 -> 连接成功并可停止。
    state.lock().unwrap().authorized = true;
    app.press("id:mobile-vpn-start").unwrap();
    app.wait_for_within("VPN 已连接", Duration::from_secs(5))
        .unwrap();
    assert!(!state.lock().unwrap().started_configs.is_empty());

    app.wait_for_gone("id:mobile-vpn-start", Duration::from_secs(5))
        .unwrap();
    app.press("id:mobile-vpn-stop").unwrap();
    app.wait_for_within("未连接", Duration::from_secs(5))
        .unwrap();

    // 4. 策略页在未连接时明确提示先在概览启动 VPN。
    app.press("id:mobile-nav-proxies").unwrap();
    app.wait_for("VPN 未运行").unwrap();

    // 4.5 由首页进入订阅管理；新增订阅以弹窗形式弹出，返回后回到首页。
    app.press("id:mobile-nav-overview").unwrap();
    app.wait_for("id:mobile-manage-subs").unwrap();
    app.press("id:mobile-manage-subs").unwrap();
    app.wait_for("id:mobile-sub-add-toggle").unwrap();
    assert!(!app.screen().matches("id:mobile-bottom-nav").unwrap());
    assert!(!app.screen().matches("id:mobile-sub-form").unwrap());
    app.press("id:mobile-sub-more").unwrap();
    let menu_nodes = app.screen().layout_nodes();
    let row_y = |id: &str| {
        menu_nodes
            .iter()
            .find(|n| n.test_id.as_deref() == Some(id))
            .unwrap()
            .bounds
            .origin
            .y
            .0
    };
    let pitch = row_y("mobile-sub-delete") - row_y("mobile-sub-edit");
    assert!((34.0..=36.0).contains(&pitch), "menu pitch {pitch}");
    app.press("id:mobile-sub-edit").unwrap();
    app.wait_for("id:mobile-sub-form").unwrap();
    app.press("id:mobile-sub-cancel").unwrap();
    app.press("id:mobile-sub-more").unwrap();
    app.press("id:mobile-sub-delete").unwrap();
    app.wait_for("id:mobile-sub-delete-confirm").unwrap();
    app.press("id:mobile-sub-delete-cancel").unwrap();
    app.press("id:mobile-sub-add-toggle").unwrap();
    app.wait_for("id:mobile-sub-form").unwrap();
    app.press("id:mobile-sub-cancel").unwrap();
    app.wait_for_gone("id:mobile-sub-form", Duration::from_secs(5))
        .unwrap();
    app.press("id:mobile-more-back").unwrap();
    app.wait_for("id:mobile-bottom-nav").unwrap();

    // 4.6 配置覆写独立至底部悬浮导航，一级页为分类卡片，点入「路由管理」「DNS 管理」进入独立二级页（隐藏底栏）。
    app.press("id:mobile-nav-overwrite").unwrap();
    app.wait_for("id:mobile-overwrite-cat-route").unwrap();
    app.wait_for("id:mobile-overwrite-cat-dns").unwrap();
    app.press("id:mobile-overwrite-cat-route").unwrap();
    app.wait_for("id:mobile-overwrite-route-final").unwrap();
    assert!(!app.screen().matches("id:mobile-bottom-nav").unwrap());
    // 默认只显示表单，视图切换收在菜单中。
    assert!(
        !app.screen()
            .matches("id:mobile-overwrite-mode-json")
            .unwrap()
    );
    assert!(
        !app.screen()
            .matches("id:mobile-overwrite-mode-form")
            .unwrap()
    );
    app.wait_for("id:mobile-overwrite-more").unwrap();
    app.press("id:mobile-overwrite-more").unwrap();
    app.wait_for("id:mobile-overwrite-more-menu").unwrap();
    app.wait_for("id:mobile-overwrite-docs").unwrap();
    app.wait_for("id:mobile-overwrite-reset").unwrap();
    let _ = app.press("id:mobile-overwrite-reset");
    assert!(
        !app.screen()
            .matches("id:mobile-overwrite-reset-modal")
            .unwrap()
    );
    // Dismiss the popover via Android back before interacting with the page.
    app.back().unwrap();
    app.wait_for_gone("id:mobile-overwrite-more-menu", Duration::from_secs(5))
        .unwrap();
    app.wait_for("id:mobile-overwrite-route-resolver").unwrap();
    app.press("id:mobile-overwrite-route-final").unwrap();
    app.wait_for("id:mobile-overwrite-route-final-modal")
        .unwrap();
    app.press("id:mobile-overwrite-route-final-opt-proxy")
        .unwrap();
    app.wait_for_gone(
        "id:mobile-overwrite-route-final-modal",
        Duration::from_secs(5),
    )
    .unwrap();
    app.press("id:mobile-overwrite-more").unwrap();
    app.wait_for("id:mobile-overwrite-more-menu").unwrap();
    app.press("id:mobile-overwrite-mode-json").unwrap();
    app.wait_for("id:mobile-overwrite-editor").unwrap();
    let draft = app
        .screen()
        .input_text("id:mobile-overwrite-editor")
        .unwrap()
        .unwrap();
    let json: serde_json::Value = serde_json::from_str(&draft).unwrap();
    assert_eq!(json["route"]["final"], "proxy");
    app.press("id:mobile-overwrite-more").unwrap();
    app.press("id:mobile-overwrite-mode-form").unwrap();
    app.wait_for("id:mobile-overwrite-route-final").unwrap();
    app.wait_for("未保存").unwrap();
    app.press("id:mobile-overwrite-more").unwrap();
    app.press("id:mobile-overwrite-reset").unwrap();
    app.wait_for("id:mobile-overwrite-reset-modal").unwrap();
    app.press("id:mobile-overwrite-reset-cancel").unwrap();
    app.wait_for_gone("id:mobile-overwrite-reset-modal", Duration::from_secs(5))
        .unwrap();
    app.wait_for_gone("id:mobile-toast-overlay", Duration::from_secs(6))
        .unwrap();
    app.wait_for("未保存").unwrap();
    app.press("id:mobile-overwrite-save").unwrap();
    app.wait_for_gone("未保存", Duration::from_secs(5)).unwrap();
    assert!(!app.screen().matches("id:mobile-toast-overlay").unwrap());
    app.press("id:mobile-overwrite-route-rule-add-toggle")
        .unwrap();
    app.wait_for("id:mobile-overwrite-route-rule-modal")
        .unwrap();
    app.press("id:mobile-overwrite-route-picker").unwrap();
    app.wait_for("id:mobile-overwrite-route-picker-modal")
        .unwrap();
    app.wait_for("id:mobile-picker-tab-single").unwrap();
    app.wait_for("id:mobile-picker-tab-group").unwrap();
    app.press("id:mobile-overwrite-route-picker-modal-close")
        .unwrap();
    app.wait_for_gone(
        "id:mobile-overwrite-route-picker-modal",
        Duration::from_secs(5),
    )
    .unwrap();
    app.press("id:mobile-overwrite-route-rule-cancel").unwrap();
    app.wait_for_gone(
        "id:mobile-overwrite-route-rule-modal",
        Duration::from_secs(5),
    )
    .unwrap();
    app.press("id:mobile-overwrite-back").unwrap();
    app.wait_for("id:mobile-bottom-nav").unwrap();
    app.press("id:mobile-overwrite-cat-dns").unwrap();
    app.wait_for("优先 IPv4").unwrap();
    app.wait_for("直连模式 (direct)").unwrap();
    app.wait_for("全局模式 (global)").unwrap();
    app.press("id:mobile-overwrite-dns-presets-open").unwrap();
    app.wait_for("id:mobile-overwrite-dns-presets-modal")
        .unwrap();
    app.press("id:mobile-overwrite-dns-presets-done").unwrap();
    app.wait_for_gone(
        "id:mobile-overwrite-dns-presets-modal",
        Duration::from_secs(5),
    )
    .unwrap();
    app.wait_for("id:mobile-overwrite-dns-srv-add-toggle")
        .unwrap();
    app.press("id:mobile-overwrite-dns-srv-add-toggle").unwrap();
    app.wait_for("id:mobile-overwrite-dns-srv-modal").unwrap();
    app.press("id:mobile-overwrite-dns-srv-cancel").unwrap();
    app.wait_for_gone("id:mobile-overwrite-dns-srv-modal", Duration::from_secs(5))
        .unwrap();
    app.press("id:mobile-overwrite-back").unwrap();
    app.wait_for("id:mobile-bottom-nav").unwrap();
    app.press("id:mobile-overwrite-cat-outbounds").unwrap();
    app.wait_for("id:mobile-overwrite-outbounds-list").unwrap();
    app.wait_for("id:mobile-overwrite-outbounds-builtin")
        .unwrap();
    app.press("id:mobile-overwrite-region-open").unwrap();
    app.wait_for("id:mobile-overwrite-region-modal").unwrap();
    app.press("id:mobile-overwrite-region-done").unwrap();
    app.wait_for_gone("id:mobile-overwrite-region-modal", Duration::from_secs(5))
        .unwrap();
    app.press("id:mobile-overwrite-outbound-add").unwrap();
    app.wait_for("id:mobile-overwrite-outbound-editor").unwrap();
    app.press("id:mobile-overwrite-ob-cancel").unwrap();
    app.wait_for_gone(
        "id:mobile-overwrite-outbound-editor",
        Duration::from_secs(5),
    )
    .unwrap();
    app.press("id:mobile-overwrite-back").unwrap();
    app.wait_for("id:mobile-bottom-nav").unwrap();

    // 4.7 规则集页的新增/编辑、规则集市场与新建分组均采用统一弹窗，二级页顶部纯返回图标可正常返回。
    app.press("id:mobile-nav-more").unwrap();
    app.press("id:mobile-more-tab-subscriptions").unwrap();
    app.wait_for("id:mobile-sub-add-toggle").unwrap();
    app.press("id:mobile-more-back").unwrap();
    app.wait_for("id:mobile-more-scroll").unwrap();
    app.press("id:mobile-more-tab-app-routing").unwrap();
    app.wait_for("id:mobile-app-more").unwrap();
    app.press("id:mobile-app-more").unwrap();
    app.wait_for("Demo 79").unwrap();
    assert!(!app.screen().matches("Demo 80").unwrap());
    app.type_text("id:mobile-app-routing-search", "app80")
        .unwrap();
    app.wait_for("Demo 80").unwrap();
    app.press("id:mobile-app-choice").unwrap();
    app.press("id:mobile-app-choice-direct").unwrap();
    app.wait_for_gone("id:mobile-app-choice-modal", Duration::from_secs(5))
        .unwrap();
    assert!(
        lanpath_client::rules::load_rules(_dir.path())
            .unwrap()
            .iter()
            .any(|r| r.target == "com.example.app80"
                && r.action == lanpath_client::rules::RuleAction::Direct)
    );
    app.press("id:mobile-app-choice").unwrap();
    app.press("id:mobile-app-choice-default").unwrap();
    app.wait_for_gone("id:mobile-app-choice-modal", Duration::from_secs(5))
        .unwrap();
    assert!(
        !lanpath_client::rules::load_rules(_dir.path())
            .unwrap()
            .iter()
            .any(|r| r.target == "com.example.app80")
    );
    app.press("id:mobile-more-back").unwrap();
    app.press("id:mobile-more-tab-rules").unwrap();
    app.press("id:mobile-rule-add-toggle").unwrap();
    app.type_text("id:mobile-rule-target", "priority.example")
        .unwrap();
    app.press("id:mobile-rule-save").unwrap();
    app.wait_for("priority.example").unwrap();
    app.press("id:mobile-rule-edit").unwrap();
    app.clear("id:mobile-rule-target").unwrap();
    app.type_text("id:mobile-rule-target", "edited.example")
        .unwrap();
    app.press("id:mobile-rule-action-direct").unwrap();
    app.press("id:mobile-rule-save").unwrap();
    app.wait_for("edited.example").unwrap();
    let lists = lanpath_client::rules::builtins::texts(_dir.path()).unwrap();
    assert_eq!(lists[0], "suffix edited.example");
    assert!(lists[1].is_empty());
    assert!(!app.screen().matches("id:mobile-toast-overlay").unwrap());
    app.press("id:mobile-rule-add-member").unwrap();
    app.type_text("id:mobile-rule-target", "edited.example")
        .unwrap();
    app.press("id:mobile-rule-save").unwrap();
    app.wait_for("id:mobile-rule-error").unwrap();
    app.press("id:mobile-rule-cancel").unwrap();
    app.press("id:mobile-rule-sort").unwrap();
    app.wait_for("id:mobile-rule-move-down").unwrap();
    app.press("id:mobile-rule-sort").unwrap();
    app.type_text("id:mobile-rules-search", "edited").unwrap();
    app.wait_for("edited.example").unwrap();
    app.press("id:mobile-rule-expand").unwrap();
    app.wait_for_gone("id:mobile-rule-edit", Duration::from_secs(5))
        .unwrap();
    app.press("id:mobile-rule-expand").unwrap();
    app.wait_for("id:mobile-rule-edit").unwrap();
    app.clear("id:mobile-rules-search").unwrap();
    app.type_text("id:mobile-rules-search", "missing.invalid")
        .unwrap();
    app.wait_for("没有匹配的规则，请修改关键词。").unwrap();
    app.clear("id:mobile-rules-search").unwrap();
    app.press("id:mobile-rule-edit").unwrap();
    app.press("id:mobile-rule-delete").unwrap();
    app.wait_for("id:mobile-rule-delete-confirm").unwrap();
    app.press("id:mobile-rule-delete-cancel").unwrap();
    app.wait_for("id:mobile-rule-form").unwrap();
    app.press("id:mobile-rule-delete").unwrap();
    app.press("id:mobile-rule-delete-ok").unwrap();
    app.wait_for_gone("edited.example", Duration::from_secs(5))
        .unwrap();
    app.press("id:mobile-more-back").unwrap();
    use lanpath_client::rulesets::{
        RuleSetEntry, RuleSetFormat, RuleSetRemoteState, RuleSetSource, RuleSetStore,
    };
    let store = RuleSetStore::new(_dir.path().to_path_buf());
    let mut manifest = store.load_manifest().unwrap();
    manifest.items.push(RuleSetEntry {
        id: uuid::Uuid::new_v4().to_string(),
        tag: "demo-cn".into(),
        name: "Demo".into(),
        category: "custom".into(),
        source: RuleSetSource::Remote {
            url: "https://example.com/demo.srs".into(),
            format: RuleSetFormat::Binary,
        },
        remote_state: RuleSetRemoteState::default(),
        created_at: 1,
    });
    store.save_manifest(&manifest).unwrap();
    app.press("id:mobile-more-tab-rulesets").unwrap();
    app.type_text("id:mobile-rulesets-search", "DEMO").unwrap();
    app.wait_for("demo-cn").unwrap();
    app.press("id:mobile-ruleset-more").unwrap();
    app.press("id:mobile-ruleset-delete").unwrap();
    app.wait_for("id:mobile-ruleset-delete-confirm").unwrap();
    app.press("id:mobile-ruleset-delete-cancel").unwrap();
    assert!(
        store
            .load_manifest()
            .unwrap()
            .items
            .iter()
            .any(|e| e.tag == "demo-cn")
    );
    app.press("id:mobile-ruleset-more").unwrap();
    app.press("id:mobile-ruleset-delete").unwrap();
    app.press("id:mobile-ruleset-delete-ok").unwrap();
    app.wait_for("没有匹配的规则集").unwrap();
    app.clear("id:mobile-rulesets-search").unwrap();
    assert!(!app.screen().matches("id:mobile-ruleset-more").unwrap());
    app.wait_for("id:mobile-ruleset-add-toggle").unwrap();
    app.press("id:mobile-ruleset-add-toggle").unwrap();
    app.wait_for("id:mobile-ruleset-form").unwrap();
    app.press("id:mobile-ruleset-cancel").unwrap();
    app.wait_for_gone("id:mobile-ruleset-form", Duration::from_secs(5))
        .unwrap();
    app.press("id:mobile-ruleset-group-add").unwrap();
    app.wait_for("id:mobile-ruleset-group-editor").unwrap();
    app.press("id:mobile-ruleset-group-cancel").unwrap();
    app.wait_for_gone("id:mobile-ruleset-group-editor", Duration::from_secs(5))
        .unwrap();
    app.press("id:mobile-more-back").unwrap();
    app.wait_for("id:mobile-bottom-nav").unwrap();

    app.press("id:mobile-more-tab-diagnostics").unwrap();
    app.wait_for("text:/正常 .*未连接 1/").unwrap();
    app.press("id:mobile-diag-toggle").unwrap();
    app.wait_for("text:/已缓存 .* 个规则集/").unwrap();
    app.press("id:mobile-diag-toggle").unwrap();
    app.type_text("id:mobile-domain-target", "www.kimi.com")
        .unwrap();
    app.press("id:mobile-domain-check").unwrap();
    app.wait_for("id:mobile-domain-result").unwrap();
    app.wait_for("text:/预计出口/").unwrap();
    app.press("id:mobile-diag-run").unwrap();
    app.wait_for("text:/正常 .*未连接 1/").unwrap();
    app.press("id:mobile-more-back").unwrap();

    // 5. 验证备份预览与取消恢复、日志搜索与导出、设置中的语言切换。
    app.press("id:mobile-more-tab-backup").unwrap();
    app.wait_for("id:mobile-backup-pick").unwrap();
    assert!(
        !app.screen()
            .matches("id:mobile-backup-import-password")
            .unwrap()
    );
    app.press("id:mobile-backup-tab-export").unwrap();
    app.type_text("id:mobile-backup-export-password", "short")
        .unwrap();
    app.wait_for("id:mobile-backup-password-error").unwrap();
    app.press("id:mobile-backup-gen-password").unwrap();
    app.wait_for_gone("id:mobile-backup-password-error", Duration::from_secs(5))
        .unwrap();
    assert!(!app.screen().matches("id:mobile-toast-overlay").unwrap());
    app.press("id:mobile-backup-tab-import").unwrap();
    app.wait_for("id:mobile-backup-pick").unwrap();
    let password = "temporary-test-only";
    let bytes = lanpath_client::backup::BackupService::new(_dir.path().to_path_buf())
        .export(password, None)
        .unwrap();
    nsh::platform::record_backup_pick_result(
        Some(nsh::platform::PickedBackupFile {
            name: "test.zip.age".into(),
            bytes,
        }),
        None,
    );
    app.wait_for("id:mobile-backup-import-password").unwrap();
    app.type_text("id:mobile-backup-import-password", password)
        .unwrap();
    app.press("id:mobile-backup-decrypt").unwrap();
    app.wait_for_within("id:mobile-backup-request-restore", Duration::from_secs(30))
        .unwrap();
    app.clear("id:mobile-backup-import-password").unwrap();
    app.wait_for_gone("id:mobile-backup-request-restore", Duration::from_secs(5))
        .unwrap();
    app.type_text("id:mobile-backup-import-password", password)
        .unwrap();
    app.press("id:mobile-backup-decrypt").unwrap();
    app.wait_for_within("id:mobile-backup-request-restore", Duration::from_secs(30))
        .unwrap();
    app.press("id:mobile-backup-request-restore").unwrap();
    app.press("id:mobile-backup-restore-cancel").unwrap();
    app.wait_for_gone("id:mobile-backup-restore-modal", Duration::from_secs(5))
        .unwrap();
    app.press("id:mobile-more-back").unwrap();
    app.press("id:mobile-more-tab-logs").unwrap();
    app.wait_for("id:mobile-logs-view-libbox").unwrap();
    app.wait_for("id:mobile-logs-view-app").unwrap();
    app.wait_for("text:/libbox ready/").unwrap();
    std::fs::write(
        _dir.path().join("logs/libbox.log"),
        "libbox ready\n".repeat(100),
    )
    .unwrap();
    app.press("id:mobile-logs-refresh").unwrap();
    let search_y = |app: &Headless| {
        app.screen()
            .layout_nodes()
            .into_iter()
            .find(|n| n.test_id.as_deref() == Some("mobile-logs-search"))
            .unwrap()
            .bounds
            .origin
            .y
    };
    let y = search_y(&app);
    app.scroll("id:mobile-logs-body", Points(240.)).unwrap();
    assert_eq!(search_y(&app), y);
    app.type_text("id:mobile-logs-search", "NOT-PRESENT")
        .unwrap();
    app.wait_for("没有匹配的行，请修改关键词。").unwrap();
    app.press("id:mobile-logs-view-app").unwrap();
    app.wait_for("text:/Lanpath mobile initialized/").unwrap();
    app.press("id:mobile-logs-view-libbox").unwrap();
    app.wait_for("text:/libbox ready/").unwrap();
    app.press("id:mobile-logs-export").unwrap();
    app.wait_for_within("text:/Download\\/Lanpath/", Duration::from_secs(5))
        .unwrap();
    assert_eq!(state.lock().unwrap().exported_logs, 1);

    app.press("id:mobile-more-back").unwrap();
    // 5.5 「更多 → 其他」独立承载「关于」与「免责声明」两个二级页，「设置」内不再混排关于卡片。
    // The dismissible notification stack can still cover the lower rows.
    app.wait_for_gone("id:mobile-toast-overlay", Duration::from_secs(6))
        .unwrap();
    app.press("id:mobile-more-tab-about").unwrap();
    app.wait_for("id:mobile-about-hero").unwrap();
    app.wait_for("id:mobile-about-check-update").unwrap();
    app.wait_for("循径而行,径达悠远").unwrap();
    app.wait_for("text:https://github.com/ybakiame/lanpath")
        .unwrap();
    assert!(!app.screen().matches("id:mobile-bottom-nav").unwrap());
    app.press("id:mobile-more-back").unwrap();
    app.wait_for("id:mobile-bottom-nav").unwrap();

    app.press("id:mobile-more-tab-disclaimer").unwrap();
    app.wait_for("id:mobile-disclaimer-clauses").unwrap();
    app.wait_for("使用须知与免责声明").unwrap();
    app.press("id:mobile-more-back").unwrap();
    app.wait_for("id:mobile-bottom-nav").unwrap();

    app.press("id:mobile-more-tab-appearance").unwrap();
    assert!(!app.screen().matches("id:mobile-about-card").unwrap());
    let layout = app.screen().layout_nodes();
    let rect = |id: &str| {
        layout
            .iter()
            .find(|n| n.test_id.as_deref() == Some(id))
            .unwrap()
            .bounds
    };
    let appearance = rect("mobile-appearance-card");
    let network = rect("mobile-settings-network");
    assert!(network.origin.y.0 >= appearance.origin.y.0 + appearance.size.height.0);
    assert!(network.size.height.0 >= 48.);
    app.press("id:mobile-settings-network").unwrap();
    app.wait_for("id:mobile-switch-ipv6").unwrap();
    app.type_text("id:mobile-github-proxy-input", "bad")
        .unwrap();
    app.wait_for("id:mobile-prefix-error").unwrap();
    app.clear("id:mobile-github-proxy-input").unwrap();
    app.wait_for_gone("id:mobile-prefix-error", Duration::from_secs(5))
        .unwrap();
    app.press("id:mobile-settings-network-modal-close").unwrap();
    app.press("id:mobile-theme-ocean").unwrap();
    assert!(!app.screen().matches("id:mobile-toast-overlay").unwrap());
    app.wait_for_gone("id:mobile-toast-overlay", Duration::from_secs(6))
        .unwrap();
    app.press("id:mobile-style-midnight").unwrap();
    assert!(!app.screen().matches("id:mobile-toast-overlay").unwrap());
    let saved = || {
        lanpath_client::settings::load_app_section::<serde_json::Value>(_dir.path(), "ui")
            .unwrap()
            .unwrap()
    };
    assert_eq!(saved()["style"], "midnight");
    assert_eq!(saved()["theme"], "ocean");
    app.press("id:mobile-theme-custom").unwrap();
    app.press("id:mobile-pick-primary").unwrap();
    app.wait_for("id:color-picker-lightness").unwrap();
    let channel = "id:color-picker-lightness";
    assert!(
        app.screen()
            .layout(channel)
            .unwrap()
            .unwrap()
            .bounds
            .size
            .height
            .0
            >= 48.0
    );
    let before = app
        .screen()
        .input_text("id:mobile-custom-primary")
        .unwrap()
        .unwrap()
        .to_owned();
    app.drag(
        channel,
        nsh_core::geometry::point(Points(36.), Points(0.)),
        nsh_testing::DragOptions::default(),
    )
    .unwrap();
    assert_ne!(
        app.screen()
            .input_text("id:mobile-custom-primary")
            .unwrap()
            .unwrap(),
        before
    );
    assert_eq!(saved()["theme"], "ocean");
    app.press("id:mobile-pick-primary").unwrap();
    app.wait_for_gone("id:mobile-custom-picker", Duration::from_secs(3))
        .unwrap();
    app.press("id:mobile-custom-cancel").unwrap();
    assert_eq!(saved()["theme"], "ocean");
    app.press("id:mobile-theme-custom").unwrap();
    app.clear("id:mobile-custom-primary").unwrap();
    app.wait_for("text:/请输入六位/").unwrap();
    assert_eq!(saved()["theme"], "ocean");
    app.type_text("id:mobile-custom-primary", "#aa3377")
        .unwrap();
    app.set_viewport(Size::new(Points(320.), Points(700.)))
        .unwrap();
    app.set_environment("large text", |env| env.font_scale = 1.5)
        .unwrap();
    app.press("id:mobile-lang-en").unwrap();
    app.wait_for("Appearance & Language").unwrap();
    let nodes = app.screen().layout_nodes();
    let bounds = |id: &str| {
        nodes
            .iter()
            .find(|n| n.test_id.as_deref() == Some(id))
            .unwrap()
            .bounds
    };
    assert!(bounds("mobile-theme-custom").origin.y.0 > bounds("mobile-theme-auto").origin.y.0);
    assert!(bounds("mobile-style-midnight").origin.y.0 > bounds("mobile-style-lanpath").origin.y.0);
    assert!(bounds("mobile-custom-primary").size.width.0 > 190.);
    assert!(bounds("mobile-mode-light").origin.y.0 > bounds("mobile-mode-system").origin.y.0);
    assert!(bounds("mobile-lang-en").origin.y.0 > bounds("mobile-lang-zh").origin.y.0);
    assert_eq!(
        app.screen().input_text("id:mobile-custom-primary").unwrap(),
        Some("#aa3377")
    );
    app.set_environment("normal text", |env| env.font_scale = 1.)
        .unwrap();
    app.set_viewport(Size::new(Points(412.), Points(915.)))
        .unwrap();
    app.press("id:mobile-custom-apply").unwrap();
    assert!(
        saved()["custom_theme"]
            .as_str()
            .unwrap()
            .starts_with("#aa3377,")
    );
    assert_eq!(saved()["theme"], "custom");
    assert_eq!(
        saved()["custom_theme"].as_str().unwrap().split(',').count(),
        4
    );
    app.press("id:mobile-theme-auto").unwrap();
    assert_eq!(saved()["theme"], "auto");
    assert!(
        saved()["custom_theme"]
            .as_str()
            .unwrap()
            .starts_with("#aa3377,")
    );
    app.wait_for_within("Appearance & Language", Duration::from_secs(5))
        .unwrap();
    // 二级页自动收起底部导航栏，返回「更多」列表后恢复显示，并验证英文关于页 slogan。
    app.press("id:mobile-more-back").unwrap();
    app.wait_for_within("Overview", Duration::from_secs(5))
        .unwrap();
    app.press("id:mobile-more-tab-diagnostics").unwrap();
    app.wait_for("text:/OK .*1 disconnected/").unwrap();
    app.press("id:mobile-diag-toggle").unwrap();
    app.wait_for("text:/rule sets cached/").unwrap();
    app.press("id:mobile-more-back").unwrap();
    app.set_viewport(Size::new(Points(320.), Points(600.)))
        .unwrap();
    let about_y = |app: &Headless| {
        app.screen()
            .layout_nodes()
            .into_iter()
            .find(|n| n.test_id.as_deref() == Some("mobile-more-tab-about"))
            .unwrap()
            .bounds
            .origin
            .y
            .0
    };
    let initial_y = about_y(&app);
    app.scroll("id:mobile-more-scroll", Points(360.0)).unwrap();
    let scrolled_y = about_y(&app);
    assert!(scrolled_y < initial_y);
    app.press("id:mobile-more-tab-about").unwrap();
    app.wait_for_within("Follow the Path, Reach the Far", Duration::from_secs(5))
        .unwrap();
    app.press("id:mobile-more-back").unwrap();
    app.wait_for("id:mobile-more-scroll").unwrap();
    let restored_y = about_y(&app);
    assert!(
        (restored_y - scrolled_y).abs() < 1.,
        "before={initial_y} scrolled={scrolled_y} restored={restored_y}"
    );
}
