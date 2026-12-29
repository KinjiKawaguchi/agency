//! Decision envelopes. Signed with one of the decider's device keys; the team's node checks them before applying.
use crate::clock;
use crate::ids::{EnvelopeId, Id};
use crate::org::is_hidden_char;
use crate::prioritize::PriorityChoice;
use crate::ticket_change::{is_assignee, parse_status, Seen};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const MAX_TEXT: usize = 4000;
/// The longest title of a ticket a `createTicket` makes (a ticket's `title` in `tickets` is at most this too).
pub const MAX_TICKET_TITLE: usize = 200;
/// How long after it was made an envelope is still accepted (long enough for a sleeping node to wake up and deliver it).
pub const MAX_AGE_SECONDS: i64 = 7 * 24 * 60 * 60;
/// How far ahead of the node's clock an envelope's time may be (clock skew).
pub const MAX_AHEAD_SECONDS: i64 = 5 * 60;
/// How long a node must remember that it applied an envelope. An envelope made at `at` is accepted until `at` plus
/// `MAX_AGE_SECONDS`, and `at` is at most `MAX_AHEAD_SECONDS` after the moment the node applied it, so after this
/// long the envelope is refused as expired before the applied set is asked, and its id need not be kept.
pub const REPLAY_WINDOW_SECONDS: i64 = MAX_AGE_SECONDS + MAX_AHEAD_SECONDS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum EnvelopeKind {
    /// Answers a request (`target` is the request id).
    Answer,
    /// Decides a board item waiting for a decision (`target` is the item's reference).
    Judge,
    /// Sets or clears a ticket's priority (`target` is the ticket's `prioritizeWith`, `payload.choice` a
    /// `PriorityChoice`). It answers no request: a view never offers it (`AnswerWith`), and it goes to the
    /// team's runtime through the `prioritize` op, never through `decide`.
    Prioritize,
    /// Creates a ticket on the team's board (`target` is a `createWith` the runtime gave, `payload.text` the title,
    /// `payload.choice` its priority, when it has one). It answers no request: a view never offers it
    /// (`AnswerWith`), and it goes to the team's runtime through the `createTicket` op, never through `decide`.
    #[serde(rename = "createTicket")]
    CreateTicket,
    /// Sets a task's status (`target` is the ticket's `statusWith`, `payload.choice` a `WorkStatus`,
    /// `payload.seen` the task as the signer saw it). It answers no request, and goes to the team's runtime
    /// through the `setStatus` op, never through `decide`.
    #[serde(rename = "setStatus")]
    SetStatus,
    /// Sets who holds a task (`target` is the ticket's `assignWith`, `payload.choice` one of the team's
    /// `assignees`, or left out for no one, `payload.seen` as for `setStatus`). It answers no request, and goes
    /// to the team's runtime through the `assign` op, never through `decide`.
    Assign,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct Payload {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choice: Option<String>,
    /// The task as the signer saw it: on a `setStatus` or an `assign`, and on no other kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seen: Option<Seen>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Envelope {
    pub id: EnvelopeId,
    pub kind: EnvelopeKind,
    pub org: Id,
    pub team: Id,
    pub target: String,
    pub payload: Payload,
    pub account: Id,
    pub at: String,
}

impl EnvelopeKind {
    /// Whether a decision of this kind answers a request, and so goes to the runtime through `decide`. Every
    /// other kind has an op of its own.
    pub fn answers_a_request(self) -> bool {
        matches!(self, Self::Answer | Self::Judge)
    }

    /// Whether a decision of this kind changes a task's status or assignee.
    pub fn changes_task(self) -> bool {
        matches!(self, Self::SetStatus | Self::Assign)
    }
}

/// An envelope's target, a request id or an item reference: 1 to 120 bytes of ASCII letters, digits, and
/// `._#-`. A view allows an item reference of 200 characters, so a pending decision's `answerWith.target`
/// is held to this stricter rule (docs/protocol.md, "Item references"), and the iPhone app checks the same.
pub fn is_target(raw: &str) -> bool {
    (1..=120).contains(&raw.len())
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._#-".contains(&b))
}

impl Envelope {
    /// Checks the shape (not the signature). Called at the node boundary, before applying.
    pub fn validate(&self) -> Result<(), String> {
        if !is_target(&self.target) {
            return Err("malformed target".into());
        }
        match self.kind {
            EnvelopeKind::Prioritize => self.validate_priority()?,
            EnvelopeKind::CreateTicket => self.validate_create_ticket()?,
            EnvelopeKind::Answer | EnvelopeKind::Judge => self.validate_answer()?,
            EnvelopeKind::SetStatus => self.validate_status_change()?,
            EnvelopeKind::Assign => self.validate_assignee_change()?,
        }
        if self.payload.seen.is_some() && !self.kind.changes_task() {
            return Err("malformed payload".into());
        }
        clock::parse(&self.at)
            .map(|_| ())
            .ok_or_else(|| "malformed time".into())
    }

    /// The payload of an `answer` or a `judge`: a text, a choice, or both.
    fn validate_answer(&self) -> Result<(), String> {
        if self.payload.text.chars().count() > MAX_TEXT {
            return Err(format!("the answer text is at most {MAX_TEXT} characters"));
        }
        if let Some(choice) = &self.payload.choice {
            if choice.is_empty() || choice.chars().count() > 20 {
                return Err("malformed choice".into());
            }
        }
        if self.payload.text.trim().is_empty() && self.payload.choice.is_none() {
            return Err("a choice or an answer text is required".into());
        }
        Ok(())
    }

    /// The payload of a `prioritize`: one `PriorityChoice` as the choice, and no text.
    fn validate_priority(&self) -> Result<(), String> {
        let is_choice = self
            .payload
            .choice
            .as_deref()
            .is_some_and(|choice| PriorityChoice::parse(choice).is_some());
        if !is_choice || !self.payload.text.is_empty() {
            return Err("malformed priority".into());
        }
        Ok(())
    }

    /// The payload of a `createTicket`: the title as the text, once trimmed 1 to 200 characters with no line break
    /// and no character `is_hidden_char` names, and, as the choice, none or one of the five priorities (`none` is
    /// no choice here: a new ticket has no priority to clear).
    fn validate_create_ticket(&self) -> Result<(), String> {
        let title = self.payload.text.trim();
        if title.is_empty()
            || title.chars().count() > MAX_TICKET_TITLE
            || title.chars().any(is_hidden_char)
        {
            return Err("malformed title".into());
        }
        if let Some(choice) = self.payload.choice.as_deref() {
            if !choice.is_empty() && self.ticket_priority().is_none() {
                return Err("malformed priority".into());
            }
        }
        Ok(())
    }

    /// The payload of a `setStatus`: one `WorkStatus` as the choice, the task as seen, and no text.
    fn validate_status_change(&self) -> Result<(), String> {
        let is_status = self
            .payload
            .choice
            .as_deref()
            .is_some_and(|choice| parse_status(choice).is_some());
        if !is_status || !self.payload.text.is_empty() {
            return Err("malformed status".into());
        }
        self.validate_seen()
    }

    /// The payload of an `assign`: a name as the choice, or none for no one, the task as seen, and no text.
    fn validate_assignee_change(&self) -> Result<(), String> {
        let choice = self.payload.choice.as_deref();
        if !choice.is_none_or(is_assignee) || !self.payload.text.is_empty() {
            return Err("malformed assignee".into());
        }
        self.validate_seen()
    }

    fn validate_seen(&self) -> Result<(), String> {
        match &self.payload.seen {
            Some(seen) if seen.assignee.as_deref().is_none_or(is_assignee) => Ok(()),
            _ => Err("malformed task as seen".into()),
        }
    }

    /// The priority a `createTicket` gives its ticket, or `None` when it gives none (or when this is another kind).
    pub fn ticket_priority(&self) -> Option<crate::tickets::Priority> {
        self.payload
            .choice
            .as_deref()
            .and_then(PriorityChoice::parse)
            .and_then(PriorityChoice::priority)
    }

    /// Whether it is older than it can be accepted: more than 7 days old. One that is too far ahead is not expired
    /// (it may become fresh), and a time that does not parse is not either.
    pub fn is_expired(&self, now: time::OffsetDateTime) -> bool {
        clock::parse(&self.at).is_some_and(|at| is_past_its_life(now - at))
    }

    /// Whether it is within its acceptance period: at most 7 days old, and at most 5 minutes ahead (clock skew).
    pub fn is_fresh(&self, now: time::OffsetDateTime) -> bool {
        is_fresh_at(&self.at, now)
    }
}

/// Whether an envelope id recorded as applied at `recorded_at` may still be sent again at `now`, so that its id has
/// to be kept. A time that does not parse is kept: it is never wrongly forgotten.
pub fn is_still_replayable(recorded_at: &str, now: time::OffsetDateTime) -> bool {
    clock::parse(recorded_at).is_none_or(|at| (now - at).whole_seconds() <= REPLAY_WINDOW_SECONDS)
}

/// Whether a signed time is at most 7 days old and at most 5 minutes ahead (clock skew).
pub(crate) fn is_fresh_at(at: &str, now: time::OffsetDateTime) -> bool {
    clock::parse(at).is_some_and(|at| is_within_its_life(now - at))
}

/// Whether something of this age (the node's time less its signed time) is at most 7 days old and at most 5 minutes
/// ahead, counted in whole seconds. The Kani harnesses of `proofs/expiry.rs` hold it over every age.
pub(crate) fn is_within_its_life(age: time::Duration) -> bool {
    (-MAX_AHEAD_SECONDS..=MAX_AGE_SECONDS).contains(&age.whole_seconds())
}

/// Whether something of this age is more than 7 days old, counted in whole seconds.
pub(crate) fn is_past_its_life(age: time::Duration) -> bool {
    age.whole_seconds() > MAX_AGE_SECONDS
}

#[cfg(test)]
mod replay_window_tests {
    use super::*;

    fn at(raw: &str) -> time::OffsetDateTime {
        clock::parse(raw).unwrap()
    }

    #[test]
    fn the_window_is_the_envelopes_life_and_its_clock_skew() {
        assert_eq!(REPLAY_WINDOW_SECONDS, 7 * 86_400 + 300);
    }

    #[test]
    fn an_applied_id_is_kept_to_the_second_the_window_ends() {
        let recorded = "2026-11-24T12:00:00Z";
        for (now, kept) in [
            ("2026-11-24T12:00:00Z", true),
            ("2026-12-01T12:00:00Z", true),
            ("2026-12-01T12:05:00Z", true),
            ("2026-12-01T12:05:01Z", false),
            ("2026-12-10T12:00:00Z", false),
        ] {
            assert_eq!(is_still_replayable(recorded, at(now)), kept, "{now}");
        }
    }

    #[test]
    fn a_time_that_does_not_parse_is_kept() {
        assert!(is_still_replayable(
            "not a time",
            at("2030-01-01T00:00:00Z")
        ));
    }

    #[test]
    fn no_envelope_the_node_accepts_outlives_the_window() {
        // Made at its latest (5 minutes ahead) and applied at once, it is accepted for 7 days after its own time.
        let applied = at("2026-11-24T12:00:00Z");
        let made = applied + time::Duration::seconds(MAX_AHEAD_SECONDS);
        let last_moment_it_is_fresh = made + time::Duration::seconds(MAX_AGE_SECONDS);
        assert!(is_fresh_at(
            &made
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap(),
            last_moment_it_is_fresh
        ));
        assert!(is_still_replayable(
            "2026-11-24T12:00:00Z",
            last_moment_it_is_fresh
        ));
        assert!(!is_still_replayable(
            "2026-11-24T12:00:00Z",
            last_moment_it_is_fresh + time::Duration::seconds(1)
        ));
    }
}
