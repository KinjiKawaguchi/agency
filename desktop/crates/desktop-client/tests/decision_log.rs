mod support;

use desktop_client::{
    Error,
    decision_log::{DecisionLog, LoggedState},
};
use proptest::prelude::*;
use serde_json::{Value, json};
use support::{FixtureTransport, TEAM_PATH};

const LOG_PATH: &str = "/api/decisions?limit=200";

fn entry(org: &str, team: &str, kind: &str, target: &str, state: Value) -> Value {
    json!({
        "id": "d-1", "org": org, "team": team, "kind": kind, "target": target,
        "text": "go", "decidedAt": "2026-01-02T00:00:00Z", "state": state,
    })
}

fn log(entries: Vec<Value>) -> DecisionLog {
    serde_json::from_value(json!({ "entries": entries })).unwrap()
}

#[test]
fn a_state_is_queued_refused_with_its_reason_or_else_settled() {
    let read = |state: Value| {
        log(vec![entry("acme", "app", "answer", "r-1", state)])
            .latest("acme", "app", "answer", "r-1")
            .cloned()
    };
    let queued = json!({"kind": "queued", "attempts": 1, "nextAt": "2026-01-02T00:01:00Z"});
    assert_eq!(read(queued), Some(LoggedState::Queued));
    assert_eq!(
        read(json!({"kind": "refused", "message": "no request waits"})),
        Some(LoggedState::Refused {
            message: "no request waits".into()
        })
    );
    for kind in ["applied", "delivered", "somethingNewer"] {
        assert_eq!(read(json!({ "kind": kind })), Some(LoggedState::Settled));
    }
}

#[test]
fn the_newest_entry_of_the_team_kind_and_target_is_the_one_told() {
    let refused = json!({"kind": "refused", "message": "no"});
    let queued = json!({"kind": "queued", "attempts": 0, "nextAt": "2026-01-02T00:00:00Z"});
    let log = log(vec![
        entry("other", "app", "judge", "app#14", queued.clone()),
        entry("acme", "web", "judge", "app#14", queued.clone()),
        entry("acme", "app", "prioritize", "app#14", queued.clone()),
        entry("acme", "app", "judge", "app#15", queued.clone()),
        entry("acme", "app", "judge", "app#14", refused),
        entry("acme", "app", "judge", "app#14", queued),
    ]);
    assert!(matches!(
        log.latest("acme", "app", "judge", "app#14"),
        Some(LoggedState::Refused { .. })
    ));
    assert_eq!(log.latest("acme", "app", "judge", "app#16"), None);
    assert_eq!(log.latest("acme", "app", "answer", "app#14"), None);
}

#[test]
fn the_inbox_reads_the_log_before_the_teams_and_gives_it() {
    let applied = json!({"kind": "applied"});
    let body = json!({"entries": [entry("acme", "app", "answer", "r-1", applied)]});
    let fixture = FixtureTransport::new().with(LOG_PATH, 200, body.to_string());
    let inbox = fixture.client().inbox().unwrap();
    assert_eq!(
        inbox
            .decisions()
            .as_ref()
            .unwrap()
            .latest("acme", "app", "answer", "r-1"),
        Some(&LoggedState::Settled)
    );
    let paths: Vec<_> = fixture.calls().into_iter().map(|(path, _)| path).collect();
    let at = |wanted: &str| paths.iter().position(|path| path == wanted).unwrap();
    assert!(at(LOG_PATH) < at(TEAM_PATH));
}

#[test]
fn a_log_that_cannot_be_read_leaves_the_teams_read_and_says_why() {
    for (status, body, error) in [
        (500, "{}", Error::Rejected(500)),
        (200, "{\"entries\": 3}", Error::InvalidResponse),
    ] {
        let inbox = FixtureTransport::new()
            .with(LOG_PATH, status, body)
            .client()
            .inbox()
            .unwrap();
        assert_eq!(inbox.decisions().as_ref().err(), Some(&error));
        assert_eq!(inbox.teams().len(), 1);
    }
}

proptest! {
    /// Whatever the log holds, what it tells of a request is the state of the first entry that names it, and nothing
    /// of a request no entry names.
    #[test]
    fn the_log_tells_the_first_entry_that_names_the_request(
        entries in prop::collection::vec(
            ((0..2usize, 0..2usize, 0..3usize, 0..2usize), any::<bool>()), 0..24),
        wanted in (0..2usize, 0..2usize, 0..3usize, 0..2usize),
    ) {
        let name = |(org, team, kind, target): (usize, usize, usize, usize)| {
            (
                ["acme", "other"][org],
                ["app", "web"][team],
                ["answer", "judge", "prioritize"][kind],
                ["r-1", "app#14"][target],
            )
        };
        let log = log(entries
            .iter()
            .map(|&(named, is_queued)| {
                let (org, team, kind, target) = name(named);
                let state = if is_queued { "queued" } else { "applied" };
                entry(org, team, kind, target, json!({ "kind": state }))
            })
            .collect());
        let (org, team, kind, target) = name(wanted);
        let expected = entries
            .iter()
            .find(|(named, _)| *named == wanted)
            .map(|&(_, is_queued)| if is_queued { LoggedState::Queued } else { LoggedState::Settled });
        prop_assert_eq!(log.latest(org, team, kind, target), expected.as_ref());
    }
}
