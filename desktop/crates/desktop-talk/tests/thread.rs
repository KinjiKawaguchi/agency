mod support;

use desktop_client::talk::{AgentState, MessageState};
use desktop_talk::{
    AWAITING_INTERVAL, MessageLine, QUIET_INTERVAL, SHOWN_AT_FIRST, message_line,
    message_line_words, newest_entry_id, read_interval, shown,
};
use desktop_words::Words;
use support::{conversation, held, message, reply};

const SENT: &str = "2026-12-07T09:00:00Z";
const HOUR: i64 = 60 * 60 * 1000;
/// 2026-12-07T09:00:00Z, in milliseconds since the Unix epoch.
const SENT_MS: i64 = 1_796_634_000_000;

fn entries(count: usize) -> Vec<desktop_client::talk::Entry> {
    (0..count)
        .map(|index| reply(&format!("e-{index}"), SENT, &[]))
        .collect()
}

#[test]
fn the_newest_entries_show_at_first_and_all_of_them_once_asked() {
    assert_eq!(SHOWN_AT_FIRST, 8);
    for (count, hidden) in [(0, 0), (1, 0), (8, 0), (9, 1), (30, 22)] {
        let all = entries(count);
        let first = shown(&all, false);
        assert_eq!(first.hidden, hidden, "{count} entries");
        assert_eq!(first.entries.len(), count - hidden, "{count} entries");
        assert_eq!(
            first.entries.last(),
            all.last(),
            "{count} entries: the newest is shown"
        );
        let whole = shown(&all, true);
        assert_eq!(
            (whole.hidden, whole.entries.len()),
            (0, count),
            "{count} entries"
        );
    }
    let all = entries(10);
    assert_eq!(
        shown(&all, false).entries[0].id(),
        "e-2",
        "the earliest ones are left out"
    );
}

#[test]
fn the_mark_is_for_the_newest_entry_of_the_conversation_that_was_drawn() {
    let drawn = conversation(None, entries(3));
    assert_eq!(newest_entry_id(&drawn), Some("e-2"));
    let mut later = drawn.clone();
    later.entries.push(reply("e-3", SENT, &[]));
    assert_eq!(
        newest_entry_id(&drawn),
        Some("e-2"),
        "a later read does not change what was drawn"
    );
    assert_eq!(newest_entry_id(&later), Some("e-3"));
    assert_eq!(newest_entry_id(&conversation(None, vec![])), None);
}

#[test]
fn a_reply_is_awaited_soon_and_a_quiet_conversation_is_asked_less_often() {
    assert_eq!(AWAITING_INTERVAL.as_secs(), 3);
    assert_eq!(QUIET_INTERVAL.as_secs(), 15);
    assert_eq!(read_interval(Some(true)), AWAITING_INTERVAL);
    assert_eq!(read_interval(Some(false)), QUIET_INTERVAL);
    assert_eq!(read_interval(None), QUIET_INTERVAL);
}

#[test]
fn a_message_the_node_holds_says_where_it_is_and_a_delivered_one_says_nothing_at_first() {
    let queued = message("m-1", SENT, MessageState::Queued);
    let line = |state, entry: &_| message_line(&conversation(state, vec![]), entry, SENT_MS);
    assert_eq!(line(None, &queued), Some(MessageLine::Queued));
    assert_eq!(
        line(Some(AgentState::Working), &queued),
        Some(MessageLine::Queued)
    );
    assert_eq!(
        line(Some(AgentState::Away), &queued),
        Some(MessageLine::QueuedAway)
    );
    let unknown = message("m-1", SENT, MessageState::Unknown);
    assert_eq!(line(None, &unknown), Some(MessageLine::Unknown));
    for state in [
        MessageState::Delivered,
        MessageState::Expired,
        MessageState::Refused,
    ] {
        assert_eq!(line(None, &message("m-1", SENT, state)), None, "{state:?}");
    }
    assert_eq!(
        line(None, &reply("r-1", SENT, &[])),
        None,
        "only a message has a line"
    );
}

#[test]
fn a_delivered_message_that_waited_a_day_without_a_reply_says_so() {
    let delivered = message("m-1", SENT, MessageState::Delivered);
    let unanswered = conversation(None, vec![delivered.clone()]);
    let after = |hours: i64| message_line(&unanswered, &delivered, SENT_MS + hours * HOUR);
    assert_eq!(after(23), None);
    assert_eq!(after(24), None, "exactly a day is not yet more than a day");
    assert_eq!(after(25), Some(MessageLine::NoReplyYet));
    for answer in [reply("r-1", SENT, &["m-1"]), held("h-1", SENT, &["m-1"])] {
        let answered = conversation(None, vec![delivered.clone(), answer]);
        assert_eq!(
            message_line(&answered, &delivered, SENT_MS + 48 * HOUR),
            None
        );
    }
    let other = conversation(None, vec![delivered.clone(), reply("r-1", SENT, &["m-2"])]);
    assert_eq!(
        message_line(&other, &delivered, SENT_MS + 48 * HOUR),
        Some(MessageLine::NoReplyYet),
        "a reply to another message does not answer this one"
    );
    let no_time = message("m-1", "yesterday", MessageState::Delivered);
    assert_eq!(
        message_line(
            &conversation(None, vec![no_time.clone()]),
            &no_time,
            SENT_MS + 48 * HOUR
        ),
        None,
        "a time the node did not give in its one form is not guessed"
    );
}

#[test]
fn each_line_has_its_sentence_in_both_languages_and_names_the_agent() {
    for words in [Words::English, Words::Japanese] {
        let says = |line| message_line_words(line, "Lead", words);
        assert!(says(MessageLine::Queued).contains("Lead"));
        assert!(says(MessageLine::QueuedAway).contains("Lead"));
        assert_ne!(says(MessageLine::Queued), says(MessageLine::QueuedAway));
        assert_eq!(says(MessageLine::Unknown), words.talk_message_unknown());
        assert_eq!(says(MessageLine::NoReplyYet), words.talk_no_reply_yet());
    }
}
