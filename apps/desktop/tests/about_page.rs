//! Headless 测试：桌面端「关于」页展示品牌信息、中英文 Slogan、项目地址、
//! 阶段 A 检查更新入口与完整 5 条免责声明，并响应中英语言热切换。

mod common;

use common::{data_root, start_app, texts};

#[test]
fn about_page_renders_brand_slogan_repo_update_action_and_disclaimer() {
    let (_dir, mut entries) = data_root();
    entries.insert("language".into(), "zh-CN".into());
    let (mut app, _) = start_app(entries);
    common::wait_ready(&mut app);

    common::navigate(&mut app, "关于");
    app.wait_for("id:about-page").unwrap();
    app.wait_for("id:about-check-update").unwrap();
    app.wait_for("id:about-disclaimer-card").unwrap();

    let seen = texts(&app);
    for expected in [
        "岚径 · Lanpath",
        "循径而行,径达悠远",
        "https://github.com/ybakiame/lanpath",
        "AGPL-3.0-or-later",
        "检查更新",
        "免责声明",
        "合法合规使用",
        "不提供任何代理服务",
    ] {
        assert!(
            seen.iter().any(|t| t.contains(expected)),
            "missing `{expected}` in {seen:?}"
        );
    }

    // 切换英文后再次进入「关于」页验证英文 Slogan 与免责声明。
    common::navigate(&mut app, "外观");
    app.wait_for("English").unwrap();
    app.press("English").unwrap();
    common::navigate(&mut app, "About");
    app.wait_for("Follow the Path, Reach the Far").unwrap();
    app.wait_for("Check for Updates").unwrap();
    app.wait_for("Disclaimer").unwrap();
}

#[test]
fn update_check_shows_a_sized_spinner_until_the_response_arrives() {
    let path = "/https://api.github.com/repos/ybakiame/lanpath/releases?per_page=100";
    let server = common::TestServer::new(vec![common::TestRoute::ok(path, "[]")]);
    server.pause_requests(true);
    let (dir, entries) = data_root();
    common::init_root_then(&entries, dir.path(), |root| {
        let mut cfg = lanpath_client::ClientConfig::load_for_requests(root).unwrap();
        cfg.github_proxy_prefix = server.url("/");
        cfg.save().unwrap();
    });
    let mut app = start_app(entries).0;
    common::wait_ready(&mut app);
    common::navigate(&mut app, "关于");
    app.press("id:about-check-update").unwrap();
    app.wait_for("id:about-check-update >> id:spinner-rotation >> id:spinner-ring")
        .unwrap();
    app.wait_for("正在检查…").unwrap();
    common::assert_action_height(&app, &["about-check-update"], 32.);
    let ring = app
        .screen()
        .layout_nodes()
        .into_iter()
        .find(|node| node.test_id.as_deref() == Some("spinner-ring"))
        .unwrap();
    assert_eq!(ring.bounds.size.width.0, 16.);
    assert_eq!(ring.bounds.size.height.0, 16.);
    server.pause_requests(false);
    app.wait_for("id:about-update-ok").unwrap();
    app.wait_for("检查更新").unwrap();
    assert!(
        !app.screen()
            .matches("id:about-check-update >> id:spinner-ring")
            .unwrap()
    );
    assert_eq!(server.count_path(path), 1);
}
