use super::*;
use lanpath_panel_db::entities::{client, node, protocol_config};

#[test]
fn parse_protocol_type_works() {
    assert!(parse_protocol_type("vless_reality").is_ok());
    assert!(parse_protocol_type("hysteria2").is_ok());
    assert!(parse_protocol_type("unknown").is_err());
}

#[test]
fn format_bytes_works() {
    assert_eq!(format_bytes(0), "0 B");
    assert_eq!(format_bytes(500), "500 B");
    assert_eq!(format_bytes(1024), "1.0 KB");
    assert_eq!(format_bytes(1024 * 1024), "1.0 MB");
    assert_eq!(format_bytes(1024 * 1024 * 1024), "1.0 GB");
    assert_eq!(format_bytes(1024_i64 * 1024 * 1024 * 1024), "1.0 TB");
}

fn make_test_client() -> client::Model {
    client::Model {
        id: Uuid::new_v4(),
        user_id: Uuid::new_v4(),
        name: "testuser".to_string(),
        email: Some("test@example.com".to_string()),
        traffic_limit_bytes: 10 * 1024 * 1024 * 1024, // 10 GB
        traffic_used_bytes: 2 * 1024 * 1024 * 1024,   // 2 GB used
        all_time_used_bytes: 5 * 1024 * 1024 * 1024,
        expiry_date: Some((chrono::Utc::now() + chrono::Duration::days(30)).into()),
        reset_day: None,
        data_limit_reset_strategy: "monthly".to_string(),
        last_traffic_reset_time: None,
        max_devices: Some(3),
        status: "active".to_string(),
        on_hold_expire_duration_secs: None,
        on_hold_timeout: None,
        created_at: chrono::Utc::now().into(),
        updated_at: chrono::Utc::now().into(),
    }
}

fn make_test_config() -> protocol_config::Model {
    protocol_config::Model {
        id: Uuid::new_v4(),
        name: "vless-reality".to_string(),
        protocol_type: "vless_reality".to_string(),
        core_type: "sing-box".to_string(),
        listen_port: 443,
        listen_address: "0.0.0.0".to_string(),
        settings: serde_json::json!({"network": "tcp"}),
        tls_settings: None,
        created_at: chrono::Utc::now().into(),
        updated_at: chrono::Utc::now().into(),
    }
}

fn make_test_node() -> node::Model {
    node::Model {
        id: Uuid::new_v4(),
        name: "us-node".to_string(),
        hostname: "us-server".to_string(),
        address: "1.2.3.4".to_string(),
        domain: None,
        token_hash: "hash".to_string(),
        cores_available: serde_json::json!(["sing-box"]),
        labels: None,
        usage_coefficient: 1.0,
        status: "online".to_string(),
        parent_id: None,
        last_seen_at: None,
        created_at: chrono::Utc::now().into(),
        updated_at: chrono::Utc::now().into(),
    }
}

#[test]
fn substitute_variables_replaces_all_placeholders() {
    let client = make_test_client();
    let config = make_test_config();
    let node = make_test_node();

    let template = "{USERNAME}-{PROTOCOL}-{TRANSPORT}-{SERVER_IP}-{STATUS}-{DAYS_LEFT}-{DATA_USED}-{DATA_LEFT}-{DATA_LIMIT}-{EXPIRE_DATE}";
    let result = substitute_variables(template, &client, &config, &node);

    assert!(result.contains("testuser"));
    assert!(result.contains("vless_reality"));
    assert!(result.contains("tcp"));
    assert!(result.contains("1.2.3.4"));
    assert!(result.contains("active"));
    assert!(result.contains("2.0 GB")); // DATA_USED
    assert!(result.contains("8.0 GB")); // DATA_LEFT (10-2)
    assert!(result.contains("10.0 GB")); // DATA_LIMIT
}

#[test]
fn substitute_variables_handles_no_expiry() {
    let mut client = make_test_client();
    client.expiry_date = None;
    let config = make_test_config();
    let node = make_test_node();

    let result = substitute_variables("{EXPIRE_DATE}-{DAYS_LEFT}", &client, &config, &node);
    assert!(result.contains("never"));
    assert!(result.contains("0"));
}
