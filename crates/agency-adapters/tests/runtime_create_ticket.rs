//! The command runtime's `createTicket` op: asked only of a runtime that lists it, with the envelope's id, never used
//! for a decision of `decide`, its answer's ref checked, and followed by a new read of the team's tickets.
mod common;

use agency_adapters::runtime::CommandRuntime;
use agency_core::ports::TeamRuntime;
use agency_proto::create_ticket::NewTicket;
use agency_proto::tickets::Priority;
use agency_proto::{EnvelopeId, EnvelopeKind};
use common::*;
use serde_json::{json, Value};

fn new_ticket() -> NewTicket {
    NewTicket {
        id: EnvelopeId::from_bytes([7; 16]),
        target: "app#10".into(),
        title: "Fix the sign-in link".into(),
        priority: Some(Priority::High),
        by: id("alice"),
        by_participant: Some("owner".into()),
    }
}

fn listing_create() -> Fake {
    let fake = Fake::new();
    fake.answer(
        "describe",
        r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide","tickets","createTicket"],"label":"App"}}"#,
        0,
    );
    fake.answer("tickets", &format!(r#"{{"result":{TICKETS}}}"#), 0);
    fake.answer("createTicket", r#"{"result":{"ref":"app#31"}}"#, 0);
    fake
}

#[tokio::test]
async fn a_runtime_that_does_not_list_createticket_is_not_run_for_it() {
    let fake = Fake::new();
    let error = CommandRuntime::default()
        .create_ticket(&fake.team("app"), new_ticket())
        .await
        .unwrap_err();
    assert_eq!(error.status, 404);
    assert_eq!(fake.read("calls"), "describe\n");
}

#[tokio::test]
async fn a_runtime_that_lists_other_optional_ops_but_not_createticket_is_not_run_for_it() {
    let fake = Fake::new();
    fake.answer(
        "describe",
        r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide","tickets","prioritize"],"label":"App"}}"#,
        0,
    );
    let error = CommandRuntime::default()
        .create_ticket(&fake.team("app"), new_ticket())
        .await
        .unwrap_err();
    assert_eq!(error.status, 404);
    assert_eq!(fake.read("calls"), "describe\n");
}

#[tokio::test]
async fn asks_the_runtime_with_the_id_the_place_the_title_the_priority_and_who_decided() {
    let fake = listing_create();
    let created = CommandRuntime::default()
        .create_ticket(&fake.team("app"), new_ticket())
        .await
        .unwrap();
    assert_eq!(created.reference, "app#31");
    let asked: Value = serde_json::from_str(&fake.read("last-createTicket.json")).unwrap();
    assert_eq!(
        asked,
        json!({ "runtime": "agency-runtime/1", "org": "acme", "team": "app", "op": "createTicket",
                "id": "07070707070707070707070707070707", "target": "app#10",
                "title": "Fix the sign-in link", "priority": "high", "by": "alice", "byParticipant": "owner" })
    );
}

#[tokio::test]
async fn a_ticket_with_no_priority_is_asked_for_without_one() {
    let fake = listing_create();
    let bare = NewTicket {
        priority: None,
        by_participant: None,
        ..new_ticket()
    };
    CommandRuntime::default()
        .create_ticket(&fake.team("app"), bare)
        .await
        .unwrap();
    let asked: Value = serde_json::from_str(&fake.read("last-createTicket.json")).unwrap();
    assert!(asked.get("priority").is_none() && asked.get("byParticipant").is_none());
}

#[tokio::test]
async fn the_runtimes_refusal_is_passed_on() {
    let fake = listing_create();
    fake.answer(
        "createTicket",
        r#"{"error":{"status":404,"message":"no such place"}}"#,
        1,
    );
    let error = CommandRuntime::default()
        .create_ticket(&fake.team("app"), new_ticket())
        .await
        .unwrap_err();
    assert_eq!(
        (error.status, error.message.as_str()),
        (404, "no such place")
    );
}

#[tokio::test]
async fn an_answer_whose_ref_is_not_usable_is_no_success() {
    for reference in ["", "has\u{202e}hidden", &"x".repeat(201)] {
        let fake = listing_create();
        fake.answer(
            "createTicket",
            &json!({ "result": { "ref": reference } }).to_string(),
            0,
        );
        let error = CommandRuntime::default()
            .create_ticket(&fake.team("app"), new_ticket())
            .await
            .unwrap_err();
        assert_eq!(error.status, 503, "{reference:?}");
        assert!(!error.is_refusal(), "it is tried again: {reference:?}");
    }
}

#[tokio::test]
async fn a_new_ticket_is_never_handed_to_decide() {
    let fake = listing_create();
    let mut as_decision = decision("high");
    as_decision.kind = EnvelopeKind::CreateTicket;
    let error = CommandRuntime::default()
        .decide(&fake.team("app"), as_decision)
        .await
        .unwrap_err();
    assert_eq!(error.status, 400);
    assert_eq!(fake.read("calls"), "", "the runtime was not run at all");
}

#[tokio::test]
async fn the_tickets_kept_for_the_team_are_read_again_after_a_ticket_is_made() {
    let fake = listing_create();
    let runtime = CommandRuntime::default();
    let team = fake.team("app");
    runtime.tickets(&team).await.unwrap();
    runtime.tickets(&team).await.unwrap();
    assert_eq!(
        fake.read("calls"),
        "describe\ntickets\n",
        "the second read is served from memory"
    );
    runtime.create_ticket(&team, new_ticket()).await.unwrap();
    runtime.tickets(&team).await.unwrap();
    assert_eq!(
        fake.read("calls"),
        "describe\ntickets\ncreateTicket\ntickets\n",
        "what was kept is dropped and read again"
    );
}
