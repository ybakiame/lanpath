use super::*;
use pp_proto::singbox_daemon::Connection;

const CLOSED: i32 = 2; // CONNECTION_EVENT_CLOSED
const NEW: i32 = 0; // CONNECTION_EVENT_NEW

fn conn_event(ty: i32, id: &str, user: &str, uplink: i64, downlink: i64) -> ConnectionEvent {
    ConnectionEvent {
        r#type: ty,
        id: id.to_string(),
        connection: Some(Connection {
            id: id.to_string(),
            user: user.to_string(),
            // sing-box fills the cumulative counters here, not in
            // `uplink`/`downlink`.
            uplink_total: uplink,
            downlink_total: downlink,
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[test]
fn parse_traffic_sample_reads_first_json_line() {
    assert_eq!(
        parse_traffic_sample(b"{\"up\": 100, \"down\": 200}\n{\"up\": 1, \"down\": 2}"),
        Some((100, 200))
    );
    assert_eq!(
        parse_traffic_sample(b"{\"up\": 5, \"down\": 6}"),
        Some((5, 6))
    );
    assert_eq!(parse_traffic_sample(b"{\"up\": 5"), None);
    assert_eq!(parse_traffic_sample(b"not json"), None);
}

#[test]
fn total_delta_first_sample_counts_full_totals() {
    assert_eq!(total_delta(None, (100, 200)), (100, 200));
}

#[test]
fn total_delta_second_sample_counts_difference() {
    assert_eq!(total_delta(Some((100, 200)), (150, 260)), (50, 60));
}

#[test]
fn total_delta_zero_and_counter_reset() {
    assert_eq!(total_delta(Some((100, 200)), (100, 200)), (0, 0));
    assert_eq!(total_delta(Some((100, 200)), (50, 60)), (0, 0));
}

#[test]
fn snapshot_skips_closed_userless_and_payloadless_events() {
    let events = vec![
        conn_event(NEW, "c1", "alice", 10, 20),
        conn_event(CLOSED, "c2", "bob", 30, 40),
        conn_event(NEW, "c3", "", 50, 60),
        ConnectionEvent {
            r#type: NEW,
            id: "c4".to_string(),
            connection: None,
            ..Default::default()
        },
    ];
    let snapshot = connection_snapshot(&events);
    assert_eq!(snapshot.len(), 1);
    assert_eq!(snapshot.get("c1"), Some(&("alice".to_string(), 10, 20)));
}

#[test]
fn user_deltas_new_connection_counts_full_counters() {
    let prev = HashMap::new();
    let mut snapshot = HashMap::new();
    snapshot.insert("c1".to_string(), ("alice".to_string(), 100, 200));
    let deltas = user_deltas(&prev, &snapshot);
    assert_eq!(deltas.get("alice"), Some(&(100, 200)));
}

#[test]
fn user_deltas_existing_connection_counts_difference() {
    let mut prev = HashMap::new();
    prev.insert("c1".to_string(), ("alice".to_string(), 100, 200));
    let mut snapshot = HashMap::new();
    snapshot.insert("c1".to_string(), ("alice".to_string(), 130, 260));
    let deltas = user_deltas(&prev, &snapshot);
    assert_eq!(deltas.get("alice"), Some(&(30, 60)));
}

#[test]
fn user_deltas_counter_decrease_saturates_to_zero() {
    let mut prev = HashMap::new();
    prev.insert("c1".to_string(), ("alice".to_string(), 100, 200));
    let mut snapshot = HashMap::new();
    snapshot.insert("c1".to_string(), ("alice".to_string(), 50, 60));
    let deltas = user_deltas(&prev, &snapshot);
    assert!(deltas.is_empty());
}

#[test]
fn user_deltas_zero_delta_is_skipped() {
    let mut prev = HashMap::new();
    prev.insert("c1".to_string(), ("alice".to_string(), 100, 200));
    let mut snapshot = HashMap::new();
    snapshot.insert("c1".to_string(), ("alice".to_string(), 100, 200));
    let deltas = user_deltas(&prev, &snapshot);
    assert!(deltas.is_empty());
}

#[test]
fn user_deltas_aggregates_connections_of_same_user() {
    let mut prev = HashMap::new();
    prev.insert("c1".to_string(), ("alice".to_string(), 0, 0));
    let mut snapshot = HashMap::new();
    snapshot.insert("c1".to_string(), ("alice".to_string(), 10, 20));
    snapshot.insert("c2".to_string(), ("alice".to_string(), 5, 7));
    snapshot.insert("c3".to_string(), ("bob".to_string(), 1, 2));
    let deltas = user_deltas(&prev, &snapshot);
    assert_eq!(deltas.get("alice"), Some(&(15, 27)));
    assert_eq!(deltas.get("bob"), Some(&(1, 2)));
}

#[test]
fn user_deltas_drops_vanished_connections() {
    let mut prev = HashMap::new();
    prev.insert("c1".to_string(), ("alice".to_string(), 100, 200));
    prev.insert("c2".to_string(), ("bob".to_string(), 100, 200));
    let mut snapshot = HashMap::new();
    snapshot.insert("c1".to_string(), ("alice".to_string(), 110, 220));
    let deltas = user_deltas(&prev, &snapshot);
    assert_eq!(deltas.get("alice"), Some(&(10, 20)));
    assert!(!deltas.contains_key("bob"));
}
