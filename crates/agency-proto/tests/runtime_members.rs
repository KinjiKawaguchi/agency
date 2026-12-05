//! The `members` runtime op: the shared sample answer, what a runtime may leave out, and which members the node
//! counts for a funding source.
use agency_proto::runtime::MEMBERS_OP;
use agency_proto::runtime_members::RuntimeMembers;
use agency_proto::{Id, RuntimeCall, RuntimeRequest};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const SAMPLE: &str = include_str!("../../../testdata/runtimemembers.sample.json");

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn sample() -> RuntimeMembers {
    serde_json::from_str(SAMPLE).unwrap()
}

#[test]
fn the_sample_answer_round_trips() {
    let value: Value = serde_json::from_str(SAMPLE).unwrap();
    assert_eq!(serde_json::to_value(sample()).unwrap(), value);
}

#[test]
fn the_node_counts_a_member_that_runs_with_no_standby_for_its_source() {
    // alice and bob run on max-1; carol is on standby; dan does not run; erin runs on a login of her own.
    assert_eq!(
        sample().working_by_source(),
        BTreeMap::from([("max-1".to_owned(), 2)])
    );
}

#[test]
fn a_member_that_runs_on_its_own_login_or_names_an_empty_source_has_none() {
    let members: RuntimeMembers = serde_json::from_value(json!({ "members": [
        { "name": "a", "running": true },
        { "name": "b", "running": true, "source": "", "standby": null },
        { "name": "c", "running": true, "source": "x", "standby": null }
    ]}))
    .unwrap();
    assert_eq!(members.members[0].source, None, "left out is none");
    assert_eq!(members.members[0].standby, None);
    assert_eq!(
        members.working_by_source(),
        BTreeMap::from([("x".to_owned(), 1)]),
        "an empty text is no source"
    );
}

#[test]
fn a_member_that_does_not_run_is_not_counted_even_when_it_names_a_source() {
    // The contract says a member that does not run has no source; a runtime that names one anyway is not counted.
    let members: RuntimeMembers = serde_json::from_value(json!({ "members": [
        { "name": "a", "running": false, "source": "x", "standby": null },
        { "name": "b", "running": true, "source": "x", "standby": null }
    ]}))
    .unwrap();
    assert_eq!(
        members.working_by_source(),
        BTreeMap::from([("x".to_owned(), 1)])
    );
}

#[test]
fn a_running_that_is_not_a_boolean_or_is_missing_is_refused_and_other_fields_are_ignored() {
    for bad in [
        json!({ "members": [{ "name": "a", "running": "yes", "source": "x" }] }),
        json!({ "members": [{ "name": "a", "source": "x" }] }),
        json!({ "members": [{ "running": true, "source": "x" }] }),
        json!({ "members": [{ "name": "a", "running": true, "standby": { "since": "t" } }] }),
        json!({ "members": {} }),
    ] {
        assert!(
            serde_json::from_value::<RuntimeMembers>(bad.clone()).is_err(),
            "{bad}"
        );
    }
    let more: RuntimeMembers = serde_json::from_value(json!({ "members": [
        { "name": "a", "running": true, "source": "x", "standby": null, "state": "busy", "tool": "claude" }
    ], "generatedAt": "2026-12-01T00:00:00Z" }))
    .unwrap();
    assert_eq!(more.working_by_source().get("x"), Some(&1));
}

#[test]
fn the_op_is_asked_by_its_name_with_no_input() {
    assert_eq!(MEMBERS_OP, "members");
    let asked = serde_json::to_value(RuntimeRequest::new(
        id("acme"),
        id("app"),
        RuntimeCall::Members,
    ))
    .unwrap();
    assert_eq!(
        asked,
        json!({ "runtime": "agency-runtime/1", "org": "acme", "team": "app", "op": "members" })
    );
}
