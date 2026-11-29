//! The command runtime's `prioritize` op: asked only of a runtime that lists it, never used for a decision of
//! `decide`, and followed by a new read of the team's tickets.
mod common;

use agency_adapters::runtime::CommandRuntime;
use agency_core::ports::TeamRuntime;
use agency_proto::prioritize::PriorityChoice;
use agency_proto::EnvelopeKind;
use common::*;
use serde_json::{json, Value};

fn listing_prioritize() -> Fake {
    let fake = Fake::new();
    fake.answer(
        "describe",
        r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide","tickets","prioritize"],"label":"App"}}"#,
        0,
    );
    fake.answer("tickets", &format!(r#"{{"result":{TICKETS}}}"#), 0);
    fake.answer("prioritize", r#"{"result":{}}"#, 0);
    fake
}

#[tokio::test]
async fn a_runtime_that_does_not_list_prioritize_is_not_run_for_it() {
    let fake = Fake::new();
    let error = CommandRuntime::default()
        .prioritize(
            &fake.team("app"),
            "app#12",
            PriorityChoice::High,
            &id("alice"),
            Some("owner"),
        )
        .await
        .unwrap_err();
    assert_eq!(error.status, 404);
    assert_eq!(fake.read("calls"), "describe\n");
}

#[tokio::test]
async fn a_runtime_that_lists_other_optional_ops_but_not_prioritize_is_not_run_for_it() {
    let fake = Fake::new();
    fake.answer(
        "describe",
        r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide","tickets","activity"],"label":"App"}}"#,
        0,
    );
    let error = CommandRuntime::default()
        .prioritize(
            &fake.team("app"),
            "app#12",
            PriorityChoice::High,
            &id("alice"),
            None,
        )
        .await
        .unwrap_err();
    assert_eq!(error.status, 404);
    assert_eq!(fake.read("calls"), "describe\n");
}

#[tokio::test]
async fn asks_the_runtime_with_the_target_the_choice_and_who_decided() {
    let fake = listing_prioritize();
    CommandRuntime::default()
        .prioritize(
            &fake.team("app"),
            "app#12",
            PriorityChoice::Clear,
            &id("alice"),
            Some("owner"),
        )
        .await
        .unwrap();
    let asked: Value = serde_json::from_str(&fake.read("last-prioritize.json")).unwrap();
    assert_eq!(
        asked,
        json!({ "runtime": "agency-runtime/1", "org": "acme", "team": "app", "op": "prioritize",
                "target": "app#12", "priority": "none", "by": "alice", "byParticipant": "owner" })
    );
}

#[tokio::test]
async fn the_runtimes_refusal_is_passed_on() {
    let fake = listing_prioritize();
    fake.answer(
        "prioritize",
        r#"{"error":{"status":404,"message":"no such ticket"}}"#,
        1,
    );
    let error = CommandRuntime::default()
        .prioritize(
            &fake.team("app"),
            "app#99",
            PriorityChoice::Low,
            &id("alice"),
            None,
        )
        .await
        .unwrap_err();
    assert_eq!(
        (error.status, error.message.as_str()),
        (404, "no such ticket")
    );
}

#[tokio::test]
async fn a_priority_is_never_handed_to_decide() {
    let fake = listing_prioritize();
    let mut as_decision = decision("high");
    as_decision.kind = EnvelopeKind::Prioritize;
    let error = CommandRuntime::default()
        .decide(&fake.team("app"), as_decision)
        .await
        .unwrap_err();
    assert_eq!(error.status, 400);
    assert_eq!(fake.read("calls"), "", "the runtime was not run at all");
}

#[tokio::test]
async fn the_tickets_kept_for_the_team_are_read_again_after_a_priority_is_set() {
    let fake = listing_prioritize();
    let runtime = CommandRuntime::default();
    let team = fake.team("app");
    runtime.tickets(&team).await.unwrap();
    runtime.tickets(&team).await.unwrap();
    assert_eq!(
        fake.read("calls"),
        "describe\ntickets\n",
        "the second read is served from memory"
    );
    runtime
        .prioritize(&team, "app#12", PriorityChoice::High, &id("alice"), None)
        .await
        .unwrap();
    runtime.tickets(&team).await.unwrap();
    assert_eq!(
        fake.read("calls"),
        "describe\ntickets\nprioritize\ntickets\n",
        "what was kept is dropped and read again"
    );
}
