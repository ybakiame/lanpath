//! Unit tests for ops modules.

#[test]
fn build_download_url_latest() {
    let url = super::build_download_url("owner/repo", "latest", "asset.tar.gz");
    assert_eq!(
        url,
        "https://github.com/owner/repo/releases/latest/download/asset.tar.gz"
    );
}

#[test]
fn build_download_url_tagged() {
    let url = super::build_download_url("owner/repo", "v1.2.3", "asset.tar.gz");
    assert_eq!(
        url,
        "https://github.com/owner/repo/releases/download/v1.2.3/asset.tar.gz"
    );
}

#[test]
fn build_download_url_tagged_no_v() {
    let url = super::build_download_url("owner/repo", "1.2.3", "asset.tar.gz");
    assert_eq!(
        url,
        "https://github.com/owner/repo/releases/download/v1.2.3/asset.tar.gz"
    );
}

#[test]
fn agent_install_requires_secure_urls_and_valid_secrets() {
    use super::install::validate_agent_install_args;

    validate_agent_install_args("https://panel.example.com:443", "token", None, None).unwrap();
    validate_agent_install_args("http://127.0.0.1:50052", "token", None, None).unwrap();
    validate_agent_install_args("http://localhost:50052", "token", None, None).unwrap();

    for url in [
        "http://panel.example.com:50052",
        "https://user:password@panel.example.com",
        "not-a-url",
    ] {
        assert!(validate_agent_install_args(url, "token", None, None).is_err());
    }
    assert!(validate_agent_install_args("https://panel.example.com", "", None, None).is_err());
    assert!(
        validate_agent_install_args("https://panel.example.com", "token\nINJECTED=1", None, None)
            .is_err()
    );
    assert!(
        validate_agent_install_args("https://panel.example.com", "token", Some("bad-id"), None)
            .is_err()
    );
}

#[test]
fn agent_unit_reads_token_from_environment_not_command_line() {
    assert!(!super::AGENT_UNIT.contains("--token"));
    assert!(super::AGENT_UNIT.contains("EnvironmentFile=-/etc/proxy-panel/agent.env"));
    assert!(super::AGENT_UNIT.contains("UMask=0077"));
    assert!(super::HUB_UNIT.contains("UMask=0077"));
}

#[test]
fn parse_sha256_from_sums_ok() {
    let sums = "abc123  file.tar.gz\ndef456  other.tar.gz\n";
    assert_eq!(
        super::download::parse_sha256_from_sums(sums, "file.tar.gz"),
        Some("abc123".to_string())
    );
    assert_eq!(
        super::download::parse_sha256_from_sums(sums, "other.tar.gz"),
        Some("def456".to_string())
    );
    assert_eq!(
        super::download::parse_sha256_from_sums(sums, "missing.tar.gz"),
        None
    );
}

#[test]
fn parse_sha256_skips_comments_and_empty() {
    let sums = "# comment\n\nabc123  file.tar.gz\n";
    assert_eq!(
        super::download::parse_sha256_from_sums(sums, "file.tar.gz"),
        Some("abc123".to_string())
    );
}

#[test]
fn parse_version_from_output_ok() {
    assert_eq!(
        super::download::parse_version_from_output("lanpath-panel 0.3.3"),
        Some("0.3.3".to_string())
    );
    assert_eq!(
        super::download::parse_version_from_output("lanpath-panel-hub 0.3.3\n"),
        Some("0.3.3".to_string())
    );
    assert_eq!(
        super::download::parse_version_from_output("some-tool 1.0.0-beta.2"),
        Some("1.0.0-beta.2".to_string())
    );
}

#[test]
fn parse_version_from_output_empty() {
    assert_eq!(super::download::parse_version_from_output(""), None);
    assert_eq!(super::download::parse_version_from_output("\n"), None);
}

#[test]
fn backup_path_format() {
    use std::path::PathBuf;
    let p = super::fsutil::backup_path("lanpath-panel-hub", "0.3.3");
    assert_eq!(
        p,
        PathBuf::from("/opt/proxy-panel/backup/lanpath-panel-hub.0.3.3.bak")
    );
}

#[test]
fn finds_current_and_legacy_bundled_web_assets() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(temp.path().join("web/dist")).unwrap();
    assert_eq!(
        super::fsutil::find_web_dist(temp.path()),
        Some(temp.path().join("web/dist"))
    );

    std::fs::remove_dir_all(temp.path().join("web")).unwrap();
    std::fs::create_dir(temp.path().join("dist")).unwrap();
    assert_eq!(
        super::fsutil::find_web_dist(temp.path()),
        Some(temp.path().join("dist"))
    );

    std::fs::remove_dir(temp.path().join("dist")).unwrap();
    assert_eq!(super::fsutil::find_web_dist(temp.path()), None);
}

#[tokio::test]
async fn restores_binary_and_web_from_retained_copies() {
    let temp = tempfile::tempdir().unwrap();
    let binary = temp.path().join("bin/lanpath-panel-hub");
    let web = temp.path().join("opt/web/dist");
    let binary_backup = temp.path().join("backup/hub.bak");
    let web_backup = temp.path().join("backup/web.bak");
    tokio::fs::create_dir_all(binary.parent().unwrap())
        .await
        .unwrap();
    tokio::fs::create_dir_all(&web).await.unwrap();
    tokio::fs::create_dir_all(web_backup.join("assets"))
        .await
        .unwrap();
    tokio::fs::write(&binary, "new binary").await.unwrap();
    tokio::fs::write(web.join("index.html"), "new web")
        .await
        .unwrap();
    tokio::fs::write(&binary_backup, "old binary")
        .await
        .unwrap();
    tokio::fs::write(web_backup.join("assets/app.js"), "old web")
        .await
        .unwrap();

    super::upgrade::restore_path(Some(&binary_backup), &binary)
        .await
        .unwrap();
    super::upgrade::restore_path(Some(&web_backup), &web)
        .await
        .unwrap();

    assert_eq!(
        tokio::fs::read_to_string(&binary).await.unwrap(),
        "old binary"
    );
    assert_eq!(
        tokio::fs::read_to_string(web.join("assets/app.js"))
            .await
            .unwrap(),
        "old web"
    );
    assert!(!web.join("index.html").exists());
    assert!(binary_backup.exists());
    assert!(web_backup.exists());
}
