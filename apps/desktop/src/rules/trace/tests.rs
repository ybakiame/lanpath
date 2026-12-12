use super::*;
#[tokio::test]
async fn saved_policy_without_a_core_reports_unavailable_files() {
    let dir = tempfile::tempdir().unwrap();
    let service = Rules::for_root(dir.path()).unwrap();
    service
        .add_lines("ruleset example -> direct", false)
        .unwrap();
    let trace = service.inspect("example.cn".into()).await.unwrap();
    assert_eq!(trace.unavailable, ["example"]);
    assert_eq!(trace.dns.via, "proxy");
    assert_eq!(trace.route.uncertain, 1);
    assert!(trace.live.is_none());
}

#[tokio::test]
async fn default_dns_follows_builtin_domains_only() {
    let dir = tempfile::tempdir().unwrap();
    let service = Rules::for_root(dir.path()).unwrap();
    service
        .add_lines("suffix kimi.com -> direct\nport 443 -> direct", false)
        .unwrap();
    for (host, server) in [("www.kimi.com", "local"), ("notkimi.com", "proxy")] {
        let result = service.inspect(host.into()).await.unwrap();
        assert_eq!(result.dns.via, server);
    }
}
