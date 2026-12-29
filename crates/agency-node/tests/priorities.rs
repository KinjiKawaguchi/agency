//! Setting a ticket's priority on the team's node: only the team's owner may, a decision older than the last
//! one applied to the ticket is refused, and what is applied reaches the team's runtime through `prioritize`.
mod common;

use agency_adapters::memory::MemoryRuntimeState;
use agency_core::decisions::{accept_envelope, Accepted};
use agency_core::ErrorKind;
use agency_proto::prioritize::PriorityChoice;
use agency_proto::refusal::RefusalCode;
use agency_proto::{Envelope, EnvelopeId, EnvelopeKind, Kind, Payload, Signed};
use common::{alice, device, id, joined_bob, Running};
use std::sync::{Arc, Mutex};

type Memory = Arc<Mutex<MemoryRuntimeState>>;

/// A decision of `account`'s node to give `target` the choice `choice`, made at `at`, signed by `key`.
fn prioritize(
    running: &Running,
    key: &agency_proto::AccountKey,
    byte: u8,
    target: &str,
    choice: &str,
    at: &str,
) -> Signed<Envelope> {
    let body = Envelope {
        id: EnvelopeId::from_bytes([byte; 16]),
        kind: EnvelopeKind::Prioritize,
        org: id("acme"),
        team: id("app"),
        target: target.into(),
        payload: Payload {
            text: String::new(),
            choice: Some(choice.into()),
            seen: None,
        },
        account: running.node.account(),
        at: at.into(),
    };
    Signed::sign(Kind::Envelope, body, key.public().device_id(), key).unwrap()
}

async fn accept(
    alice: &Running,
    signed: Signed<Envelope>,
) -> agency_core::Result<agency_core::decisions::Accepted> {
    accept_envelope(&alice.node, &id("acme"), &id("app"), signed).await
}

fn asked(memory: &Memory) -> Vec<(String, PriorityChoice, String)> {
    let state = memory.lock().unwrap();
    let asked = state.prioritized.iter();
    asked
        .map(|(target, choice, by)| (target.clone(), *choice, by.to_string()))
        .collect()
}

const T_EARLY: &str = "2026-11-24T12:00:00Z";
const T_LATE: &str = "2026-11-24T12:02:00Z";
const T_NOW: &str = common::T0;

#[tokio::test]
async fn the_owners_priority_reaches_the_runtime_and_none_clears() {
    let (alice, memory) = alice().await;
    let key = device(&alice).await;
    let high = prioritize(&alice, &key, 1, "app#12", "high", T_EARLY);
    assert_eq!(accept(&alice, high).await.unwrap(), Accepted::Applied);
    let clear = prioritize(&alice, &key, 2, "app#12", "none", T_LATE);
    assert_eq!(accept(&alice, clear).await.unwrap(), Accepted::Applied);
    assert_eq!(
        asked(&memory),
        [
            ("app#12".into(), PriorityChoice::High, "alice".into()),
            ("app#12".into(), PriorityChoice::Clear, "alice".into())
        ]
    );
    assert!(
        memory.lock().unwrap().applied.is_empty(),
        "a priority never goes through `decide`"
    );
}

#[tokio::test]
async fn nobody_but_the_teams_owner_sets_a_priority_not_even_the_root() {
    let (alice, memory) = alice().await;
    let bob = joined_bob(&alice).await;
    let bob_key = device(&bob).await;
    let alice_key = device(&alice).await;

    let by_member = prioritize(&bob, &bob_key, 3, "app#12", "high", T_NOW);
    let refused = accept(&alice, by_member).await.unwrap_err();
    assert_eq!(
        refused.kind,
        ErrorKind::Forbidden,
        "a member who is no owner"
    );
    let member_words = refused.message.clone();

    // bob owns the team now; alice is still the org's root and still a member.
    alice
        .node
        .update_config(|config| config.teams[0].owner = id("bob"))
        .unwrap();
    let by_root = prioritize(&alice, &alice_key, 4, "app#13", "high", T_NOW);
    let refused = accept(&alice, by_root).await.unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Forbidden, "the root is no owner");
    assert_eq!(refused.message, member_words, "the same words for everyone");
    assert!(!refused.message.contains("app#13"), "nothing of the ticket");
    assert!(asked(&memory).is_empty());

    let by_owner = prioritize(&bob, &bob_key, 5, "app#13", "low", T_NOW);
    assert_eq!(accept(&alice, by_owner).await.unwrap(), Accepted::Applied);
    assert_eq!(
        asked(&memory),
        [("app#13".into(), PriorityChoice::Low, "bob".into())]
    );
}

#[tokio::test]
async fn a_decision_older_than_the_last_applied_to_the_ticket_is_refused() {
    let (alice, memory) = alice().await;
    let key = device(&alice).await;
    let newer = prioritize(&alice, &key, 6, "app#12", "high", T_LATE);
    assert_eq!(accept(&alice, newer).await.unwrap(), Accepted::Applied);

    let older = prioritize(&alice, &key, 7, "app#12", "low", T_EARLY);
    let refused = accept(&alice, older).await.unwrap_err();
    assert_eq!(refused.kind, ErrorKind::BadRequest);
    assert_eq!(refused.code, Some(RefusalCode::NewerDecisionApplied));
    assert!(refused.message.contains("newer decision"));
    let same_time = prioritize(&alice, &key, 8, "app#12", "low", T_LATE);
    assert_eq!(
        accept(&alice, same_time).await.unwrap_err().kind,
        ErrorKind::BadRequest,
        "a decision made at the very time of the last is not later"
    );
    let other_ticket = prioritize(&alice, &key, 9, "app#99", "low", T_EARLY);
    assert_eq!(
        accept(&alice, other_ticket).await.unwrap(),
        Accepted::Applied,
        "the order is kept for each ticket"
    );
    assert_eq!(
        asked(&memory),
        [
            ("app#12".into(), PriorityChoice::High, "alice".into()),
            ("app#99".into(), PriorityChoice::Low, "alice".into())
        ]
    );
}

#[tokio::test]
async fn a_record_of_priorities_that_cannot_be_read_applies_nothing_and_is_not_written_over() {
    let (alice, memory) = alice().await;
    let key = device(&alice).await;
    let newer = prioritize(&alice, &key, 6, "app#12", "high", T_LATE);
    assert_eq!(accept(&alice, newer).await.unwrap(), Accepted::Applied);
    let path = alice.data_dir().join("prioritized.json");
    let good = std::fs::read_to_string(&path).unwrap();
    let broken = "{ not a record of tickets";
    std::fs::write(&path, broken).unwrap();

    let older = prioritize(&alice, &key, 7, "app#12", "low", T_EARLY);
    let refused = accept(&alice, older.clone()).await.unwrap_err();

    assert_eq!(
        refused.kind,
        ErrorKind::Unavailable,
        "not applied as if it were the latest"
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        broken,
        "the file is as it was"
    );
    assert_eq!(asked(&memory).len(), 1, "the runtime was not asked again");
    std::fs::write(&path, good).unwrap();
    assert_eq!(
        accept(&alice, older).await.unwrap_err().kind,
        ErrorKind::BadRequest
    );
}

#[tokio::test]
async fn an_envelope_sent_twice_is_applied_once_and_a_refusing_runtime_records_nothing() {
    let (alice, memory) = alice().await;
    let key = device(&alice).await;
    let signed = prioritize(&alice, &key, 10, "app#12", "high", T_EARLY);
    assert_eq!(
        accept(&alice, signed.clone()).await.unwrap(),
        Accepted::Applied
    );
    assert_eq!(accept(&alice, signed).await.unwrap(), Accepted::Duplicate);
    assert_eq!(asked(&memory).len(), 1);

    memory.lock().unwrap().unprioritizable = true;
    let refused_by_runtime = prioritize(&alice, &key, 11, "app#13", "high", T_LATE);
    let error = accept(&alice, refused_by_runtime.clone())
        .await
        .unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::NotFound,
        "the runtime cannot take it"
    );
    memory.lock().unwrap().unprioritizable = false;
    let again = prioritize(&alice, &key, 12, "app#13", "high", T_EARLY);
    assert_eq!(
        accept(&alice, again).await.unwrap(),
        Accepted::Applied,
        "a refused decision left no record, so an earlier one is not held back by it"
    );
}

#[tokio::test]
async fn a_node_that_cannot_read_the_kind_answers_400_which_is_not_retried() {
    let (alice, _memory) = alice().await;
    let key = device(&alice).await;
    let signed = prioritize(&alice, &key, 13, "app#12", "high", T_NOW);
    let mut body = serde_json::to_value(&signed).unwrap();
    body["body"]["kind"] = "prioritise".into();
    let response = common::post(&alice, "/fed/v1/teams/acme/app/envelopes", &body)
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    assert_eq!(
        status, 400,
        "an envelope with a kind this node does not know"
    );
    assert!(
        !agency_core::outbox::is_retryable(status),
        "the sender takes it as a refusal"
    );
}

#[tokio::test]
async fn a_signer_that_is_no_device_of_a_member_is_told_nothing_of_priorities() {
    let (alice, memory) = alice().await;
    let stranger = agency_proto::AccountKey::generate();
    let signed = prioritize(&alice, &stranger, 14, "app#12", "high", T_NOW);
    let refused = accept(&alice, signed).await.unwrap_err();
    assert_eq!(
        refused.kind,
        ErrorKind::NotFound,
        "refused like an unknown team, before anything is said of the kind or the owner"
    );
    assert!(asked(&memory).is_empty());
}

#[tokio::test]
async fn a_priority_is_not_handed_over_while_its_id_cannot_be_recorded() {
    let (alice, memory) = alice().await;
    let key = device(&alice).await;
    let signed = prioritize(&alice, &key, 20, "app#14", "high", T_EARLY);
    let blocked = agency_adapters::files::temp_path(&alice.data_dir().join("applied.json"));
    std::fs::create_dir(&blocked).unwrap();

    let refused = accept(&alice, signed).await.unwrap_err();

    assert_eq!(refused.kind, ErrorKind::Unavailable);
    assert!(asked(&memory).is_empty(), "the runtime was not handed it");
}

#[tokio::test]
async fn a_priority_the_runtime_refused_is_taken_when_the_same_envelope_comes_again() {
    let (alice, memory) = alice().await;
    let key = device(&alice).await;
    let signed = prioritize(&alice, &key, 21, "app#15", "high", T_EARLY);
    memory.lock().unwrap().unprioritizable = true;
    assert_eq!(
        accept(&alice, signed.clone()).await.unwrap_err().kind,
        ErrorKind::NotFound
    );
    memory.lock().unwrap().unprioritizable = false;

    assert_eq!(accept(&alice, signed).await.unwrap(), Accepted::Applied);
    assert_eq!(asked(&memory).len(), 1);
}
