//! Changing a task's status and assignee on the team's node: only the team's owner may, a decision older than
//! the last one of its kind applied to the task is refused, and what is applied reaches the team's runtime
//! through `setStatus` and `assign`, which change its board only while it says what the signer saw.
mod common;

use agency_adapters::memory::MemoryRuntimeState;
use agency_core::decisions::{accept_envelope, Accepted};
use agency_core::ErrorKind;
use agency_proto::refusal::RefusalCode;
use agency_proto::ticket_change::{Seen, TaskChange};
use agency_proto::tickets::Tickets;
use agency_proto::view::WorkStatus;
use agency_proto::{Envelope, EnvelopeId, EnvelopeKind, Kind, Payload, Signed};
use common::{alice, device, id, joined_bob, Running};
use std::sync::{Arc, Mutex};

type Memory = Arc<Mutex<MemoryRuntimeState>>;

const T_EARLY: &str = "2026-11-24T12:00:00Z";
const T_LATE: &str = "2026-11-24T12:02:00Z";
const T_NOW: &str = common::T0;

/// The team's board: `app#12` is in progress with `dev`, `app#13` waits with no one.
fn board(memory: &Memory) {
    let ticket = |reference: &str, status: &str, assignee: Option<&str>| {
        let mut ticket = serde_json::json!({
            "ref": reference, "title": "Fix the sign-in link", "status": status,
            "statusWith": reference, "assignWith": reference, "pullRequests": []
        });
        if let Some(assignee) = assignee {
            ticket["assignee"] = assignee.into();
        }
        ticket
    };
    let tickets: Tickets = serde_json::from_value(serde_json::json!({
        "org": "acme", "team": "app", "generatedAt": T_NOW, "epics": [], "assignees": ["dev", "qa"],
        "withoutEpic": [ticket("app#12", "inProgress", Some("dev")), ticket("app#13", "next", None)]
    }))
    .unwrap();
    memory.lock().unwrap().tickets = Some(Ok(tickets));
}

/// The status and assignee of `reference` on the board.
fn on_board(memory: &Memory, reference: &str) -> (WorkStatus, Option<String>) {
    let state = memory.lock().unwrap();
    let tickets = state.tickets.as_ref().unwrap().as_ref().unwrap();
    let ticket = tickets
        .all()
        .into_iter()
        .find(|ticket| ticket.reference == reference)
        .unwrap();
    (ticket.status, ticket.assignee.clone())
}

fn seen(status: WorkStatus, assignee: Option<&str>) -> Seen {
    Seen {
        status,
        assignee: assignee.map(str::to_owned),
    }
}

/// A decision of `account`'s node about `target`, made at `at`, signed by `key`.
#[allow(clippy::too_many_arguments)]
fn decision(
    running: &Running,
    key: &agency_proto::AccountKey,
    byte: u8,
    kind: EnvelopeKind,
    target: &str,
    choice: Option<&str>,
    seen: Seen,
    at: &str,
) -> Signed<Envelope> {
    let body = Envelope {
        id: EnvelopeId::from_bytes([byte; 16]),
        kind,
        org: id("acme"),
        team: id("app"),
        target: target.into(),
        payload: Payload {
            text: String::new(),
            choice: choice.map(str::to_owned),
            seen: Some(seen),
        },
        account: running.node.account(),
        at: at.into(),
    };
    Signed::sign(Kind::Envelope, body, key.public().device_id(), key).unwrap()
}

async fn accept(alice: &Running, signed: Signed<Envelope>) -> agency_core::Result<Accepted> {
    accept_envelope(&alice.node, &id("acme"), &id("app"), signed).await
}

fn done(memory: &Memory) -> usize {
    memory.lock().unwrap().changed.len()
}

#[tokio::test]
async fn the_owners_status_and_assignee_change_the_board_and_a_task_in_progress_waits_again() {
    let (alice, memory) = alice().await;
    board(&memory);
    let key = device(&alice).await;
    let held = seen(WorkStatus::InProgress, Some("dev"));
    let give = decision(
        &alice,
        &key,
        1,
        EnvelopeKind::Assign,
        "app#12",
        Some("qa"),
        held,
        T_EARLY,
    );
    assert_eq!(accept(&alice, give).await.unwrap(), Accepted::Applied);
    assert_eq!(
        on_board(&memory, "app#12"),
        (WorkStatus::Next, Some("qa".into()))
    );

    let next = seen(WorkStatus::Next, Some("qa"));
    let finish = decision(
        &alice,
        &key,
        2,
        EnvelopeKind::SetStatus,
        "app#12",
        Some("done"),
        next,
        T_LATE,
    );
    assert_eq!(accept(&alice, finish).await.unwrap(), Accepted::Applied);
    assert_eq!(
        on_board(&memory, "app#12"),
        (WorkStatus::Done, Some("qa".into()))
    );

    let done_with = seen(WorkStatus::Done, Some("qa"));
    let drop = decision(
        &alice,
        &key,
        3,
        EnvelopeKind::Assign,
        "app#12",
        None,
        done_with,
        T_NOW,
    );
    assert_eq!(
        accept(&alice, drop).await.unwrap_err().kind,
        ErrorKind::BadRequest,
        "older than the last assign"
    );
    assert!(
        memory.lock().unwrap().applied.is_empty(),
        "neither goes through `decide`"
    );
}

#[tokio::test]
async fn nobody_but_the_teams_owner_changes_a_task_not_even_the_root() {
    let (alice, memory) = alice().await;
    board(&memory);
    let bob = joined_bob(&alice).await;
    let bob_key = device(&bob).await;
    let alice_key = device(&alice).await;
    let held = seen(WorkStatus::InProgress, Some("dev"));

    let by_member = decision(
        &bob,
        &bob_key,
        4,
        EnvelopeKind::SetStatus,
        "app#12",
        Some("done"),
        held.clone(),
        T_NOW,
    );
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
    let by_root = decision(
        &alice,
        &alice_key,
        5,
        EnvelopeKind::Assign,
        "app#12",
        None,
        held,
        T_NOW,
    );
    let refused = accept(&alice, by_root).await.unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Forbidden, "the root is no owner");
    assert_eq!(refused.message, member_words, "the same words for everyone");
    assert!(!refused.message.contains("app#12"), "nothing of the task");
    assert_eq!(done(&memory), 0);
}

#[tokio::test]
async fn a_decision_older_than_the_last_of_its_kind_is_refused_and_each_kind_has_its_own_order() {
    let (alice, memory) = alice().await;
    board(&memory);
    let key = device(&alice).await;
    let waits = seen(WorkStatus::Next, None);
    let newer = decision(
        &alice,
        &key,
        6,
        EnvelopeKind::SetStatus,
        "app#13",
        Some("backlog"),
        waits,
        T_LATE,
    );
    assert_eq!(accept(&alice, newer).await.unwrap(), Accepted::Applied);

    let backlog = seen(WorkStatus::Backlog, None);
    for (byte, at) in [(7, T_EARLY), (8, T_LATE)] {
        let older = decision(
            &alice,
            &key,
            byte,
            EnvelopeKind::SetStatus,
            "app#13",
            Some("next"),
            backlog.clone(),
            at,
        );
        let refused = accept(&alice, older).await.unwrap_err();
        assert_eq!(
            refused.code,
            Some(RefusalCode::NewerDecisionApplied),
            "{at}"
        );
    }
    let other_kind = decision(
        &alice,
        &key,
        9,
        EnvelopeKind::Assign,
        "app#13",
        Some("qa"),
        backlog,
        T_EARLY,
    );
    assert_eq!(accept(&alice, other_kind).await.unwrap(), Accepted::Applied);
    assert_eq!(done(&memory), 2);
}

#[tokio::test]
async fn a_board_that_differs_from_what_was_seen_refuses_and_leaves_no_record() {
    let (alice, memory) = alice().await;
    board(&memory);
    let key = device(&alice).await;
    let stale = seen(WorkStatus::Next, Some("dev"));
    let unseen = decision(
        &alice,
        &key,
        10,
        EnvelopeKind::Assign,
        "app#12",
        Some("qa"),
        stale,
        T_LATE,
    );
    let refused = accept(&alice, unseen).await.unwrap_err();
    assert_eq!(refused.kind, ErrorKind::BadRequest);
    assert_eq!(
        on_board(&memory, "app#12"),
        (WorkStatus::InProgress, Some("dev".into())),
        "not taken unseen"
    );

    let held = seen(WorkStatus::InProgress, Some("dev"));
    let earlier = decision(
        &alice,
        &key,
        11,
        EnvelopeKind::Assign,
        "app#12",
        Some("qa"),
        held,
        T_EARLY,
    );
    assert_eq!(
        accept(&alice, earlier).await.unwrap(),
        Accepted::Applied,
        "a refused decision left no record that holds an earlier one back"
    );
}

#[tokio::test]
async fn a_copy_is_applied_once() {
    let (alice, memory) = alice().await;
    board(&memory);
    let key = device(&alice).await;
    let held = seen(WorkStatus::InProgress, Some("dev"));
    let signed = decision(
        &alice,
        &key,
        12,
        EnvelopeKind::SetStatus,
        "app#12",
        Some("release"),
        held,
        T_EARLY,
    );
    assert_eq!(
        accept(&alice, signed.clone()).await.unwrap(),
        Accepted::Applied
    );
    assert_eq!(accept(&alice, signed).await.unwrap(), Accepted::Duplicate);
    assert_eq!(done(&memory), 1);
}

#[tokio::test]
async fn a_record_of_task_changes_that_cannot_be_read_applies_nothing_and_is_not_written_over() {
    let (alice, memory) = alice().await;
    board(&memory);
    let key = device(&alice).await;
    let held = seen(WorkStatus::InProgress, Some("dev"));
    let first = decision(
        &alice,
        &key,
        13,
        EnvelopeKind::SetStatus,
        "app#12",
        Some("next"),
        held,
        T_LATE,
    );
    assert_eq!(accept(&alice, first).await.unwrap(), Accepted::Applied);
    let path = alice.data_dir().join("task-changes.json");
    let broken = "{ not a record of tasks";
    std::fs::write(&path, broken).unwrap();

    let next = seen(WorkStatus::Next, Some("dev"));
    let older = decision(
        &alice,
        &key,
        14,
        EnvelopeKind::SetStatus,
        "app#12",
        Some("done"),
        next,
        T_EARLY,
    );
    let refused = accept(&alice, older).await.unwrap_err();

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
    assert_eq!(done(&memory), 1, "the runtime was not asked again");
}

#[tokio::test]
async fn the_board_keeps_its_own_rules_and_the_runtime_is_told_who_decided() {
    let (alice, memory) = alice().await;
    board(&memory);
    let key = device(&alice).await;
    let waits = seen(WorkStatus::Next, None);
    for (byte, kind, choice) in [
        (15, EnvelopeKind::SetStatus, "inProgress"),
        (16, EnvelopeKind::Assign, "nobody"),
    ] {
        let against = decision(
            &alice,
            &key,
            byte,
            kind,
            "app#13",
            Some(choice),
            waits.clone(),
            T_EARLY,
        );
        let refused = accept(&alice, against).await.unwrap_err();
        assert_eq!(refused.kind, ErrorKind::BadRequest, "{choice}");
    }
    assert_eq!(on_board(&memory, "app#13"), (WorkStatus::Next, None));

    let other = seen(WorkStatus::Backlog, None);
    let already = decision(
        &alice,
        &key,
        17,
        EnvelopeKind::SetStatus,
        "app#13",
        Some("next"),
        other,
        T_EARLY,
    );
    assert_eq!(
        accept(&alice, already).await.unwrap(),
        Accepted::Applied,
        "already so"
    );
    let state = memory.lock().unwrap();
    let TaskChange::Status(told) = &state.changed[0] else {
        panic!("a status change")
    };
    assert_eq!(told.by, id("alice"));
    assert!(
        told.by_participant.is_some(),
        "the runtime's name for who decided"
    );
}

#[tokio::test]
async fn a_change_whose_answer_was_lost_writes_nothing_when_it_is_sent_again() {
    let (alice, memory) = alice().await;
    board(&memory);
    let key = device(&alice).await;
    let held = seen(WorkStatus::InProgress, Some("dev"));
    let give = decision(
        &alice,
        &key,
        18,
        EnvelopeKind::Assign,
        "app#12",
        Some("qa"),
        held,
        T_EARLY,
    );
    memory.lock().unwrap().change_answers_lost = 1;
    let lost = accept(&alice, give.clone()).await.unwrap_err();
    assert_eq!(lost.kind, ErrorKind::Unavailable);

    // The board has moved on to exactly what the signer saw: only the id says that the change was made.
    board(&memory);
    assert_eq!(accept(&alice, give).await.unwrap(), Accepted::Applied);
    assert_eq!(
        on_board(&memory, "app#12"),
        (WorkStatus::InProgress, Some("dev".into()))
    );
    assert_eq!(done(&memory), 1);
}
