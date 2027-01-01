use super::*;
use crate::conversations::{MessageState, RecordEntry};
use crate::guests::Guest;
use crate::outbox::ParcelBody;
use agency_proto::{AccountKey, Envelope, EnvelopeId, EnvelopeKind, Kind, Payload, Signed};
use proptest::prelude::*;

const TAKEN: &str = "2026-11-24T12:00:00Z";
const HANDED: &str = "2026-11-24T12:00:05Z";
const SILENT: &str = "2026-11-24T11:00:00Z";

fn id(text: &str) -> Id {
    Id::parse(text).unwrap()
}

fn time(text: &str) -> Timestamp {
    Timestamp::parse(text).unwrap()
}

fn message(handed_at: Option<&str>) -> ConversationRecord {
    ConversationRecord {
        member: id("alice"),
        participant: "lead".into(),
        at: TAKEN.into(),
        taken_at: TAKEN.into(),
        entry: RecordEntry::Message {
            id: EnvelopeId::from_bytes([1; 16]),
            text: "Where are we?".into(),
            state: MessageState::Queued,
            reason: None,
        },
        seq: 1,
        handed_at: handed_at.map(str::to_owned),
    }
}

fn decision(attempts: u32) -> Parcel {
    let envelope = Envelope {
        id: EnvelopeId::from_bytes([2; 16]),
        org: id("acme"),
        team: id("app"),
        kind: EnvelopeKind::Answer,
        target: "r-1".into(),
        payload: Payload {
            text: String::new(),
            choice: Some("ok".into()),
            seen: None,
        },
        account: id("alice"),
        at: TAKEN.into(),
    };
    let key = AccountKey::from_seed([3; 32]);
    let signed = Signed::sign(Kind::Envelope, envelope, key.public().device_id(), &key).unwrap();
    let body = ParcelBody::Envelope(Box::new(signed));
    Parcel {
        attempts,
        ..Parcel::new("http://127.0.0.1:1".into(), body, TAKEN)
    }
}

fn silent() -> TeamNode {
    TeamNode::Silent(time(SILENT))
}

fn said(part: SilentPart, since: &str) -> Option<WaitsOn> {
    Some(waits(part, time(since)))
}

#[test]
fn a_message_a_node_elsewhere_took_waits_for_the_agent_since_then() {
    let found = of_message(&TeamNode::Answers, &message(Some(HANDED)));
    assert_eq!(found, said(SilentPart::Agent, HANDED));
}

#[test]
fn a_message_with_no_time_of_its_handing_says_nothing_and_no_other_time_stands_in() {
    assert_eq!(of_message(&TeamNode::Answers, &message(None)), None);
    let torn = message(Some("yesterday"));
    assert_eq!(of_message(&TeamNode::Answers, &torn), None);
}

#[test]
fn a_silent_node_comes_before_the_agent_also_for_a_message_it_had_taken() {
    for handed_at in [None, Some(HANDED)] {
        let found = of_message(&silent(), &message(handed_at));
        assert_eq!(found, said(SilentPart::TeamNode, SILENT), "{handed_at:?}");
    }
}

#[test]
fn a_node_that_answers_with_an_error_or_was_not_read_names_no_part() {
    assert_eq!(of_message(&TeamNode::Unknown, &message(Some(HANDED))), None);
    assert_eq!(
        of_decision(
            &TeamNode::Unknown,
            &decision(3),
            &Caller::Owner,
            &time(TAKEN)
        ),
        None
    );
}

#[test]
fn a_message_to_a_team_here_waits_for_the_agent_since_this_node_took_it() {
    let found = of_message(&TeamNode::Here, &message(None));
    assert_eq!(found, said(SilentPart::Agent, TAKEN));
}

#[test]
fn a_decision_for_a_team_here_says_nothing_before_its_first_try_has_ended() {
    assert_eq!(
        of_decision(&TeamNode::Here, &decision(0), &Caller::Owner, &time(TAKEN)),
        None
    );
    let tried = of_decision(&TeamNode::Here, &decision(1), &Caller::Owner, &time(TAKEN));
    assert_eq!(tried, said(SilentPart::Agent, TAKEN));
}

#[test]
fn a_decision_on_its_way_to_a_node_that_answers_says_nothing() {
    assert_eq!(
        of_decision(
            &TeamNode::Answers,
            &decision(1),
            &Caller::Owner,
            &time(TAKEN)
        ),
        None
    );
}

#[test]
fn what_is_known_of_a_node_is_what_this_nodes_last_read_of_it_gave() {
    let read = Replica {
        fetched_at: Some(SILENT.into()),
        ..Replica::default()
    };
    assert_eq!(of_replica(&Replica::default()), TeamNode::Unknown);
    assert_eq!(of_replica(&read), TeamNode::Answers);
    let failing = |code| Replica {
        failures: 1,
        error_code: code,
        failing_since: Some(SILENT.into()),
        ..read.clone()
    };
    assert_eq!(
        of_replica(&failing(Some(ReasonCode::CouldNotReach))),
        silent()
    );
    let others = ReasonCode::ALL
        .into_iter()
        .filter(|code| *code != ReasonCode::CouldNotReach);
    for code in others.map(Some).chain([None]) {
        assert_eq!(of_replica(&failing(code)), TeamNode::Unknown, "{code:?}");
    }
}

proptest! {
    /// A guest is told nothing of the time before their own decision; the owner sees the true beginning.
    #[test]
    fn a_guest_is_never_told_of_a_time_before_their_decision(silent_for in -100_000i64..100_000) {
        use agency_proto::clock::{format, parse, Duration};
        let made = time(TAKEN);
        let begun = format(parse(TAKEN).unwrap() - Duration::seconds(silent_for));
        let silent = TeamNode::Silent(time(&begun));
        let owners = of_decision(&silent, &decision(1), &Caller::Owner, &made).unwrap();
        prop_assert_eq!(owners.since.as_str(), begun.as_str());
        let guest = Caller::Guest(Guest::new("carol@example.com", id("acme"), id("carol")));
        let guests = of_decision(&silent, &decision(1), &guest, &made).unwrap();
        let later = if silent_for > 0 { TAKEN } else { begun.as_str() };
        prop_assert_eq!(guests.since.as_str(), later);
    }
}
