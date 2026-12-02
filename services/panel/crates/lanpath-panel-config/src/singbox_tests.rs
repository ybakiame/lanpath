use super::*;

fn reality_settings() -> Value {
    json!({
        "tag": "vless-reality-in",
        "listen": "::",
        "port": 443,
        "clients": [
            { "id": "a4a4a4a4-a4a4-a4a4-a4a4-a4a4a4a4a4a4", "email": "alice@example.com", "flow": "xtls-rprx-vision" }
        ],
        "reality_dest": "example.com:443",
        "reality_server_names": "example.com,www.example.com",
        "reality_private_key": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        "reality_short_id": "0123456789abcdef"
    })
}

#[test]
fn vless_reality_inbound_has_reality_tls() {
    let builder = SingBoxConfigBuilder;
    let inbound = builder
        .build_inbound(ProtocolType::VlessReality, &reality_settings(), None)
        .unwrap();

    assert_eq!(inbound["type"], "vless");
    assert_eq!(inbound["listen_port"], 443);
    assert_eq!(inbound["tls"]["enabled"], true);
    assert_eq!(inbound["tls"]["reality"]["enabled"], true);
    assert_eq!(
        inbound["tls"]["reality"]["handshake"]["server"],
        "example.com"
    );
    assert_eq!(inbound["tls"]["reality"]["handshake"]["server_port"], 443);
    assert_eq!(
        inbound["tls"]["reality"]["private_key"],
        "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"
    );
    let users = inbound["users"].as_array().unwrap();
    assert_eq!(users[0]["uuid"], "a4a4a4a4-a4a4-a4a4-a4a4-a4a4a4a4a4a4");
    assert_eq!(users[0]["flow"], "xtls-rprx-vision");
}

#[test]
fn vless_reality_requires_reality_private_key() {
    let builder = SingBoxConfigBuilder;
    let mut settings = reality_settings();
    settings["reality_private_key"] = "".into();
    settings["private_key"] = "".into();
    settings["reality_dest"] = "".into();

    let err = builder
        .build_inbound(ProtocolType::VlessReality, &settings, None)
        .unwrap_err();
    assert!(
        err.to_string()
            .contains("reality_dest and reality_private_key"),
        "unexpected error: {}",
        err
    );
}

#[test]
fn hysteria2_inbound_has_users_and_tls() {
    let builder = SingBoxConfigBuilder;
    let settings = json!({
        "tag": "hy2-in",
        "listen": "::",
        "port": 8444,
        "clients": [{ "name": "alice", "password": "secret" }],
    });
    let tls = json!({ "certFile": "/tmp/cert.pem", "keyFile": "/tmp/key.pem" });
    let inbound = builder
        .build_inbound(ProtocolType::Hysteria2, &settings, Some(&tls))
        .unwrap();

    assert_eq!(inbound["type"], "hysteria2");
    assert_eq!(inbound["listen_port"], 8444);
    assert_eq!(inbound["tls"]["enabled"], true);
    assert_eq!(inbound["tls"]["certificate_path"], "/tmp/cert.pem");
    assert_eq!(inbound["tls"]["key_path"], "/tmp/key.pem");
    assert_eq!(inbound["tls"]["alpn"], json!(["h3"]));
    let users = inbound["users"].as_array().unwrap();
    assert_eq!(users[0]["password"], "secret");
}

#[test]
fn hysteria2_inbound_acme_tls() {
    let builder = SingBoxConfigBuilder;
    let settings = json!({
        "tag": "hy2-in",
        "listen": "::",
        "port": 8444,
        "clients": [{ "name": "alice", "password": "secret" }],
    });
    let tls = json!({ "domain": "hy2.example.com" });
    let inbound = builder
        .build_inbound(ProtocolType::Hysteria2, &settings, Some(&tls))
        .unwrap();

    assert_eq!(inbound["type"], "hysteria2");
    assert_eq!(inbound["tls"]["enabled"], true);
    let domains = inbound["tls"]["acme"]["domain"].as_array().unwrap();
    assert_eq!(domains[0], "hy2.example.com");
    assert_eq!(inbound["tls"]["acme"]["data_directory"], "acme");
    assert_eq!(inbound["tls"]["alpn"], json!(["h3"]));
}

#[test]
fn full_config_skips_hysteria2_without_tls() {
    let builder = SingBoxConfigBuilder;
    let reality = InboundConfig {
        tag: "vless-reality-in".into(),
        protocol: ProtocolType::VlessReality,
        listen: "::".into(),
        port: 443,
        settings: reality_settings(),
        tls: None,
        sniffing: None,
        core_version: None,
    };
    let hysteria = InboundConfig {
        tag: "hy2-in".into(),
        protocol: ProtocolType::Hysteria2,
        listen: "::".into(),
        port: 8444,
        settings: json!({
            "tag": "hy2-in",
            "listen": "::",
            "port": 8444,
            "clients": [{ "name": "alice", "password": "secret" }],
        }),
        tls: None,
        sniffing: None,
        core_version: None,
    };

    let config = builder.build_full_config(&[reality, hysteria]).unwrap();
    let inbounds = config["inbounds"].as_array().unwrap();
    assert_eq!(inbounds.len(), 1);
    assert_eq!(inbounds[0]["type"], "vless");
}

#[test]
fn full_config_contains_route_rules() {
    let builder = SingBoxConfigBuilder;
    let inbound = InboundConfig {
        tag: "vless-reality-in".into(),
        protocol: ProtocolType::VlessReality,
        listen: "::".into(),
        port: 443,
        settings: reality_settings(),
        tls: None,
        sniffing: None,
        core_version: None,
    };

    let config = builder.build_full_config(&[inbound]).unwrap();
    assert!(!config["route"]["rules"].as_array().unwrap().is_empty());
    assert_eq!(config["outbounds"][1]["tag"], "block");
}

#[test]
fn split_listen_addr_defaults_to_9090() {
    assert_eq!(split_listen_addr("127.0.0.1:9090"), ("127.0.0.1", 9090));
    assert_eq!(split_listen_addr("127.0.0.1"), ("127.0.0.1", 9090));
    assert_eq!(split_listen_addr("127.0.0.1:notaport"), ("127.0.0.1", 9090));
}

#[test]
fn split_listen_addr_parses_custom_port() {
    assert_eq!(split_listen_addr("0.0.0.0:8080"), ("0.0.0.0", 8080));
}

#[test]
fn api_service_contains_listen_and_listen_port() {
    let services = build_api_service();
    let arr = services.as_array().unwrap();
    assert_eq!(arr.len(), 1);

    let listen = singbox_api_listen();
    let (addr, port) = split_listen_addr(&listen);

    assert_eq!(arr[0]["type"], "api");
    assert_eq!(arr[0]["listen"], addr);
    assert_eq!(arr[0]["listen_port"], port);
}

#[test]
fn full_config_1_14_api_service_has_listen_port() {
    let builder = SingBoxConfigBuilder;
    let inbound = InboundConfig {
        tag: "vless-reality-in".into(),
        protocol: ProtocolType::VlessReality,
        listen: "::".into(),
        port: 443,
        settings: reality_settings(),
        tls: None,
        sniffing: None,
        core_version: None,
    };

    let config = builder.build_full_config(&[inbound]).unwrap();
    let services = config["services"].as_array().unwrap();
    assert_eq!(services[0]["type"], "api");
    assert!(services[0]["listen_port"].is_number());

    // Connection tracking on the 1.14 api service requires the Clash API.
    let clash_api = &config["experimental"]["clash_api"];
    assert!(clash_api["external_controller"].is_string());
}
