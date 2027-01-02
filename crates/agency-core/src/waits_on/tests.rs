use super::heard::Try;
use super::*;
use crate::conversations::{Handed, MessageState, RecordEntry};
use crate::guests::Guest;
use crate::outbox::ParcelBody;
use crate::ports::{PeerError, Sign};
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
            is_unconfirmed: false,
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
fn a_time_that_is_still_to_come_is_not_told() {
    let now = at("2026-11-24T10:59:59Z");
    assert_eq!(of_message(&silent(), &message(None), now), None);
    assert_eq!(of_message(&answers(), &message(Some(HANDED)), now), None);
    assert_eq!(
        of_decision(&silent(), &decision(1), &Caller::Owner, now),
        None
    );
    let same = of_message(&silent(), &message(None), at(SILENT));
    assert_eq!(same, said(SilentPart::TeamNode, SILENT));
}

#[test]
fn a_decision_waits_for_no_other_part_than_a_silent_node() {
    for node in [answers(), TeamNode::Unknown] {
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

/// A call at second `asked_at`, which ended at `ended_at`.
fn note(heard: &Heard, sign: Sign, is_from_the_node_alone: bool, asked_at: i64, ended_at: i64) {
    let asked_at = second(asked_at);
    let tried = Try {
        asked_at,
        is_from_the_node_alone,
    };
    heard.note(NODE, tried, sign, second(ended_at));
}

fn second(number: i64) -> OffsetDateTime {
    at(SILENT) + clock::Duration::seconds(number)
}

#[test]
fn calls_that_wait_for_a_runtime_never_show_a_silence_and_still_give_its_beginning() {
    let heard = Heard::default();
    for number in 0..5 {
        note(&heard, Sign::Silent, false, number * 10, number * 10 + 8);
        assert_eq!(heard.silent_since(NODE), None);
    }
    note(&heard, Sign::Silent, true, 60, 68);
    assert_eq!(heard.silent_since(NODE), None, "one try is a pause");
    note(&heard, Sign::Silent, true, 70, 78);
    assert_eq!(heard.silent_since(NODE), Some(second(0)));
    assert_eq!(heard.silent_since("https://new.example"), None);
}

#[test]
fn two_tries_at_once_are_one_pause() {
    let heard = Heard::default();
    note(&heard, Sign::Silent, true, 0, 8);
    note(&heard, Sign::Silent, true, 1, 9);
    assert_eq!(heard.silent_since(NODE), None);
}

#[test]
fn a_try_that_was_overtaken_by_an_answer_says_nothing() {
    let heard = Heard::default();
    note(&heard, Sign::Answered, false, 4, 5);
    note(&heard, Sign::Silent, true, 0, 8);
    note(&heard, Sign::Silent, true, 10, 18);
    assert_eq!(heard.silent_since(NODE), None);
    note(&heard, Sign::Silent, true, 20, 28);
    assert_eq!(heard.silent_since(NODE), Some(second(10)));
}

#[test]
fn only_the_nodes_that_are_asked_for_are_remembered() {
    let heard = Heard::default();
    note(&heard, Sign::Silent, true, 0, 1);
    note(&heard, Sign::Silent, true, 2, 3);
    heard.keep_only([NODE.to_owned()].into_iter());
    assert_eq!(heard.silent_since(NODE), Some(second(0)));
    heard.keep_only(["https://new.example".to_owned()].into_iter());
    assert_eq!(heard.silent_since(NODE), None);
}

#[test]
fn what_a_failure_says_of_the_node() {
    let message = String::new();
    let signs = [
        (
            PeerError::Status {
                status: 500,
                message,
                code: None,
            },
            Sign::Answered,
        ),
        (PeerError::Unread("torn".into()), Sign::Answered),
        (PeerError::Unreachable("no answer".into()), Sign::Silent),
        (PeerError::Unopened("refused".into()), Sign::Silent),
        (PeerError::NotConnected("no address".into()), Sign::Nothing),
    ];
    for (failure, sign) in signs {
        assert_eq!(failure.sign(), sign, "{failure:?}");
    }
}

const SIGNS: [Sign; 3] = [Sign::Answered, Sign::Silent, Sign::Nothing];

proptest! {
    /// Of any calls one after the other, a node is silent when at least two that it answers alone got no answer since
    /// its last one, and then since the first call of any kind that got none since. One that was not made changes nothing.
    #[test]
    fn a_silence_is_every_try_since_the_last_answer(
        calls in proptest::collection::vec((0usize..3, any::<bool>()), 0..12),
    ) {
        let heard = Heard::default();
        for (number, (sign, is_alone)) in (0i64..).zip(&calls) {
            note(&heard, SIGNS[*sign], *is_alone, number * 10, number * 10 + 8);
        }
        let since_answer = calls.iter().rposition(|call| call.0 == 0).map_or(0, |last| last + 1);
        let silent: Vec<usize> = (since_answer..calls.len()).filter(|call| calls[*call].0 == 1).collect();
        let is_sure = silent.iter().filter(|call| calls[**call].1).count() >= 2;
        let expected = is_sure.then(|| second(silent[0] as i64 * 10));
        prop_assert_eq!(heard.silent_since(NODE), expected);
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
