use super::*;
use crate::rules::parse_lines;

fn group(tag: &str, members: &[&str]) -> RuleSetGroup {
    RuleSetGroup {
        id: tag.into(),
        tag: tag.into(),
        name: tag.into(),
        description: String::new(),
        created_at: 0,
        member_tags: members.iter().map(|s| s.to_string()).collect(),
    }
}

#[test]
fn route_and_dns_match_separately_after_group_expansion() {
    let config = json!({"route":{"rules":[{"rule_set":"@ads","action":"reject"},{"rule_set":"@cn","outbound":"direct"}],"final":"final"},
        "dns":{"rules":[{"clash_mode":"global","server":"proxy"},{"rule_set":"geosite-cn","server":"local"}],"final":"proxy"}});
    let rules = parse_lines("domain force.example -> proxy").unwrap();
    let plan = Plan::new(
        &rules,
        config,
        &[
            group("ads", &["ads"]),
            group("cn", &["geoip-cn", "geosite-cn"]),
        ],
    );
    let hits = HashMap::from([
        ("ads".into(), false),
        ("geosite-cn".into(), true),
        ("geoip-cn".into(), false),
    ]);
    let route = &plan.config["route"];
    let dns = &plan.config["dns"];
    assert_eq!(plan.local_count, 1);
    let result = decide(route, "example.cn", "rule", &hits);
    assert_eq!(
        (
            result.index,
            result.via.as_str(),
            result.matched.as_str(),
            result.uncertain
        ),
        (Some(3), "direct", "geosite-cn", 0)
    );
    assert_eq!(decide(route, "force.example", "rule", &hits).via, "proxy");
    assert_eq!(decide(dns, "example.cn", "rule", &hits).via, "local");
    assert_eq!(decide(dns, "example.cn", "global", &hits).via, "proxy");
    assert_eq!(
        decide(dns, "example.cn", "rule", &HashMap::new()).uncertain,
        1
    );
    let result = decide(route, "example.cn", "rule", &HashMap::new());
    assert_eq!(result.uncertain, 2);
    assert_eq!(result.index, None);
}

#[test]
fn repeated_groups_with_different_actions_are_shadowed() {
    let local = parse_lines("ruleset @proxy -> proxy\nruleset @ads -> reject").unwrap();
    let config = json!({"route":{"rules":[{"rule_set":"@proxy","outbound":"proxy"},{"rule_set":"world","port":443,"outbound":"proxy"},{"rule_set":"@missing","outbound":"direct"}]}});
    let plan = Plan::new(
        &local,
        config,
        &[group("proxy", &["world"]), group("ads", &["world"])],
    );
    assert_eq!(
        conflicts(&plan.config["route"]),
        [(1, 2, false), (1, 3, true)]
    );
    assert_eq!(plan.skipped_groups, 1);
}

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
