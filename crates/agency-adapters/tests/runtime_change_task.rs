//! The command runtime's `setStatus` and `assign` ops: each is asked only of a runtime that lists it, never
//! used for a decision of `decide`, and followed by a new read of the team's tickets and view.
mod common;

use agency_adapters::runtime::CommandRuntime;
use agency_core::ports::TeamRuntime;
use agency_proto::ticket_change::{AssigneeChange, Seen, StatusChange, TaskChange};
use agency_proto::view::WorkStatus;
use agency_proto::{EnvelopeId, EnvelopeKind};
use common::*;
use serde_json::{json, Value};

fn listing(ops: &str) -> Fake {
    let fake = Fake::new();
    fake.answer(
        "describe",
        &format!(
            r#"{{"result":{{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide","tickets",{ops}],"label":"App"}}}}"#
        ),
        0,
    );
    fake.answer("tickets", &format!(r#"{{"result":{TICKETS}}}"#), 0);
    fake.answer("view", &format!(r#"{{"result":{SAMPLE}}}"#), 0);
    fake.answer("setStatus", r#"{"result":{}}"#, 0);
    fake.answer("assign", r#"{"result":{}}"#, 0);
    fake
}

fn status_change() -> TaskChange {
    TaskChange::Status(StatusChange {
        id: EnvelopeId::from_bytes([1; 16]),
        target: "app#12".into(),
        status: WorkStatus::Done,
        seen: Seen {
            status: WorkStatus::InProgress,
            assignee: Some("dev".into()),
        },
        by: id("alice"),
        by_participant: Some("owner".into()),
    })
}

fn assignment() -> TaskChange {
    TaskChange::Assignee(AssigneeChange {
        id: EnvelopeId::from_bytes([2; 16]),
        target: "app#12".into(),
        assignee: Some("qa".into()),
        seen: Seen {
            status: WorkStatus::Next,
            assignee: None,
        },
        by: id("alice"),
        by_participant: None,
    })
}

#[tokio::test]
async fn a_runtime_that_lists_one_of_the_two_is_not_run_for_the_other() {
    for (listed, change) in [
        (r#""assign""#, status_change()),
        (r#""setStatus""#, assignment()),
    ] {
        let fake = listing(listed);
        let error = CommandRuntime::default()
            .change_task(&fake.team("app"), change)
            .await
            .unwrap_err();
        assert_eq!(error.status, 404);
        assert_eq!(fake.read("calls"), "describe\n");
    }
}

#[tokio::test]
async fn asks_the_runtime_with_the_change_as_it_is() {
    let fake = listing(r#""setStatus","assign""#);
    let runtime = CommandRuntime::default();
    let team = fake.team("app");
    runtime.change_task(&team, status_change()).await.unwrap();
    runtime.change_task(&team, assignment()).await.unwrap();
    let asked: Value = serde_json::from_str(&fake.read("last-setStatus.json")).unwrap();
    assert_eq!(
        asked,
        json!({ "runtime": "agency-runtime/1", "org": "acme", "team": "app", "op": "setStatus",
                "id": "01010101010101010101010101010101", "target": "app#12", "status": "done",
                "seen": { "status": "inProgress", "assignee": "dev" }, "by": "alice", "byParticipant": "owner" })
    );
    let asked: Value = serde_json::from_str(&fake.read("last-assign.json")).unwrap();
    assert_eq!(
        asked,
        json!({ "runtime": "agency-runtime/1", "org": "acme", "team": "app", "op": "assign",
                "id": "02020202020202020202020202020202", "target": "app#12", "assignee": "qa",
                "seen": { "status": "next" }, "by": "alice" })
    );
}

#[tokio::test]
async fn the_kept_tickets_and_view_are_read_again_after_a_change_refused_or_not() {
    for (response, exit) in [
        (r#"{"result":{}}"#, 0),
        (r#"{"error":{"status":400,"message":"not as seen"}}"#, 1),
    ] {
        let fake = listing(r#""setStatus""#);
        fake.answer("setStatus", response, exit);
        let runtime = CommandRuntime::default();
        let team = fake.team("app");
        runtime.tickets(&team).await.unwrap();
        runtime.view(&team).await.unwrap();
        let changed = runtime.change_task(&team, status_change()).await;
        assert_eq!(changed.is_ok(), exit == 0, "{response}");
        if let Err(error) = changed {
            assert_eq!((error.status, error.message.as_str()), (400, "not as seen"));
        }
        runtime.tickets(&team).await.unwrap();
        runtime.view(&team).await.unwrap();
        let calls = fake.read("calls");
        let asked = |op: &str| calls.lines().filter(|line| *line == op).count();
        assert_eq!((asked("tickets"), asked("view")), (2, 2), "{calls}");
    }
}

#[tokio::test]
async fn a_task_change_is_never_handed_to_decide() {
    for kind in [EnvelopeKind::SetStatus, EnvelopeKind::Assign] {
        let fake = listing(r#""setStatus","assign""#);
        let mut as_decision = decision("done");
        as_decision.kind = kind;
        let error = CommandRuntime::default()
            .decide(&fake.team("app"), as_decision)
            .await
            .unwrap_err();
        assert_eq!(error.status, 400);
        assert_eq!(fake.read("calls"), "", "the runtime was not run at all");
    }
}
