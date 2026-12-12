//! 可选的 Windows 真实核心校验（显式传入测试二进制，普通测试跳过）。
use super::*;
use serde_json::json;
use std::process::Command;

#[tokio::test]
#[ignore = "set LANPATH_TEST_SINGBOX to official test binaries"]
async fn quick_rules_and_typescript_pass_real_sing_box_validator() {
    let singbox = std::env::var_os("LANPATH_TEST_SINGBOX").expect("test sing-box path");
    let root = tempfile::tempdir().unwrap();
    let rules=parse_lines("domain example.com -> direct\nsuffix example.org -> proxy\nkeyword ads -> reject\ncidr 10.0.0.0/8 -> direct\ncidr 2001:db8::/32 -> direct\nport 443 -> proxy\nport 8000-9000 -> reject\nprocess not-running-test.exe -> direct").unwrap();
    let js = crate::ts_override::compile("function main(config: any) { return config; }").unwrap();
    let mut sb = json!({"inbounds":[],"outbounds":[{"tag":"direct","type":"direct"},{"tag":"proxy","type":"direct"}],"route":{"rules":[],"final":"direct"}});
    lanpath_client::apply_singbox_rules(&mut sb, &rules);
    normalize_singbox_ports(&mut sb);
    sb = lanpath_client::profile::apply_js_override(sb, &js)
        .await
        .unwrap();
    let path = root.path().join("sing-box.json");
    std::fs::write(&path, serde_json::to_vec_pretty(&sb).unwrap()).unwrap();
    let output = Command::new(singbox)
        .arg("check")
        .arg("-c")
        .arg(&path)
        .arg("-D")
        .arg(root.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
#[ignore = "set LANPATH_TEST_SINGBOX to a sing-box 1.14 binary"]
fn default_sets_and_all_condition_types_pass_real_core_check() {
    let singbox = std::env::var_os("LANPATH_TEST_SINGBOX").unwrap();
    let root = tempfile::tempdir().unwrap();
    let service = Rules::for_root(root.path()).unwrap();
    lanpath_client::settings::persist_app_section(root.path(),"core",&json!({"type":"sing-box","channel":"stable","current":{"version":"1.14.4","path":"cores/sing-box/1.14.4/sing-box.exe"}})).unwrap();
    builtins::initialize(root.path()).unwrap();
    for input in [
        "",
        "domain blocked.example -> block\ndomain example.com -> direct\nsuffix kimi.com -> direct\nkeyword abc -> proxy\ncidr 10.0.0.0/8 -> proxy\nprocess sample.exe -> block\nport 443 -> reject\nport 100-200 -> block",
    ] {
        if !input.is_empty() {
            service.add_lines(input, false).unwrap();
        }
        let mut config = json!({"outbounds":[{"tag":"direct","type":"direct"},{"tag":"proxy","type":"direct"}],"route":{"rules":[],"final":"direct"}});
        use lanpath_client::singbox_overwrite::{SingboxSliceKind, default_slice_value};
        config["dns"] = default_slice_value(SingboxSliceKind::Dns)["dns"].take();
        config["route"] = default_slice_value(SingboxSliceKind::Route)["route"].take();
        config["route"]["final"] = json!("direct");
        apply_singbox_rules(&mut config, &service.load().unwrap());
        let entries = lanpath_client::rulesets::RuleSetStore::new(root.path().to_owned())
            .load()
            .unwrap();
        dns::align(&mut config, &entries).unwrap();
        for entry in &entries {
            let lanpath_client::rulesets::RuleSetSource::Manual { content } = &entry.source else {
                panic!()
            };
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(content).unwrap()["version"],
                5
            );
        }
        assert!(
            lanpath_client::rulesets::apply_managed_rule_sets(root.path(), &mut config, &entries)
                .is_empty()
        );
        let path = root.path().join("test.json");
        std::fs::write(&path, serde_json::to_vec(&config).unwrap()).unwrap();
        let result = Command::new(&singbox)
            .arg("check")
            .arg("-D")
            .arg(root.path())
            .arg("-c")
            .arg(path)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
}
