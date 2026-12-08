use desktop_client::talk::{AgentState, Conversation, Entry, MessageState};
use desktop_inbox::utc_millis;
use desktop_words::Words;
use std::time::Duration;

/// How many of the newest entries show before the person asks for the earlier ones.
pub const SHOWN_AT_FIRST: usize = 8;

/// How soon a conversation is asked for again while a reply is awaited, and how often when nothing is.
pub const AWAITING_INTERVAL: Duration = Duration::from_secs(3);
pub const QUIET_INTERVAL: Duration = Duration::from_secs(15);

/// After this long a delivered message with no reply says so, in words and never as a failure.
const NO_REPLY_AFTER_MS: i64 = 24 * 60 * 60 * 1000;

/// The entries drawn, oldest first, and how many earlier ones are left out.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Shown<'a> {
    pub hidden: usize,
    pub entries: &'a [Entry],
}

/// The newest `SHOWN_AT_FIRST` entries, or all of them once the person asked.
pub fn shown(entries: &[Entry], is_all_shown: bool) -> Shown<'_> {
    let hidden = if is_all_shown {
        0
    } else {
        entries.len().saturating_sub(SHOWN_AT_FIRST)
    };
    Shown {
        hidden,
        entries: &entries[hidden..],
    }
}

/// The entry a read mark is sent for: the newest of the conversation that is drawn, taken from that very value, never
/// from the list's last line and never from a later read (the node's mark only moves forward, so an entry the person
/// has not seen cannot be taken back).
pub fn newest_entry_id(conversation: &Conversation) -> Option<&str> {
    conversation.entries.last().map(Entry::id)
}

/// How soon the conversation is asked for again: soon while a reply is awaited, and less often when quiet. Until the
/// first read there is no answer, and it is quiet.
pub fn read_interval(is_awaiting_reply: Option<bool>) -> Duration {
    if is_awaiting_reply == Some(true) {
        AWAITING_INTERVAL
    } else {
        QUIET_INTERVAL
    }
}

/// What the line under a message of the person's says.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MessageLine {
    /// The node holds it and the agent's session does not have it yet.
    Queued,
    /// The same, for an agent whose runtime says it is away.
    QueuedAway,
    /// A state of a later release.
    Unknown,
    /// Delivered a day ago or more, and no reply names it.
    NoReplyYet,
}

/// The line under `message`, or nothing: a delivered message shows as written, as every message does at once. A message
/// that did not arrive (expired or refused) has its own line, not this one. `now` is milliseconds since the Unix epoch.
pub fn message_line(conversation: &Conversation, message: &Entry, now: i64) -> Option<MessageLine> {
    let Entry::Message { id, at, state, .. } = message else {
        return None;
    };
    match state {
        MessageState::Queued if conversation.state == Some(AgentState::Away) => {
            Some(MessageLine::QueuedAway)
        }
        MessageState::Queued => Some(MessageLine::Queued),
        MessageState::Unknown => Some(MessageLine::Unknown),
        MessageState::Expired | MessageState::Refused => None,
        MessageState::Delivered => {
            let is_answered = conversation.entries.iter().any(|entry| match entry {
                Entry::Reply { in_reply_to, .. } | Entry::Held { in_reply_to, .. } => {
                    in_reply_to.contains(id)
                }
                Entry::Message { .. } => false,
            });
            let has_waited_a_day = utc_millis(at).is_some_and(|at| now - at > NO_REPLY_AFTER_MS);
            (!is_answered && has_waited_a_day).then_some(MessageLine::NoReplyYet)
        }
    }
}

/// The sentence for a message line; `label` names the agent.
pub fn message_line_words(line: MessageLine, label: &str, words: Words) -> String {
    match line {
        MessageLine::Queued => words.talk_queued(label),
        MessageLine::QueuedAway => words.talk_queued_away(label),
        MessageLine::Unknown => words.talk_message_unknown().to_owned(),
        MessageLine::NoReplyYet => words.talk_no_reply_yet().to_owned(),
    }
}
