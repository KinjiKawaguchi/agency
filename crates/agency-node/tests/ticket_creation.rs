//! Creating a ticket on the team's node: only the team's owner may, what is applied reaches the team's runtime through
//! `createTicket` with the envelope's id (never through `decide`), a copy is applied once, and a call whose
//! answer was lost is made again with the same id.
mod common;

use agency_adapters::memory::MemoryRuntimeState;
use agency_core::decisions::{accept_envelope, Accepted};
use agency_core::ports::TakenEnvelope;
use agency_core::ErrorKind;
use agency_proto::create_ticket::NewTicket;
use agency_proto::refusal::RefusalCode;
use agency_proto::tickets::Priority;
use agency_proto::{Envelope, EnvelopeId, EnvelopeKind, Kind, Payload, Signed};
use common::{alice, device, id, joined_bob, Running};
use std::sync::{Arc, Mutex};

type Memory = Arc<Mutex<MemoryRuntimeState>>;

const T_NOW: &str = common::T0;

/// A decision of the node's account to make a ticket at `target` titled `title`, with the priority `choice`.
fn create(
    running: &Running,
    key: &agency_proto::AccountKey,
    byte: u8,
    target: &str,
    title: &str,
    choice: Option<&str>,
) -> Signed<Envelope> {
    let body = Envelope {
        id: EnvelopeId::from_bytes([byte; 16]),
        kind: EnvelopeKind::CreateTicket,
        org: id("acme"),
        team: id("app"),
        target: target.into(),
        payload: Payload {
            text: title.into(),
            choice: choice.map(str::to_owned),
            seen: None,
        },
        account: running.node.account(),
        at: T_NOW.into(),
    };
    Signed::sign(Kind::Envelope, body, key.public().device_id(), key).unwrap()
}

async fn accept(
    running: &Running,
    signed: Signed<Envelope>,
) -> agency_core::Result<agency_core::decisions::Accepted> {
    accept_envelope(&running.node, &id("acme"), &id("app"), signed).await
}

fn made(memory: &Memory) -> Vec<(NewTicket, String)> {
    memory.lock().unwrap().created.clone()
}

#[tokio::test]
async fn the_owners_ticket_reaches_the_runtime_with_the_envelopes_id_and_never_through_decide() {
    let (alice, memory) = alice().await;
    let key = device(&alice).await;
    let signed = create(
        &alice,
        &key,
        1,
        "app#10",
        "  Fix the sign-in link  ",
        Some("high"),
    );
    assert_eq!(accept(&alice, signed).await.unwrap(), Accepted::Applied);
    let made = made(&memory);
    assert_eq!(made.len(), 1);
    let (ticket, reference) = &made[0];
    assert_eq!(ticket.id, EnvelopeId::from_bytes([1; 16]));
    assert_eq!(ticket.target, "app#10");
    assert_eq!(ticket.title, "Fix the sign-in link", "the title is trimmed");
    assert_eq!(ticket.priority, Some(Priority::High));
    assert_eq!(ticket.by.to_string(), "alice");
    assert_eq!(reference, "app#100");
    assert!(
        memory.lock().unwrap().applied.is_empty(),
        "a ticket never goes through `decide`"
    );

    let bare = create(&alice, &key, 2, "app", "No priority", None);
    assert_eq!(accept(&alice, bare).await.unwrap(), Accepted::Applied);
    assert_eq!(made_priorities(&memory), [Some(Priority::High), None]);
}

fn made_priorities(memory: &Memory) -> Vec<Option<Priority>> {
    made(memory)
        .into_iter()
        .map(|(ticket, _)| ticket.priority)
        .collect()
}

#[tokio::test]
async fn nobody_but_the_teams_owner_creates_a_ticket_not_even_the_root() {
    let (alice, memory) = alice().await;
    let bob = joined_bob(&alice).await;
    let bob_key = device(&bob).await;
    let alice_key = device(&alice).await;

    let by_member = create(&bob, &bob_key, 3, "app#10", "From bob", None);
    let refused = accept(&alice, by_member).await.unwrap_err();
    assert_eq!(
        refused.kind,
        ErrorKind::Forbidden,
        "a member who is no owner"
    );
    let member_words = refused.message.clone();

    alice
        .node
        .update_config(|config| config.teams[0].owner = id("bob"))
        .unwrap();
    let by_root = create(&alice, &alice_key, 4, "app#10", "From the root", None);
    let refused = accept(&alice, by_root).await.unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Forbidden, "the root is no owner");
    assert_eq!(refused.message, member_words, "the same words for everyone");
    assert!(!refused.message.contains("app#10"), "nothing of the board");
    assert!(made(&memory).is_empty());

    let by_owner = create(&bob, &bob_key, 5, "app#10", "From the owner", None);
    assert_eq!(accept(&alice, by_owner).await.unwrap(), Accepted::Applied);
    let made = made(&memory);
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].0.by.to_string(), "bob");
}

#[tokio::test]
async fn an_envelope_sent_twice_makes_one_ticket() {
    let (alice, memory) = alice().await;
    let key = device(&alice).await;
    let signed = create(&alice, &key, 6, "app#10", "Once", None);
    assert_eq!(
        accept(&alice, signed.clone()).await.unwrap(),
        Accepted::Applied
    );
    assert_eq!(accept(&alice, signed).await.unwrap(), Accepted::Duplicate);
    assert_eq!(made(&memory).len(), 1);
}

#[tokio::test]
async fn a_call_whose_answer_was_lost_is_made_again_with_the_same_id_and_makes_one_ticket() {
    let (alice, memory) = alice().await;
    let key = device(&alice).await;
    memory.lock().unwrap().create_answers_lost = 1;
    let signed = create(&alice, &key, 7, "app#10", "Lost answer", None);

    let first = accept(&alice, signed.clone()).await.unwrap_err();
    assert_eq!(first.kind, ErrorKind::Unavailable, "the node did not hear");
    assert_eq!(made(&memory).len(), 1, "the runtime made it");

    assert_eq!(accept(&alice, signed).await.unwrap(), Accepted::Applied);
    assert_eq!(
        made(&memory).len(),
        1,
        "the retry, with the same id, made nothing more"
    );
}

/// The node stops while the runtime has the ticket in hand.
async fn stopped_while_making(alice: &mut Running, memory: &Memory, signed: &Signed<Envelope>) {
    let gate = agency_adapters::memory::AgentMessageGate::default();
    memory.lock().unwrap().decision_gate = Some(gate.clone());
    let (node, copy) = (alice.node.clone(), signed.clone());
    let open = tokio::spawn(async move {
        accept_envelope(&node, &id("acme"), &id("app"), copy)
            .await
            .map(|_| ())
    });
    let entered = tokio::time::timeout(std::time::Duration::from_secs(10), gate.entered.notified());
    entered.await.expect("the runtime is asked");
    let busy = accept(alice, signed.clone()).await.unwrap_err();
    assert_eq!(busy.kind, ErrorKind::Unavailable, "a copy comes again");
    open.abort();
    assert!(open.await.is_err(), "it never ended");
    memory.lock().unwrap().decision_gate = None;
    alice.restart().await;
}

/// The node stops while the runtime makes the ticket, twice: before it is made, and after. Nobody has to look, as with a
/// decision that carries no id: each try after a stop hands over the same id.
#[tokio::test]
async fn a_ticket_whose_node_stopped_in_the_middle_is_handed_over_again_and_made_once() {
    let (mut alice, memory) = alice().await;
    let key = device(&alice).await;
    let signed = create(&alice, &key, 8, "app#10", "Stopped", None);
    for is_made in [false, true] {
        stopped_while_making(&mut alice, &memory, &signed).await;
        if !is_made {
            memory.lock().unwrap().created.clear();
        }
    }

    let again = accept(&alice, signed.clone()).await.unwrap();
    assert_eq!((again, made(&memory).len()), (Accepted::Applied, 1));
    assert_eq!(accept(&alice, signed).await.unwrap(), Accepted::Duplicate);
    assert_eq!(made(&memory).len(), 1);
}

/// The ticket may have been made before the stop: a refusal of the next try does not say that it was not.
#[tokio::test]
async fn a_ticket_cut_short_and_then_refused_is_told_as_one_nobody_can_know() {
    let (mut alice, memory) = alice().await;
    let key = device(&alice).await;
    let signed = create(&alice, &key, 8, "app#10", "Stopped", None);
    stopped_while_making(&mut alice, &memory, &signed).await;
    memory.lock().unwrap().cannot_create = true;
    for _ in 0..2 {
        let refused = accept(&alice, signed.clone()).await.unwrap_err();
        assert_eq!(refused.code, Some(RefusalCode::EnvelopeCutShort));
    }
    memory.lock().unwrap().cannot_create = false;
    let again = accept(&alice, signed).await.unwrap();
    assert_eq!((again, made(&memory).len()), (Accepted::Applied, 1));
}

/// A decision of another team, or of a command beside the node, may be applied at the same moment.
#[tokio::test]
async fn a_ticket_that_stays_cut_short_leaves_the_mark_of_another_decision_alone() {
    let (mut alice, memory) = alice().await;
    let key = device(&alice).await;
    let signed = create(&alice, &key, 8, "app#10", "Stopped", None);
    stopped_while_making(&mut alice, &memory, &signed).await;
    let other = EnvelopeId::from_bytes([9; 16]);
    alice
        .node
        .store()
        .record_applying(&other, "ab12", T_NOW)
        .unwrap();
    memory.lock().unwrap().cannot_create = true;
    accept(&alice, signed.clone()).await.unwrap_err();
    let taken = |id| alice.node.store().envelope_taken(id).unwrap();
    let is_cut_short = matches!(taken(&signed.body.id), Some(TakenEnvelope::CutShort { .. }));
    assert!(is_cut_short);
    assert_eq!(taken(&other), Some(TakenEnvelope::InHand));
}

#[tokio::test]
async fn a_runtime_that_cannot_take_a_ticket_refuses_it_and_the_refusal_is_not_retried() {
    let (alice, memory) = alice().await;
    let key = device(&alice).await;
    memory.lock().unwrap().cannot_create = true;
    let signed = create(&alice, &key, 8, "app#10", "Nowhere", None);
    let refused = accept(&alice, signed).await.unwrap_err();
    assert_eq!(refused.kind, ErrorKind::NotFound);
    assert!(made(&memory).is_empty());
}

#[tokio::test]
async fn the_title_and_the_priority_are_checked_before_anything_reaches_the_runtime() {
    let (alice, memory) = alice().await;
    let key = device(&alice).await;
    let long = "x".repeat(201);
    for (byte, title, choice) in [
        (9, "", None),
        (10, "   ", None),
        (11, long.as_str(), None),
        (12, "two\nlines", None),
        (13, "hidden\u{202e}text", None),
        (14, "Fine", Some("none")),
        (15, "Fine", Some("urgent")),
    ] {
        let signed = create(&alice, &key, byte, "app#10", title, choice);
        // A client signs only a well-formed one; a node builds the envelope the same way and checks its shape.
        assert!(
            signed.body.validate().is_err(),
            "{title:?} {choice:?} is malformed"
        );
        let refused = accept(&alice, signed).await.unwrap_err();
        assert_eq!(refused.kind, ErrorKind::BadRequest, "{title:?} {choice:?}");
    }
    assert!(made(&memory).is_empty());
}
