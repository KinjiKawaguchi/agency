//! A member's message to an agent of a team (docs/protocol.md, "Messages to agents"). Signed with one of the
//! member's devices under its own kind line (`Kind::Message`), so that no decision's signature passes for a message
//! and no message's for a decision. The team's node checks it before the team's runtime is given its words.
use crate::clock;
use crate::ids::{EnvelopeId, Id};
use crate::org::is_hidden_char;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The most characters a message's text has, and a reply's in the runtime's feed (`conversation::ConversationEntry`).
pub const MAX_TEXT: usize = 4000;
/// How long after it was written a message is still taken: an instruction that arrives hours late can do the
/// opposite of what its writer means by then, so a message lives an hour, not an envelope's seven days.
pub const MAX_AGE_SECONDS: i64 = 60 * 60;
/// How far ahead of the node's clock a message's time may be (clock skew), as for an envelope.
pub const MAX_AHEAD_SECONDS: i64 = crate::envelope::MAX_AHEAD_SECONDS;
/// How long a node keeps the id of a message it took: after this long a copy is refused as expired before the id
/// is asked, so the id need not be kept.
pub const REPLAY_WINDOW_SECONDS: i64 = MAX_AGE_SECONDS + MAX_AHEAD_SECONDS;

/// A message's id: 16 random bytes as hex, made by the client, as an envelope's.
pub type MessageId = EnvelopeId;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct Message {
    pub id: MessageId,
    pub org: Id,
    pub team: Id,
    /// The agent's `talkWith`, as the team's runtime gave it in the view: never built from a name.
    pub to: String,
    pub text: String,
    /// The reply this message answers: a hint for the agent and the screen, which grants nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_reply_to: Option<String>,
    pub account: Id,
    pub at: String,
}

impl Message {
    /// Checks the shape (not the signature, the writer or the time's freshness). Called at each node's boundary.
    pub fn validate(&self) -> Result<(), String> {
        if !is_talk_with(&self.to) {
            return Err("malformed agent".into());
        }
        if !is_conversation_text(&self.text, MAX_TEXT) {
            return Err(format!(
                "a message is 1 to {MAX_TEXT} characters, with no control character but a line feed or a tab, \
                 and none that hides or reorders text"
            ));
        }
        if self
            .in_reply_to
            .as_deref()
            .is_some_and(|reply| !is_entry_id(reply))
        {
            return Err("malformed reply id".into());
        }
        // A protocol time: RFC 3339 in UTC, ending in `Z` (fractional seconds allowed), as the harness reads it too.
        crate::timestamp::Timestamp::parse(&self.at)
            .map(|_| ())
            .map_err(|_| "malformed time".into())
    }

    /// Whether it is older than it can be taken: more than an hour old. One that is too far ahead is not expired
    /// (it may become fresh), and a time that does not parse is not either.
    pub fn is_expired(&self, now: time::OffsetDateTime) -> bool {
        is_expired_at(&self.at, now)
    }

    /// Whether it may be taken now: at most an hour old, and at most 5 minutes ahead (clock skew).
    pub fn is_fresh(&self, now: time::OffsetDateTime) -> bool {
        is_fresh_at(&self.at, now)
    }

    /// When the runtime must have put it into the agent's session, or report that it did not: `at` and an hour.
    pub fn expires_at(&self) -> Option<time::OffsetDateTime> {
        expires_after(&self.at)
    }
}

/// Whether words written at `at` are older than they can be taken: more than an hour old. A time too far ahead is
/// not expired (it may become fresh), and one that does not parse is not either. A member's message and an agent
/// message (`agent_message`) live alike.
pub fn is_expired_at(at: &str, now: time::OffsetDateTime) -> bool {
    clock::parse(at).is_some_and(|at| (now - at).whole_seconds() > MAX_AGE_SECONDS)
}

/// Whether words written at `at` may be taken now: at most an hour old, and at most 5 minutes ahead (clock skew).
pub fn is_fresh_at(at: &str, now: time::OffsetDateTime) -> bool {
    clock::parse(at).is_some_and(|at| {
        let age = (now - at).whole_seconds();
        (-MAX_AHEAD_SECONDS..=MAX_AGE_SECONDS).contains(&age)
    })
}

/// When words written at `at` must be in the agent's session, or reported as not: `at` and an hour.
pub fn expires_after(at: &str) -> Option<time::OffsetDateTime> {
    clock::parse(at).map(|at| at + time::Duration::seconds(MAX_AGE_SECONDS))
}

/// Whether a message id recorded as taken at `recorded_at` may still be sent again at `now`, so that its id has to
/// be kept. A time that does not parse is kept: it is never wrongly forgotten.
pub fn is_still_replayable(recorded_at: &str, now: time::OffsetDateTime) -> bool {
    clock::parse(recorded_at).is_none_or(|at| (now - at).whole_seconds() <= REPLAY_WINDOW_SECONDS)
}

/// The text of a message or a reply: 1 to `max` characters, not only white space, with no control character but a
/// line feed or a tab (it goes into a terminal session, where an escape sequence acts), and none that hides or
/// reorders how a line reads (`is_hidden_char`). Such text is refused, never cleaned up.
pub fn is_conversation_text(text: &str, max: usize) -> bool {
    let count = text.chars().count();
    (1..=max).contains(&count)
        && !text.trim().is_empty()
        && text
            .chars()
            .all(|c| matches!(c, '\n' | '\t') || !(c.is_control() || is_hidden_char(c)))
}

/// A participant's `talkWith`, the target a message names: 1 to 120 bytes, a letter or a digit first, then letters,
/// digits, `_` and `-`. It is one segment of a client's URL path, so it holds no `#` (which ends a path) and no `.`
/// (so that it is never `.` or `..`, which a URL parser resolves, whatever a client encodes); the same value fits the
/// signed body and a push payload. A runtime whose participant's name does not fit gives another (`m-` and a hash of
/// it).
pub fn is_talk_with(raw: &str) -> bool {
    let mut bytes = raw.bytes();
    (1..=120).contains(&raw.len())
        && bytes
            .next()
            .is_some_and(|first| first.is_ascii_alphanumeric())
        && bytes.all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}

/// The id of an entry of a conversation (a reply): 1 to 64 characters of `a-z`, `0-9`, and `-`, as an activity
/// event's id.
pub fn is_entry_id(raw: &str) -> bool {
    (1..=64).contains(&raw.len())
        && raw
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(raw: &str) -> time::OffsetDateTime {
        clock::parse(raw).unwrap()
    }

    fn message(text: &str) -> Message {
        Message {
            id: EnvelopeId::from_bytes([1; 16]),
            org: Id::parse("acme").unwrap(),
            team: Id::parse("app").unwrap(),
            to: "lead".into(),
            text: text.into(),
            in_reply_to: None,
            account: Id::parse("alice").unwrap(),
            at: "2026-11-29T12:00:00Z".into(),
        }
    }

    #[test]
    fn a_plain_message_with_lines_and_tabs_is_taken() {
        assert_eq!(
            message("Where are we?\n\tThe sign-in page.").validate(),
            Ok(())
        );
        assert_eq!(message(&"あ".repeat(MAX_TEXT)).validate(), Ok(()));
    }

    #[test]
    fn an_empty_or_blank_or_long_text_is_refused() {
        assert!(message("").validate().is_err());
        assert!(message(" \n\t").validate().is_err());
        assert!(message(&"a".repeat(MAX_TEXT + 1)).validate().is_err());
    }

    #[test]
    fn a_control_character_is_refused_whatever_its_range() {
        for c in ['\u{1b}', '\r', '\u{0}', '\u{7f}', '\u{9b}'] {
            assert!(message(&format!("a{c}b")).validate().is_err(), "{:?}", c);
        }
    }

    #[test]
    fn a_character_that_hides_or_reorders_text_is_refused() {
        for c in ['\u{202e}', '\u{200b}', '\u{2028}', '\u{feff}'] {
            assert!(message(&format!("a{c}b")).validate().is_err(), "{:?}", c);
        }
    }

    #[test]
    fn the_agent_follows_the_talk_with_rule() {
        let mut bad = message("hi");
        bad.to = "lead agent".into();
        assert_eq!(bad.validate(), Err("malformed agent".into()));
        bad.to = "app#12".into();
        assert_eq!(bad.validate(), Err("malformed agent".into()));
        bad.to = "a".repeat(121);
        assert!(bad.validate().is_err());
        bad.to = "Agency_Talk-2".into();
        assert_eq!(bad.validate(), Ok(()));
        bad.to = String::new();
        assert!(bad.validate().is_err());
    }

    #[test]
    fn a_talk_with_is_one_path_segment_that_no_url_parser_resolves() {
        for unsafe_one in [
            "..", ".", "a.b", "-lead", "_lead", "lead#2", "lead/2", "lead%2F2", "lead?x",
        ] {
            assert!(!is_talk_with(unsafe_one), "{unsafe_one}");
        }
        for safe in ["lead", "Lead", "m-0a1b2c3d4e5f", "swe_1", "7"] {
            assert!(is_talk_with(safe), "{safe}");
        }
        assert!(is_talk_with(&"a".repeat(120)));
    }

    #[test]
    fn a_reply_id_follows_the_entry_rule() {
        let mut answered = message("yes");
        answered.in_reply_to = Some("r-0a1b".into());
        assert_eq!(answered.validate(), Ok(()));
        answered.in_reply_to = Some("R 1".into());
        assert_eq!(answered.validate(), Err("malformed reply id".into()));
        answered.in_reply_to = Some("a".repeat(65));
        assert!(answered.validate().is_err());
    }

    #[test]
    fn a_time_that_does_not_parse_is_refused() {
        let mut late = message("hi");
        late.at = "yesterday".into();
        assert_eq!(late.validate(), Err("malformed time".into()));
    }

    #[test]
    fn a_time_is_in_utc_and_may_have_fractional_seconds() {
        let mut sent = message("hi");
        sent.at = "2026-11-29T12:00:00.123Z".into();
        assert_eq!(sent.validate(), Ok(()));
        sent.at = "2026-11-29T21:00:00+09:00".into();
        assert_eq!(sent.validate(), Err("malformed time".into()));
    }

    #[test]
    fn a_message_lives_an_hour_and_may_be_five_minutes_ahead() {
        let sent = message("hi");
        assert!(sent.is_fresh(at("2026-11-29T13:00:00Z")));
        assert!(!sent.is_fresh(at("2026-11-29T13:00:01Z")));
        assert!(sent.is_expired(at("2026-11-29T13:00:01Z")));
        assert!(!sent.is_expired(at("2026-11-29T13:00:00Z")));
        assert!(sent.is_fresh(at("2026-11-29T11:55:00Z")));
        assert!(!sent.is_fresh(at("2026-11-29T11:54:59Z")));
        assert!(!sent.is_expired(at("2026-11-29T11:00:00Z")));
    }

    #[test]
    fn it_expires_an_hour_after_it_was_written() {
        assert_eq!(message("hi").expires_at(), Some(at("2026-11-29T13:00:00Z")));
    }

    #[test]
    fn the_replay_window_is_the_messages_life_and_its_clock_skew() {
        assert_eq!(REPLAY_WINDOW_SECONDS, 3_600 + 300);
        let recorded = "2026-11-29T12:00:00Z";
        assert!(is_still_replayable(recorded, at("2026-11-29T13:05:00Z")));
        assert!(!is_still_replayable(recorded, at("2026-11-29T13:05:01Z")));
        assert!(is_still_replayable(
            "not a time",
            at("2030-01-01T00:00:00Z")
        ));
    }

    #[test]
    fn unknown_fields_are_refused() {
        let raw = r#"{"id":"01010101010101010101010101010101","org":"acme","team":"app","to":"lead","text":"hi",
                     "account":"alice","at":"2026-11-29T12:00:00Z","kind":"answer"}"#;
        assert!(serde_json::from_str::<Message>(raw).is_err());
    }
}
