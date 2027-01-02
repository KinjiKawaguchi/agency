use super::*;
use agency_proto::{EnvelopeId, Timestamp};

const NOW: &str = "2026-11-29T12:00:00Z";

fn now() -> OffsetDateTime {
    clock::parse(NOW).unwrap()
}

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn mid(n: u8) -> EnvelopeId {
    EnvelopeId::from_bytes([n; 16])
}

fn ago(minutes: i64) -> String {
    clock::format(now() - Duration::minutes(minutes))
}

fn message(
    member: &str,
    to: &str,
    n: u8,
    state: MessageState,
    minutes_ago: i64,
) -> ConversationRecord {
    ConversationRecord {
        member: id(member),
        participant: to.into(),
        at: ago(minutes_ago),
        taken_at: ago(minutes_ago),
        entry: RecordEntry::Message {
            id: mid(n),
            text: "What I wrote".into(),
            state,
            reason: None,
            is_unconfirmed: false,
        },
        seq: u64::from(n),
        handed: None,
    }
}

fn entry(kind: ConversationEntryKind, member: &str, to: &str) -> ConversationEntry {
    ConversationEntry {
        id: format!("e-{}", member.len() + to.len()),
        at: Timestamp::parse(NOW).unwrap(),
        kind,
        member: id(member),
        participant: to.into(),
        message: None,
        in_reply_to: vec![],
        text: None,
        refused_because: None,
    }
}

fn delivered(n: u8, member: &str, to: &str) -> ConversationEntry {
    ConversationEntry {
        message: Some(mid(n)),
        ..entry(ConversationEntryKind::Delivered, member, to)
    }
}

fn reply(name: &str, answers: &[u8], member: &str, to: &str) -> ConversationEntry {
    ConversationEntry {
        id: name.into(),
        in_reply_to: answers.iter().map(|n| mid(*n)).collect(),
        text: Some("On it".into()),
        ..entry(ConversationEntryKind::Reply, member, to)
    }
}

fn state_of(records: &[ConversationRecord], n: u8) -> MessageState {
    records
        .iter()
        .find_map(|record| match &record.entry {
            RecordEntry::Message { id, state, .. } if id == &mid(n) => Some(*state),
            _ => None,
        })
        .unwrap()
}

#[test]
fn a_delivery_moves_the_message_it_names_and_is_numbered_anew() {
    let records = vec![message("owner", "lead", 1, MessageState::Queued, 5)];
    let merged = merge_runtime(records, &[delivered(1, "owner", "lead")], now());
    assert_eq!((merged.kept, merged.dropped), (1, 0));
    assert_eq!(state_of(&merged.records, 1), MessageState::Delivered);
    assert_eq!(
        merged.records[0].seq, 0,
        "a change is numbered when it is stored"
    );
    let again = merge_runtime(merged.records, &[delivered(1, "owner", "lead")], now());
    assert_eq!(
        (again.kept, again.dropped),
        (0, 0),
        "said again, nothing changes"
    );
}

#[test]
fn a_delivery_of_another_members_or_agents_or_unknown_message_is_dropped() {
    let records = vec![message("owner", "lead", 1, MessageState::Queued, 5)];
    for wrong in [
        delivered(1, "bob", "lead"),
        delivered(1, "owner", "swe-1"),
        delivered(2, "owner", "lead"),
    ] {
        let merged = merge_runtime(records.clone(), &[wrong], now());
        assert_eq!((merged.kept, merged.dropped), (0, 1));
        assert_eq!(state_of(&merged.records, 1), MessageState::Queued);
    }
    let refused = vec![message("owner", "lead", 1, MessageState::Refused, 5)];
    assert_eq!(
        merge_runtime(refused, &[delivered(1, "owner", "lead")], now()).dropped,
        1,
        "a refused message is never delivered"
    );
}

#[test]
fn a_reply_is_kept_once_when_every_message_it_answers_was_handed_to_that_agent_from_that_member() {
    let records = vec![
        message("owner", "lead", 1, MessageState::Delivered, 5),
        message("owner", "lead", 2, MessageState::Queued, 4),
    ];
    let merged = merge_runtime(records, &[reply("r-1", &[1, 2], "owner", "lead")], now());
    assert_eq!((merged.kept, merged.dropped), (1, 0));
    assert!(
        matches!(&merged.records[2].entry, RecordEntry::Reply { id, text, .. } if id == "r-1" && text == "On it")
    );
    let again = merge_runtime(
        merged.records,
        &[reply("r-1", &[1, 2], "owner", "lead")],
        now(),
    );
    assert_eq!((again.kept, again.dropped, again.records.len()), (0, 0, 3));
}

#[test]
fn a_reply_to_a_message_the_member_did_not_send_that_agent_is_dropped() {
    let records = vec![
        message("owner", "lead", 1, MessageState::Delivered, 5),
        message("bob", "lead", 2, MessageState::Delivered, 5),
        message("owner", "swe-1", 3, MessageState::Delivered, 5),
        message("owner", "lead", 4, MessageState::Refused, 5),
        message("owner", "lead", 5, MessageState::Delivered, 8 * 24 * 60),
    ];
    for answers in [&[1, 2][..], &[3], &[4], &[5], &[9], &[]] {
        let merged = merge_runtime(
            records.clone(),
            &[reply("r-1", answers, "owner", "lead")],
            now(),
        );
        assert_eq!((merged.kept, merged.dropped), (0, 1), "{answers:?}");
    }
    let merged = merge_runtime(records, &[reply("r-1", &[1], "bob", "lead")], now());
    assert_eq!(merged.dropped, 1, "owner's message, answered to bob");
}

/// Messages that this node ended by itself, each in `state`.
fn ended_by_us(ids: &[u8], state: MessageState) -> Vec<ConversationRecord> {
    ids.iter().fold(vec![], |kept, n| {
        let one = message("owner", "lead", *n, MessageState::Queued, 90);
        crate::conversations::ended_here([kept, vec![one]].concat(), &mid(*n), state, None)
    })
}

#[test]
fn a_reply_to_messages_this_node_had_ended_shows_that_they_arrived() {
    for state in [MessageState::Expired, MessageState::Refused] {
        let kept = ended_by_us(&[1, 2, 3], state);
        let merged = merge_runtime(kept, &[reply("r-1", &[1, 2], "owner", "lead")], now());
        assert_eq!((merged.kept, merged.replies, merged.dropped), (1, 1, 0));
        let states = [1, 2, 3].map(|n| state_of(&merged.records, n));
        assert_eq!(
            states,
            [MessageState::Delivered, MessageState::Delivered, state]
        );
    }
}

#[test]
fn a_reply_to_a_message_the_teams_side_ended_is_dropped() {
    let told = ConversationEntry {
        message: Some(mid(1)),
        ..entry(ConversationEntryKind::Expired, "owner", "lead")
    };
    let kept = ended_by_us(&[1], MessageState::Expired);
    let said = [told, reply("r-1", &[1], "owner", "lead")];
    let merged = merge_runtime(kept, &said, now());
    assert_eq!((merged.kept, merged.dropped), (1, 1));
    assert_eq!(state_of(&merged.records, 1), MessageState::Expired);
}

/// A feed's `refused` that gives no reason word the node knows says less than the sentence this node has; one that does
/// says more. Either way the end is the team's side's from then on.
#[test]
fn a_refusal_without_a_reason_keeps_the_reason_this_node_has() {
    use crate::conversations::refusal::{NO_AGENT, RUNTIME_REFUSED};
    let custody = format!("{RUNTIME_REFUSED}: custody");
    for (ended, word, kept_reason) in [
        (MessageState::Refused, None, NO_AGENT),
        (MessageState::Refused, Some("in my words"), NO_AGENT),
        (MessageState::Refused, Some("custody"), custody.as_str()),
        (MessageState::Expired, None, RUNTIME_REFUSED),
    ] {
        let waits = vec![message("owner", "lead", 1, MessageState::Queued, 5)];
        let own = (ended == MessageState::Refused).then(|| NO_AGENT.to_owned());
        let records = crate::conversations::ended_here(waits, &mid(1), ended, own);
        let told = ConversationEntry {
            message: Some(mid(1)),
            refused_because: word.map(str::to_owned),
            ..entry(ConversationEntryKind::Refused, "owner", "lead")
        };
        let merged = merge_runtime(records, &[told], now());
        assert_eq!((merged.kept, merged.dropped), (1, 0), "{ended:?} {word:?}");
        let RecordEntry::Message {
            state,
            reason,
            is_unconfirmed,
            ..
        } = &merged.records[0].entry
        else {
            panic!("a message");
        };
        assert_eq!(*state, MessageState::Refused);
        assert_eq!(reason.as_deref(), Some(kept_reason), "{ended:?} {word:?}");
        assert!(!is_unconfirmed);
    }
}

#[test]
fn a_reply_leaves_a_message_that_waits_as_it_is() {
    let kept = vec![message("owner", "lead", 1, MessageState::Queued, 5)];
    let merged = merge_runtime(kept, &[reply("r-1", &[1], "owner", "lead")], now());
    assert_eq!(state_of(&merged.records, 1), MessageState::Queued);
}

#[test]
fn an_agent_gives_one_member_at_most_sixty_replies_an_hour() {
    let records = vec![message("owner", "lead", 1, MessageState::Delivered, 5)];
    let replies: Vec<_> = (0..61)
        .map(|n| reply(&format!("r-{n}"), &[1], "owner", "lead"))
        .collect();
    let merged = merge_runtime(records, &replies, now());
    assert_eq!((merged.kept, merged.dropped), (REPLIES_PER_HOUR, 1));
}

#[test]
fn a_held_reply_is_kept_without_text_and_an_unknown_kind_is_dropped() {
    let records = vec![message("owner", "lead", 1, MessageState::Delivered, 5)];
    let held = ConversationEntry {
        id: "h-1".into(),
        in_reply_to: vec![mid(1)],
        ..entry(ConversationEntryKind::Held, "owner", "lead")
    };
    let unknown = entry(ConversationEntryKind::Unknown, "owner", "lead");
    let merged = merge_runtime(records, &[held, unknown], now());
    assert_eq!((merged.kept, merged.dropped), (1, 1));
    assert!(matches!(&merged.records[1].entry, RecordEntry::Held { id, .. } if id == "h-1"));
}

#[test]
fn a_held_reply_leaves_the_team_waiting_for_the_answer_written_again() {
    let mut records = vec![message("owner", "lead", 1, MessageState::Delivered, 5)];
    for n in 1..=agency_proto::agent_tools::limits::HELD_ANSWERS {
        assert_eq!(cadence(&records, now()), Cadence::Waiting, "{n} held");
        let held = ConversationEntry {
            id: format!("h-{n}"),
            in_reply_to: vec![mid(1)],
            ..entry(ConversationEntryKind::Held, "owner", "lead")
        };
        records = merge_runtime(records, &[held], now()).records;
    }
    assert_eq!(
        cadence(&records, now()),
        Cadence::Recent,
        "a message that takes no more answers is waited for no longer"
    );
}

#[test]
fn a_team_waits_for_a_reply_for_thirty_minutes_then_is_read_every_minute_for_a_week() {
    let waiting = vec![message("owner", "lead", 1, MessageState::Delivered, 29)];
    assert_eq!(cadence(&waiting, now()), Cadence::Waiting);
    let answered = merge_runtime(
        waiting.clone(),
        &[reply("r-1", &[1], "owner", "lead")],
        now(),
    )
    .records;
    assert_eq!(cadence(&answered, now()), Cadence::Recent);
    assert_eq!(
        cadence(
            &[message("owner", "lead", 1, MessageState::Delivered, 31)],
            now()
        ),
        Cadence::Recent
    );
    assert_eq!(
        cadence(
            &[message("owner", "lead", 1, MessageState::Refused, 5)],
            now()
        ),
        Cadence::Recent
    );
    assert_eq!(
        cadence(
            &[message(
                "owner",
                "lead",
                1,
                MessageState::Delivered,
                8 * 24 * 60
            )],
            now()
        ),
        Cadence::Quiet
    );
    assert_eq!(cadence(&[], now()), Cadence::Quiet);
}

#[test]
fn reads_keep_two_seconds_apart_and_back_off_after_failures() {
    assert_eq!(due_wait(Cadence::Waiting, None, 0), Some(MAX_WAIT_SECONDS));
    assert_eq!(due_wait(Cadence::Waiting, Some(1), 0), None, "the floor");
    assert_eq!(
        due_wait(Cadence::Waiting, Some(2), 0),
        Some(MAX_WAIT_SECONDS)
    );
    assert_eq!(
        due_wait(Cadence::Waiting, Some(4), 2),
        None,
        "5 s after the second failure"
    );
    assert_eq!(due_wait(Cadence::Waiting, Some(29), 9), None);
    assert_eq!(
        due_wait(Cadence::Waiting, Some(30), 9),
        Some(MAX_WAIT_SECONDS)
    );
    assert_eq!(due_wait(Cadence::Recent, None, 0), Some(0));
    assert_eq!(due_wait(Cadence::Recent, Some(59), 0), None);
    assert_eq!(due_wait(Cadence::Recent, Some(60), 0), Some(0));
    assert_eq!(due_wait(Cadence::Quiet, None, 0), None);
}

/// The lifecycle of a message under any feed (agency#2762). Proved over feeds of up to 12 entries about 3 messages, each
/// delivered, expired or refused, with any reason text: a message leaves `queued` at most once, to the state of the first
/// entry about it, and never moves again; a refused one keeps only the node's words, a protocol word at most. One that this
/// node ended by itself before the feed came moves in the same way, and stays so while no entry is about it. Assumed: the
/// feed passed `ConversationFeed::check` (its shape is not what is proved here) and each entry names the member and the
/// agent the message was handed to (`handed`, tested above).
mod lifecycle {
    use super::*;
    use proptest::prelude::*;

    fn state_entry() -> impl Strategy<Value = (u8, ConversationEntryKind, Option<String>)> {
        (
            1u8..=3,
            prop_oneof![
                Just(ConversationEntryKind::Delivered),
                Just(ConversationEntryKind::Expired),
                Just(ConversationEntryKind::Refused),
            ],
            prop::option::of(prop_oneof![
                Just("custody".to_owned()),
                Just("signature".to_owned()),
                "[a-z ]{1,40}",
            ]),
        )
    }

    fn state_of_kind(kind: ConversationEntryKind) -> MessageState {
        match kind {
            ConversationEntryKind::Delivered => MessageState::Delivered,
            ConversationEntryKind::Expired => MessageState::Expired,
            _ => MessageState::Refused,
        }
    }

    proptest! {
        #[test]
        fn a_message_leaves_waiting_once_to_the_first_state_said_of_it(
            said in prop::collection::vec(state_entry(), 0..=12),
            ended in prop::array::uniform3(prop::option::of(prop_oneof![Just(MessageState::Expired), Just(MessageState::Refused)])),
        ) {
            let before = |n: u8| ended[usize::from(n) - 1].unwrap_or(MessageState::Queued);
            let records: Vec<_> = (1..=3)
                .flat_map(|n| match ended[usize::from(n) - 1] {
                    Some(state) => ended_by_us(&[n], state),
                    None => vec![message("owner", "lead", n, MessageState::Queued, 5)],
                })
                .collect();
            let entries: Vec<_> = said
                .iter()
                .enumerate()
                .map(|(at, (n, kind, because))| ConversationEntry {
                    id: format!("e-{at}"),
                    message: Some(mid(*n)),
                    refused_because: (*kind == ConversationEntryKind::Refused).then(|| because.clone()).flatten(),
                    ..entry(*kind, "owner", "lead")
                })
                .collect();
            // One page at a time, as the node reads them, and all at once: the end is the same.
            let paged = entries.iter().fold(records.clone(), |kept, one| merge_runtime(kept, std::slice::from_ref(one), now()).records);
            let whole = merge_runtime(records, &entries, now()).records;
            for kept in [&paged, &whole] {
                for n in 1..=3u8 {
                    let first = said.iter().find(|(m, ..)| *m == n);
                    let expected = first.map_or(before(n), |(_, kind, _)| state_of_kind(*kind));
                    prop_assert_eq!(state_of(kept, n), expected, "message {}", n);
                    let reason = kept.iter().find_map(|record| match &record.entry {
                        RecordEntry::Message { id, reason, .. } if id == &mid(n) => Some(reason.clone()),
                        _ => None,
                    }).flatten();
                    let words = first.filter(|(_, kind, _)| *kind == ConversationEntryKind::Refused).map(|(_, _, because)| {
                        crate::conversations::refusal::runtime_refused(because.as_deref())
                    });
                    prop_assert_eq!(&reason, &words, "message {}", n);
                    if let Some(reason) = &reason {
                        let word = reason.strip_prefix("the team's runtime refused the message").unwrap_or("?");
                        prop_assert!(word.is_empty() || crate::conversations::refusal::RUNTIME_REASONS.iter().any(|known| word == format!(": {known}")), "{}", reason);
                    }
                }
            }
        }
    }
}
