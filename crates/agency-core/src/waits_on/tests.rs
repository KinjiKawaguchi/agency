use super::*;
use crate::conversations::{Handed, MessageState, RecordEntry};
use crate::guests::Guest;
use crate::outbox::ParcelBody;
use crate::ports::{PeerError, Sign};
use crate::views::LastRead;
use agency_proto::{AccountKey, Envelope, EnvelopeId, EnvelopeKind, Kind, Payload, Signed};
use proptest::prelude::*;

const TAKEN: &str = "2026-11-24T12:00:00Z";
const HANDED: &str = "2026-11-24T12:00:05Z";
const SILENT: &str = "2026-11-24T11:00:00Z";
const NOW: &str = "2026-11-24T13:00:00Z";
const NODE: &str = "https://web.example";

fn id(text: &str) -> Id {
    Id::parse(text).unwrap()
}

fn at(text: &str) -> OffsetDateTime {
    clock::parse(text).unwrap()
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
        handed: handed_at.map(|at| Handed {
            node: NODE.into(),
            at: at.into(),
        }),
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
    TeamNode::Silent(SILENT.into())
}

fn answers() -> TeamNode {
    TeamNode::Answers(NODE.into())
}

fn guest() -> Caller {
    Caller::Guest(Guest::new("carol@example.com", id("acme"), id("carol")))
}

fn said(part: SilentPart, since: &str) -> Option<WaitsOn> {
    let since = Timestamp::parse(since).unwrap();
    Some(WaitsOn { part, since })
}

#[test]
fn a_message_waits_for_the_agent_since_the_teams_node_took_it() {
    let found = of_message(&answers(), &message(Some(HANDED)), at(NOW));
    assert_eq!(found, said(SilentPart::Agent, HANDED));
}

#[test]
fn a_message_that_another_node_took_before_the_team_moved_says_nothing() {
    let moved = TeamNode::Answers("https://new.example".into());
    assert_eq!(of_message(&moved, &message(Some(HANDED)), at(NOW)), None);
}

#[test]
fn a_message_with_no_time_of_its_handing_says_nothing_and_no_other_time_stands_in() {
    for handed_at in [None, Some("yesterday")] {
        let found = of_message(&answers(), &message(handed_at), at(NOW));
        assert_eq!(found, None, "{handed_at:?}");
    }
}

#[test]
fn a_silent_node_comes_before_the_agent_also_for_a_message_it_had_taken() {
    for handed_at in [None, Some(HANDED)] {
        let found = of_message(&silent(), &message(handed_at), at(NOW));
        assert_eq!(found, said(SilentPart::TeamNode, SILENT), "{handed_at:?}");
    }
}

#[test]
fn a_node_of_which_nothing_is_known_names_no_part() {
    let unknown = TeamNode::Unknown;
    assert_eq!(of_message(&unknown, &message(Some(HANDED)), at(NOW)), None);
}

#[test]
fn a_message_to_a_team_here_waits_for_the_agent_since_this_node_took_it() {
    let found = of_message(&TeamNode::Here, &message(None), at(NOW));
    assert_eq!(found, said(SilentPart::Agent, TAKEN));
}

#[test]
fn a_time_that_is_still_to_come_is_not_told() {
    let now = at("2026-11-24T10:59:59Z");
    assert_eq!(of_message(&silent(), &message(None), now), None);
    assert_eq!(of_message(&TeamNode::Here, &message(None), now), None);
    assert_eq!(
        of_decision(&silent(), &decision(1), &Caller::Owner, now),
        None
    );
    let same = of_message(&silent(), &message(None), at(SILENT));
    assert_eq!(same, said(SilentPart::TeamNode, SILENT));
}

#[test]
fn a_decision_waits_for_no_other_part_than_a_silent_node() {
    for node in [TeamNode::Here, answers(), TeamNode::Unknown] {
        for caller in [Caller::Owner, guest()] {
            assert_eq!(
                of_decision(&node, &decision(3), &caller, at(NOW)),
                None,
                "{node:?}"
            );
        }
    }
}

#[test]
fn the_owner_is_told_since_when_the_node_is_silent_also_before_the_first_try() {
    for attempts in [0, 1] {
        let found = of_decision(&silent(), &decision(attempts), &Caller::Owner, at(NOW));
        assert_eq!(found, said(SilentPart::TeamNode, SILENT));
    }
}

fn read_of(node: &str, silent_since: Option<&str>) -> Replica {
    Replica {
        tried_at: TAKEN.into(),
        failures: silent_since.map_or(0, |_| 1),
        last_read: Some(LastRead {
            node: node.into(),
            silent_since: silent_since.map(str::to_owned),
        }),
        ..Replica::default()
    }
}

#[test]
fn a_node_is_silent_only_while_it_is_the_teams_and_gave_no_newer_answer() {
    let before = at(SILENT);
    let gone = read_of(NODE, Some(SILENT));
    assert_eq!(of_replica(&gone, NODE, before), silent());
    for newer in [TAKEN, HANDED] {
        assert_eq!(of_replica(&gone, NODE, at(newer)), TeamNode::Unknown);
    }
    for of_old_node in [gone, read_of(NODE, None)] {
        let found = of_replica(&of_old_node, "https://new.example", before);
        assert_eq!(found, TeamNode::Unknown);
    }
    assert_eq!(of_replica(&read_of(NODE, None), NODE, before), answers());
}

#[test]
fn an_error_for_an_answer_and_a_replica_of_an_older_release_are_no_silence() {
    let refused = Replica {
        failures: 1,
        ..read_of(NODE, None)
    };
    let older = Replica {
        failures: 3,
        failing_since: Some(SILENT.into()),
        error_code: Some(agency_proto::reason::ReasonCode::CouldNotReach),
        last_read: None,
        ..read_of(NODE, None)
    };
    for replica in [refused, older] {
        assert_eq!(of_replica(&replica, NODE, at(SILENT)), TeamNode::Unknown);
    }
}

#[test]
fn any_answer_is_heard_and_before_the_start_nothing_is_known() {
    let heard = Heard::new(at(SILENT));
    let none: [PeerError; 2] = [
        PeerError::Unreachable("no answer".into()),
        PeerError::NotConnected("no address".into()),
    ];
    for error in none {
        heard.note::<()>(NODE, &Err(error), at(HANDED));
        assert_eq!(heard.last(NODE), at(SILENT));
    }
    let message = String::new();
    let refusal = PeerError::Status {
        status: 500,
        message,
    };
    let answers = [Ok(()), Err(refusal), Err(PeerError::Unread("torn".into()))];
    for answer in answers {
        let heard = Heard::new(at(SILENT));
        heard.note(NODE, &answer, at(HANDED));
        assert_eq!(heard.last(NODE), at(HANDED), "{answer:?}");
        assert_eq!(heard.last("https://new.example"), at(SILENT));
    }
}

const SIGNS: [Sign; 3] = [Sign::Answered, Sign::Silent, Sign::Nothing];

proptest! {
    /// The silence a replica tells of begins with the first of the reads in a row, of the one node, that got no answer.
    /// After a read that this node could not make nothing is told until the node answers again.
    #[test]
    fn a_silence_begins_with_the_first_read_in_a_row_that_got_no_answer(
        reads in proptest::collection::vec((0usize..3, any::<bool>()), 1..12),
    ) {
        let origin = |is_new| if is_new { "https://new.example" } else { NODE };
        let time = |read: usize| clock::format(at(SILENT) + clock::Duration::seconds(read as i64));
        let mut replica = Replica::default();
        for (number, (sign, is_new)) in reads.iter().enumerate() {
            let last_read = replica.next_last_read(origin(*is_new), SIGNS[*sign], &time(number));
            let failures = if *sign == 0 { 0 } else { replica.failures + 1 };
            replica = Replica { last_read, failures, ..replica };
        }
        let node = reads.last().unwrap().1;
        let in_a_row = reads.iter().rev().take_while(|read| **read == (1, node)).count();
        let first = reads.len() - in_a_row;
        let is_known = reads.iter().rev().take_while(|read| read.0 != 0).all(|read| read.0 == 1);
        let told = replica.last_read.and_then(|last| last.silent_since);
        prop_assert_eq!(told, (in_a_row > 0 && is_known).then(|| time(first)));
    }

    /// Whenever the node fell silent, a guest is told only when this node queued their decision, and nothing untried.
    #[test]
    fn a_guest_is_never_told_when_a_node_fell_silent(ago in 0i64..100_000, attempts in 0u32..3) {
        let begun = clock::format(at(NOW) - clock::Duration::seconds(ago));
        let node = TeamNode::Silent(begun.clone());
        let owners = of_decision(&node, &decision(attempts), &Caller::Owner, at(NOW));
        prop_assert_eq!(owners, said(SilentPart::TeamNode, &begun));
        let guests = of_decision(&node, &decision(attempts), &guest(), at(NOW));
        let expected = (attempts > 0).then(|| said(SilentPart::TeamNode, TAKEN)).flatten();
        prop_assert_eq!(guests, expected);
    }
}
