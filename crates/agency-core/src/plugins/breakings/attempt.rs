//! A request's attempt between the node and its team's runtime ("The attempt is written first" and "A failed `ask`" of
//! "When a rule breaks" in docs/protocol.md): what each call of an attempt sends, how long a `writeId` may be sent
//! again, how a call's result settles the claim, and what a restart leaves of a claim whose call was not answered.
//! `spec/rule-requests/RuleRequestWrite.tla` models these under the names it gives them: `Ask`, `Settle`, `Expire`,
//! `GiveUp` and `Restart`.
use super::{stamp, time, Action, Outcome, RuleBreakings, RuleOf, Step};
use crate::ports::NodeWriteError;
use agency_proto::agent_tools::Asked;
use agency_proto::clock::{Duration, OffsetDateTime};
use serde::{Deserialize, Serialize};

/// How long after the first call under a `writeId` a call may send it again: well inside the hour for which a runtime
/// keeps its record of the key, so that a call that sends it again never meets a runtime that forgot it.
pub const RESEND_WITHIN: Duration = Duration::minutes(45);

/// The words a request's calls send. The first call under a `writeId` takes them, and every later call under it sends
/// them as written, since a runtime answers another input under the same key with 409.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RequestWords {
    pub title: String,
    pub context: String,
}

/// What the first call under a key sends: the `writeId` (for a runtime that lists it) and the words of now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequestCall {
    pub write_id: Option<String>,
    pub words: RequestWords,
}

/// What a call made of a claimed request: whether it sent a `writeId`, and whether it sent it again (an earlier call
/// under it may have filed the request).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallMade {
    pub has_key: bool,
    pub is_resend: bool,
}

/// The word a log line says of a call (see "No figure in a log line or an error").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    Filed,
    Waited,
    Lost,
    Refused(u16),
}

impl std::fmt::Display for Said {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Said::Filed => formatter.write_str("filed"),
            Said::Waited => formatter.write_str("waited"),
            Said::Lost => formatter.write_str("lost"),
            Said::Refused(status) => write!(formatter, "refused: {status}"),
        }
    }
}

/// How a call settles its claim, and what the log says of it.
///
/// A 429 wrote nothing and the runtime repeats it for the same key, so the call is made again under a new one; a 503
/// or a describe that failed wrote nothing, so the same call waits. A call that gave no answer may have filed the
/// request: with a `writeId` it is made again under it, and without one it counts as taken (lost). A 409 to a call that
/// sent a `writeId` again, or a runtime that no longer lists `writeId` for it, may leave a request an earlier call
/// filed: lost. Any other refusal ends the action for the breaking. An error the protocol does not name is taken as no
/// answer, since the runtime may have written.
pub fn outcome_of(result: Result<Asked, NodeWriteError>, call: CallMade) -> (Outcome, Said) {
    let error = match result {
        Ok(asked) => return (Outcome::Filed(asked.id), Said::Filed),
        Err(error) => error,
    };
    let no_answer = || match call.has_key {
        true => (Outcome::Retry, Said::Waited),
        false => (Outcome::Ended, Said::Lost),
    };
    match error {
        NodeWriteError::NotRun(_) => (Outcome::Retry, Said::Waited),
        NodeWriteError::NoAnswer => no_answer(),
        NodeWriteError::NotListed(_) if call.is_resend => (Outcome::Ended, Said::Lost),
        NodeWriteError::NotListed(error) => (Outcome::Ended, Said::Refused(error.status)),
        NodeWriteError::Answered(error) => match error.status {
            429 => (Outcome::Refused429, Said::Waited),
            503 => (Outcome::Retry, Said::Waited),
            409 if call.is_resend && call.has_key => (Outcome::Ended, Said::Lost),
            400 | 403 | 404 | 409 => (Outcome::Ended, Said::Refused(error.status)),
            _ => no_answer(),
        },
    }
}

/// Whether a claim's next call would send its `writeId` again past `RESEND_WITHIN` of the first call under it: such a
/// call is not made, and the claim counts as taken (lost).
pub fn is_past_resend(step: &Step, now: OffsetDateTime) -> bool {
    match step {
        Step::Claimed {
            write_id: Some(_),
            first_call_at: Some(first),
            ..
        } => time(first, now) + RESEND_WITHIN <= now,
        Step::Claimed { .. } | Step::Waiting | Step::Done => false,
    }
}

/// What the next call of a claim sends: as the first call under its key sent it, or, when the next call is the first
/// under a key, nothing kept (the caller draws the key and the words).
pub fn kept_call(step: &Step) -> Option<RequestCall> {
    match step {
        Step::Claimed {
            write_id,
            first_call_at: Some(_),
            words: Some(words),
            ..
        } => Some(RequestCall {
            write_id: write_id.clone(),
            words: words.clone(),
        }),
        Step::Claimed { .. } | Step::Waiting | Step::Done => None,
    }
}

impl RuleBreakings {
    /// After a start, a claimed request whose call was made and not settled (the node stopped before it wrote the
    /// answer): with a `writeId` it is due again now, under the same key and words; without one it may have been filed,
    /// so it counts as taken and is given back for the log (`lost`). A claim waiting for its retry is left as it is.
    pub fn restarted(self, now: OffsetDateTime) -> (Self, Vec<RuleOf>) {
        let in_flight: Vec<(RuleOf, bool)> = self
            .open
            .iter()
            .filter_map(|one| match one.step(Action::Request) {
                Some(Step::Claimed {
                    write_id,
                    first_call_at: Some(_),
                    retry_at: None,
                    ..
                }) => Some((one.rule.clone(), write_id.is_some())),
                _ => None,
            })
            .collect();
        in_flight
            .into_iter()
            .fold(
                (self, Vec::new()),
                |(record, lost), (rule, has_key)| match has_key {
                    true => (record.due_now(&rule, now), lost),
                    false => {
                        let record = record.settled(&rule, Action::Request, Outcome::Ended, now);
                        (record, lost.into_iter().chain([rule]).collect())
                    }
                },
            )
    }

    fn due_now(self, rule: &RuleOf, now: OffsetDateTime) -> Self {
        let Some(Step::Claimed {
            at,
            write_id,
            first_call_at,
            words,
            ..
        }) = self
            .breaking(rule)
            .and_then(|one| one.step(Action::Request))
            .cloned()
        else {
            return self;
        };
        let step = Step::Claimed {
            at,
            write_id,
            first_call_at,
            words,
            retry_at: Some(stamp(now)),
        };
        self.with_step(rule, Action::Request, step)
    }
}
