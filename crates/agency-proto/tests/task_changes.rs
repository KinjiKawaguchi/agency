//! The shape of a `setStatus` and an `assign` envelope (docs/protocol.md, "Changing a task's status and
//! assignee"): what each takes as its choice and as the task seen, and that no other kind carries a task seen.
mod common;

use agency_proto::ticket_change::{is_assignee, parse_status, Seen};
use agency_proto::tickets::{Tickets, MAX_ASSIGNEES};
use agency_proto::view::WorkStatus;
use agency_proto::{Envelope, EnvelopeKind, Id};
use proptest::prelude::*;

const STATUS_WORDS: [&str; 5] = ["backlog", "next", "inProgress", "release", "done"];

fn task_envelope(
    kind: EnvelopeKind,
    text: &str,
    choice: Option<String>,
    seen: Option<Seen>,
) -> Envelope {
    let mut envelope = common::set_status_envelope();
    envelope.kind = kind;
    envelope.payload.text = text.to_owned();
    envelope.payload.choice = choice;
    envelope.payload.seen = seen;
    envelope
}

fn held() -> Option<Seen> {
    Some(Seen {
        status: WorkStatus::Next,
        assignee: Some("dev".into()),
    })
}

#[test]
fn a_status_change_takes_one_of_the_five_statuses_the_task_seen_and_no_text() {
    let kind = EnvelopeKind::SetStatus;
    for word in STATUS_WORDS {
        let envelope = task_envelope(kind, "", Some(word.into()), held());
        assert_eq!(envelope.validate(), Ok(()), "{word}");
    }
    for (choice, text, seen) in [
        (None, "", held()),
        (Some("open"), "", held()),
        (Some("done"), "why", held()),
        (Some("done"), "", None),
    ] {
        let envelope = task_envelope(kind, text, choice.map(str::to_owned), seen.clone());
        assert!(envelope.validate().is_err(), "{choice:?} {text:?} {seen:?}");
    }
}

#[test]
fn an_assignment_takes_a_name_or_no_one_the_task_seen_and_no_text() {
    let kind = EnvelopeKind::Assign;
    for choice in [None, Some("qa".to_owned())] {
        assert_eq!(task_envelope(kind, "", choice, held()).validate(), Ok(()));
    }
    for (choice, text, seen) in [
        (Some(""), "", held()),
        (Some("a\nb"), "", held()),
        (Some("qa"), "why", held()),
        (Some("qa"), "", None),
    ] {
        let envelope = task_envelope(kind, text, choice.map(str::to_owned), seen.clone());
        assert!(envelope.validate().is_err(), "{choice:?} {text:?} {seen:?}");
    }
}

#[test]
fn no_other_kind_carries_a_task_as_seen() {
    for envelope in [
        common::envelope("2026-11-24T12:00:00Z"),
        common::prioritize_envelope(),
        common::create_ticket_envelope(),
    ] {
        assert_eq!(envelope.validate(), Ok(()), "{:?}", envelope.kind);
        let mut with_seen = envelope;
        with_seen.payload.seen = held();
        assert!(with_seen.validate().is_err(), "{:?}", with_seen.kind);
    }
}

#[test]
fn the_kinds_and_the_task_seen_are_written_as_the_protocol_says() {
    let mut envelope = common::set_status_envelope();
    let written = serde_json::to_value(&envelope).unwrap();
    assert_eq!(written["kind"], "setStatus");
    assert_eq!(
        written["payload"]["seen"],
        serde_json::json!({ "status": "inProgress", "assignee": "dev" })
    );
    envelope.kind = EnvelopeKind::Assign;
    envelope.payload.seen = None;
    let written = serde_json::to_value(&envelope).unwrap();
    assert_eq!(written["kind"], "assign");
    assert!(written["payload"].get("seen").is_none());
}

const TICKETS: &str = include_str!("../../../testdata/tickets.sample.json");

fn checked(change: impl Fn(&mut Tickets)) -> Result<(), String> {
    let mut tickets: Tickets = serde_json::from_str(TICKETS).unwrap();
    change(&mut tickets);
    tickets.check(&Id::parse("acme").unwrap(), &Id::parse("app").unwrap())
}

#[test]
fn an_answer_with_too_many_or_unusable_assignees_is_refused_whole() {
    let names = |count: usize| (0..count).map(|n| format!("dev{n}")).collect::<Vec<_>>();
    assert_eq!(
        checked(|tickets| tickets.assignees = names(MAX_ASSIGNEES)),
        Ok(())
    );
    assert!(checked(|tickets| tickets.assignees = names(MAX_ASSIGNEES + 1)).is_err());
    assert!(checked(|tickets| tickets.assignees = vec!["a\nb".into()]).is_err());
}

#[test]
fn an_answer_with_a_change_target_no_envelope_could_name_is_refused_whole() {
    for target in ["app#20", "app 20"] {
        let is_usable = target == "app#20";
        let status = checked(|tickets| tickets.without_epic[0].status_with = Some(target.into()));
        let assign = checked(|tickets| tickets.without_epic[0].assign_with = Some(target.into()));
        assert_eq!(
            (status.is_ok(), assign.is_ok()),
            (is_usable, is_usable),
            "{target}"
        );
    }
}

fn name() -> impl Strategy<Value = String> {
    prop_oneof![
        "[a-z]{0,12}",
        any::<String>(),
        Just("a".repeat(200)),
        Just("a".repeat(201)),
    ]
}

fn choice() -> impl Strategy<Value = Option<String>> {
    prop::option::of(prop_oneof![
        prop::sample::select(STATUS_WORDS.to_vec()).prop_map(str::to_owned),
        name(),
    ])
}

fn seen() -> impl Strategy<Value = Option<Seen>> {
    let status = prop::sample::select(vec![
        WorkStatus::Backlog,
        WorkStatus::Next,
        WorkStatus::InProgress,
        WorkStatus::Release,
        WorkStatus::Done,
    ]);
    prop::option::of(
        (status, prop::option::of(name())).prop_map(|(status, assignee)| Seen { status, assignee }),
    )
}

proptest! {
    #[test]
    fn a_status_change_is_taken_exactly_when_its_choice_is_a_status_and_its_seen_names_are_usable(
        choice in choice(), seen in seen()
    ) {
        let is_status = choice.as_deref().is_some_and(|choice| parse_status(choice).is_some());
        let is_seen = seen.as_ref().is_some_and(|seen| seen.assignee.as_deref().is_none_or(is_assignee));
        let envelope = task_envelope(EnvelopeKind::SetStatus, "", choice, seen);
        prop_assert_eq!(envelope.validate().is_ok(), is_status && is_seen);
    }

    #[test]
    fn an_assignment_is_taken_exactly_when_its_names_are_usable(choice in choice(), seen in seen()) {
        let is_name = choice.as_deref().is_none_or(is_assignee);
        let is_seen = seen.as_ref().is_some_and(|seen| seen.assignee.as_deref().is_none_or(is_assignee));
        let envelope = task_envelope(EnvelopeKind::Assign, "", choice, seen);
        prop_assert_eq!(envelope.validate().is_ok(), is_name && is_seen);
    }
}
