use super::*;
use crate::generator::ProxyNode;
use serde_json::json;

fn reality_node() -> ProxyNode {
    ProxyNode {
        name: "test-reality".into(),
        protocol: ProtocolType::VlessReality,
        server: "1.2.3.4".into(),
        port: 443,
        settings: json!({
            "id": "",
            "clients": [{"id": "a4a4a4a4-a4a4-a4a4-a4a4-a4a4a4a4a4a4"}],
            "flow": "xtls-rprx-vision",
            "public_key": "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB",
            "server_names": ["example.com", "www.example.com"],
            "short_id": ["0123456789abcdef"],
            "fingerprint": "chrome"
        }),
        tls: None,
    }
}

#[test]
fn vless_reality_outbound_has_reality_tls() {
    let outbound = build_vless_reality_outbound(&reality_node()).unwrap();
    assert_eq!(outbound["type"], "vless");
    assert_eq!(outbound["server"], "1.2.3.4");
    assert_eq!(outbound["server_port"], 443);
    assert_eq!(outbound["flow"], "xtls-rprx-vision");
    assert_eq!(outbound["packet_encoding"], "xudp");
    assert_eq!(outbound["tls"]["enabled"], true);
    assert_eq!(outbound["tls"]["server_name"], "example.com");
    assert_eq!(
        outbound["tls"]["reality"]["public_key"],
        "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB"
    );
    assert_eq!(outbound["tls"]["reality"]["short_id"], "0123456789abcdef");
    assert_eq!(outbound["tls"]["utls"]["fingerprint"], "chrome");
}

#[test]
fn hysteria2_outbound_insecure_when_no_real_certificate() {
    let node = ProxyNode {
        name: "test-hy2".into(),
        protocol: ProtocolType::Hysteria2,
        server: "1.2.3.4".into(),
        port: 8443,
        settings: json!({
            "clients": [{"password": "hy2-secret"}],
        }),
        tls: Some(json!({ "serverName": "hy2.example.com" })),
    };
    let outbound = build_hysteria2_outbound(&node).unwrap();
    assert_eq!(outbound["tls"]["insecure"], true);
    assert_eq!(outbound["tls"]["alpn"], json!(["h3"]));
}

#[test]
fn hysteria2_outbound_verifies_when_acme_domain_present() {
    let node = ProxyNode {
        name: "test-hy2".into(),
        protocol: ProtocolType::Hysteria2,
        server: "1.2.3.4".into(),
        port: 8443,
        settings: json!({
            "clients": [{"password": "hy2-secret"}],
        }),
        tls: Some(json!({ "domain": "hy2.example.com" })),
    };
    let outbound = build_hysteria2_outbound(&node).unwrap();
    assert_eq!(outbound["tls"]["insecure"], false);
    assert_eq!(outbound["tls"]["alpn"], json!(["h3"]));
}

#[test]
fn vless_reality_outbound_requires_public_key() {
    let mut node = reality_node();
    node.settings["public_key"] = json!("");
    let err = build_vless_reality_outbound(&node).unwrap_err();
    assert!(err.to_string().contains("public_key"));
}

// --- Template rendering tests ---

/// A minimal template that references both placeholders, mimicking the
/// structure of the built-in template (groups declared by the template
/// itself).
const BUILTIN_TEMPLATE: &str = r#"{
    "outbounds": [
        "<OUTBOUND_REPLACE>",
        {
            "type": "selector",
            "tag": "proxy",
            "outbounds": ["<NODE_REPLACE>"]
        },
        {
            "type": "selector",
            "tag": "global",
            "outbounds": ["proxy", "<NODE_REPLACE>", "direct"]
        },
        {
            "type": "direct",
            "tag": "direct"
        }
    ]
}"#;

#[test]
fn render_template_splices_outbound_elements_not_array() {
    let outbounds = vec![
        json!({"type": "vless", "tag": "node1", "server": "1.2.3.4"}),
        json!({"type": "hysteria2", "tag": "node2", "server": "5.6.7.8"}),
    ];
    let names = vec!["node1".into(), "node2".into()];
    let result = render_template(BUILTIN_TEMPLATE.to_string(), &outbounds, &names).unwrap();
    let outbounds_arr = result["outbounds"].as_array().unwrap();
    // 2 nodes + proxy + global + direct = 5
    assert_eq!(outbounds_arr.len(), 5);
    // First element must be an object, NOT an array (no double-nesting)
    assert!(outbounds_arr[0].is_object());
    assert_eq!(outbounds_arr[0]["tag"], "node1");
    assert_eq!(outbounds_arr[1]["tag"], "node2");
    // proxy selector
    assert_eq!(outbounds_arr[2]["tag"], "proxy");
    let proxy_obs: Vec<&str> = outbounds_arr[2]["outbounds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(proxy_obs, vec!["node1", "node2"]);
    // global selector
    assert_eq!(outbounds_arr[3]["tag"], "global");
    let global_obs: Vec<&str> = outbounds_arr[3]["outbounds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(global_obs, vec!["proxy", "node1", "node2", "direct"]);
    // direct
    assert_eq!(outbounds_arr[4]["type"], "direct");
}

#[test]
fn render_template_empty_outbounds_produces_valid_json() {
    let outbounds: Vec<Value> = vec![];
    let names: Vec<String> = vec![];
    let result = render_template(BUILTIN_TEMPLATE.to_string(), &outbounds, &names).unwrap();
    let outbounds_arr = result["outbounds"].as_array().unwrap();
    // With 0 nodes: proxy (with ["null"] from placeholder fallback),
    // global (with ["proxy","direct"]), and direct
    assert_eq!(outbounds_arr.len(), 3);
    assert_eq!(outbounds_arr[0]["tag"], "proxy");
    assert_eq!(outbounds_arr[1]["tag"], "global");
    assert_eq!(outbounds_arr[2]["type"], "direct");
}

// --- Full generate() integration tests ---

fn two_reality_nodes() -> Vec<ProxyNode> {
    vec![
        ProxyNode {
            name: "tokyo".into(),
            protocol: ProtocolType::VlessReality,
            server: "10.0.0.1".into(),
            port: 443,
            settings: json!({
                "clients": [{"id": "a4a4a4a4-a4a4-a4a4-a4a4-a4a4a4a4a4a4"}],
                "flow": "xtls-rprx-vision",
                "public_key": "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB",
                "server_names": ["tokyo.example.com"],
                "short_id": ["01"],
                "fingerprint": "chrome",
            }),
            tls: None,
        },
        ProxyNode {
            name: "singapore".into(),
            protocol: ProtocolType::VlessReality,
            server: "10.0.0.2".into(),
            port: 443,
            settings: json!({
                "clients": [{"id": "b4b4b4b4-b4b4-b4b4-b4b4-b4b4b4b4b4b4"}],
                "flow": "xtls-rprx-vision",
                "public_key": "CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC",
                "server_names": ["sg.example.com"],
                "short_id": ["02"],
                "fingerprint": "chrome",
            }),
            tls: None,
        },
    ]
}

#[test]
fn generate_default_path_contains_only_node_outbounds() {
    let nodes = two_reality_nodes();
    let result = generate(&nodes, None).unwrap();
    let config: Value = serde_json::from_str(&result).unwrap();

    let outbounds = config["outbounds"].as_array().unwrap();
    // Only the 2 node outbounds — no proxy/global/direct
    assert_eq!(outbounds.len(), 2);

    let tags: Vec<&str> = outbounds
        .iter()
        .map(|o| o["tag"].as_str().unwrap())
        .collect();
    assert_eq!(tags, vec!["tokyo", "singapore"]);
}

#[test]
fn generate_default_path_zero_supported_nodes_fallback_to_direct() {
    let nodes: Vec<ProxyNode> = vec![];
    let result = generate(&nodes, None).unwrap();
    let config: Value = serde_json::from_str(&result).unwrap();

    let outbounds = config["outbounds"].as_array().unwrap();
    // Fallback direct outbound keeps the config valid
    assert_eq!(outbounds.len(), 1);
    assert_eq!(outbounds[0]["type"], "direct");
    assert_eq!(outbounds[0]["tag"], "direct");
}

#[test]
fn generate_builtin_template_render_passes_schema() {
    // Full template matching the built-in template structure
    // with route.final = "proxy" referencing the proxy selector.
    let template = r#"{
        "outbounds": [
            "<OUTBOUND_REPLACE>",
            {
                "type": "selector",
                "tag": "proxy",
                "outbounds": ["<NODE_REPLACE>"]
            },
            {
                "type": "selector",
                "tag": "global",
                "outbounds": ["proxy", "<NODE_REPLACE>", "direct"]
            },
            {
                "type": "direct",
                "tag": "direct"
            }
        ],
        "route": { "final": "proxy" }
    }"#;

    let nodes = two_reality_nodes();
    let result = generate(&nodes, Some(template)).unwrap();
    let config: Value = serde_json::from_str(&result).unwrap();

    let outbounds = config["outbounds"].as_array().unwrap();
    assert_eq!(outbounds.len(), 5);
    assert_eq!(outbounds[0]["tag"], "tokyo");
    assert_eq!(outbounds[1]["tag"], "singapore");
    assert_eq!(outbounds[2]["tag"], "proxy");
    assert_eq!(outbounds[3]["tag"], "global");
    assert_eq!(outbounds[4]["tag"], "direct");

    // proxy selector lists both node names
    let proxy_obs: Vec<&str> = outbounds[2]["outbounds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(proxy_obs, vec!["tokyo", "singapore"]);

    // global selector: proxy + nodes + direct
    let global_obs: Vec<&str> = outbounds[3]["outbounds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(global_obs, vec!["proxy", "tokyo", "singapore", "direct"]);

    assert_eq!(config["route"]["final"], "proxy");
}

#[test]
fn generate_merge_path_appends_to_base_outbounds() {
    // Base config has its own direct + proxy-selector with ["x"].
    let template = r#"{
        "route": { "final": "proxy" },
        "outbounds": [
            { "type": "direct", "tag": "direct" },
            { "type": "selector", "tag": "proxy", "outbounds": ["x"] }
        ]
    }"#;

    let nodes = two_reality_nodes();
    let result = generate(&nodes, Some(template)).unwrap();
    let config: Value = serde_json::from_str(&result).unwrap();

    let outbounds = config["outbounds"].as_array().unwrap();
    // Base: direct + proxy‑selector = 2; appended: tokyo + singapore = 2; total = 4
    assert_eq!(outbounds.len(), 4);

    // Base outbounds preserved at their original positions
    assert_eq!(outbounds[0]["tag"], "direct");
    assert_eq!(outbounds[0]["type"], "direct");
    assert_eq!(outbounds[1]["tag"], "proxy");
    assert_eq!(outbounds[1]["type"], "selector");

    // Node outbounds appended after base outbounds
    assert_eq!(outbounds[2]["tag"], "tokyo");
    assert_eq!(outbounds[3]["tag"], "singapore");
}
