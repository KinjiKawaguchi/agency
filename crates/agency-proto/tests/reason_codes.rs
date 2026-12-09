//! The coded reasons a node gives about another node: the closed list as the vectors pin it, a code a newer node
//! adds, and where the code sits next to the text (left out when there is none, as an older node gives it).
use agency_proto::client::SnapshotSource;
use agency_proto::evaluation::TeamUnavailable;
use agency_proto::funding_overview::NodeFundingState;
use agency_proto::reason::ReasonCode;
use serde_json::json;

fn vectors() -> serde_json::Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/vectors.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn the_list_is_the_one_the_vectors_pin() {
    assert_eq!(
        serde_json::to_value(ReasonCode::ALL).unwrap(),
        vectors()["reasonCodes"]
    );
    assert_eq!(
        vectors()["reasonCodes"],
        json!([
            "couldNotReach",
            "refused",
            "notServed",
            "badAnswer",
            "notAsked"
        ])
    );
}

#[test]
fn a_code_of_a_newer_node_is_read_as_unknown_and_never_written() {
    let read: ReasonCode = serde_json::from_value(json!("tooBusy")).unwrap();
    assert_eq!(read, ReasonCode::Unknown);
    assert!(!ReasonCode::ALL.contains(&ReasonCode::Unknown));
}

#[test]
fn a_replica_says_its_error_with_a_code_and_an_older_replica_has_none() {
    let coded = json!({
        "kind": "replica", "triedAt": "2026-12-04T10:00:00Z",
        "error": "the node answered 500", "errorCode": "refused"
    });
    let source: SnapshotSource = serde_json::from_value(coded.clone()).unwrap();
    assert_eq!(serde_json::to_value(&source).unwrap(), coded);
    let older =
        json!({ "kind": "replica", "triedAt": "2026-12-04T10:00:00Z", "error": "no answer" });
    let source: SnapshotSource = serde_json::from_value(older.clone()).unwrap();
    assert_eq!(
        serde_json::to_value(&source).unwrap(),
        older,
        "no errorCode is written for a replica that has none"
    );
}

#[test]
fn an_unreachable_funding_source_says_its_reason_with_a_code_and_an_older_one_has_none() {
    let coded = json!({ "state": "unreachable", "reason": "no answer", "code": "couldNotReach" });
    let state: NodeFundingState = serde_json::from_value(coded.clone()).unwrap();
    assert_eq!(serde_json::to_value(&state).unwrap(), coded);
    let older = json!({ "state": "unreachable", "reason": "no answer" });
    let state: NodeFundingState = serde_json::from_value(older.clone()).unwrap();
    assert_eq!(serde_json::to_value(&state).unwrap(), older);
}

#[test]
fn a_team_with_no_numbers_says_its_reason_with_a_code_and_an_older_one_has_none() {
    let coded = json!({ "team": "app", "reason": "the team's node did not answer", "code": "couldNotReach" });
    let team: TeamUnavailable = serde_json::from_value(coded.clone()).unwrap();
    assert_eq!(team.code, Some(ReasonCode::CouldNotReach));
    assert_eq!(serde_json::to_value(&team).unwrap(), coded);
    let older = json!({ "team": "app", "reason": "the team's runtime did not answer" });
    let team: TeamUnavailable = serde_json::from_value(older.clone()).unwrap();
    assert_eq!(team.code, None);
    assert_eq!(
        serde_json::to_value(&team).unwrap(),
        older,
        "no code is written for a reason that is not about another node"
    );
}

#[test]
fn a_team_with_no_numbers_of_a_newer_node_reads_its_new_code_as_unknown() {
    let newer = json!({ "team": "app", "reason": "x", "code": "tooBusy" });
    let team: TeamUnavailable = serde_json::from_value(newer).unwrap();
    assert_eq!(team.code, Some(ReasonCode::Unknown));
}
