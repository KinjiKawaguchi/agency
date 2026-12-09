//! What the node keeps of its broken rules, and when a broken rule's `notify` and `request` act ("When a rule breaks"
//! of "Plugins" in docs/protocol.md; agency#3449). The record holds ids and times only, never a measure, a limit, a
//! label or a part of a read, except the words a claimed request's calls send (`RequestWords`), until it is settled.
//! Each change of it here is a pure step from one record to the next, so that the node takes and writes a step under
//! one lock and calls no runtime while it holds it: a request is claimed (its attempt written), the lock let go, the
//! runtime asked, and the answer written under the lock again. `spec/rule-breakings/RuleBreakings.tla` models these
//! steps under the names of this module, and `spec/rule-requests/RuleRequestWrite.tla` a request's attempt (`attempt`).
mod attempt;
#[cfg(test)]
mod attempt_tests;
mod due;
mod steps;
#[cfg(test)]
mod tests;

pub use attempt::{
    is_past_resend, kept_call, outcome_of, CallMade, RequestCall, RequestWords, Said, RESEND_WITHIN,
};
pub use due::{due, Bounds, Due, BOUNDS};
pub use steps::{Outcome, CLOSE_TRIES, PER_RULE, RETRY_AFTER};

use agency_proto::clock::{self, OffsetDateTime};
use agency_proto::{Id, Timestamp};
use serde::{Deserialize, Serialize};

/// What a broken rule does besides marking its unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Notify,
    Request,
}

impl Action {
    /// The action as `onBroken` names it.
    pub fn word(self) -> &'static str {
        match self {
            Action::Notify => "notify",
            Action::Request => "request",
        }
    }
}

/// Which rule: of which plugin, attached to which unit of which org. The bounds are kept by these ids, never by an
/// attachment as such, so that taking an attachment away and making it again resets nothing.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuleOf {
    pub org: Id,
    pub unit: Id,
    pub plugin: Id,
    pub rule: Id,
}

/// Where an action of an open breaking is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "step",
    deny_unknown_fields
)]
pub enum Step {
    /// Not taken yet: it is taken when it is due and a bound has room.
    Waiting,
    /// Claimed and not settled: the attempt is written, and the call it stands for may or may not have been made.
    /// `writeId` is the key a request's `ask` is sent with, to a runtime that answers the same write once;
    /// `firstCallAt` is when the first call under it was made, and `words` what that call sent, which every later call
    /// under it sends again (none until the next call is the first under a key: after a 429, a new one). A failed call
    /// waits until `retryAt`.
    Claimed {
        at: Timestamp,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        write_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        first_call_at: Option<Timestamp>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        words: Option<RequestWords>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retry_at: Option<Timestamp>,
    },
    /// Taken, or ended for this breaking: it is not taken again while the breaking is open.
    Done,
}

/// A rule that is broken, from the read that found it broken; `notify` and `request` are there when the attachment
/// names them. A breaking that ends while its request is claimed is kept, `isEnded`, until the claim is settled, so
/// that a request the runtime files meanwhile is still the node's (to close); a rule is not broken again until then.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Breaking {
    pub rule: RuleOf,
    pub started: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notify: Option<Step>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<Step>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_ended: bool,
}

impl Breaking {
    pub fn step(&self, action: Action) -> Option<&Step> {
        match action {
            Action::Notify => self.notify.as_ref(),
            Action::Request => self.request.as_ref(),
        }
    }

    fn with_step(self, action: Action, step: Option<Step>) -> Self {
        match action {
            Action::Notify => Self {
                notify: step,
                ..self
            },
            Action::Request => Self {
                request: step,
                ..self
            },
        }
    }
}

/// When an action was last taken for a rule; kept 24 hours, whether or not its breaking is still open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LastTaken {
    pub rule: RuleOf,
    pub action: Action,
    pub at: Timestamp,
}

/// A request the node filed for a rule, in the team its unit is: the node's own requests are these and no other, never
/// one known by its author's name. It is kept while it may still wait for the owner; `toClose` once its breaking ended,
/// and `closeFailures` counts the closes that failed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FiledRequest {
    pub rule: RuleOf,
    pub id: String,
    pub filed_at: Timestamp,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub to_close: bool,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub close_failures: u8,
}

impl FiledRequest {
    /// Whether it was filed before the second of `at`, at the record's precision: only then can a view read at `at` say
    /// it no longer waits. A request filed within that second may have been filed after the read, and is kept.
    pub fn filed_at_before(&self, at: OffsetDateTime) -> bool {
        time(&self.filed_at, at) < time(&stamp(at), at)
    }
}

fn is_zero(count: &u8) -> bool {
    *count == 0
}

/// The whole record, `rule-breakings.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuleBreakings {
    #[serde(default)]
    pub open: Vec<Breaking>,
    #[serde(default)]
    pub last: Vec<LastTaken>,
    /// When the node told of a broken rule, for the node's bound on notices.
    #[serde(default)]
    pub notices: Vec<Timestamp>,
    #[serde(default)]
    pub requests: Vec<FiledRequest>,
    /// When a request the node filed stopped waiting while its breaking was open and the owner had not decided it through
    /// the node: the team closed it (`closed by the team`), counted by `agency status` for 24 hours.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub closed_by_team: Vec<Timestamp>,
}

impl RuleBreakings {
    pub fn breaking(&self, rule: &RuleOf) -> Option<&Breaking> {
        self.open.iter().find(|one| &one.rule == rule)
    }
}

/// A time of the record as the clock reads it. A `Timestamp` holds only a time the clock reads, so the fallback is never
/// taken; were it taken, `now` makes the bounds hold the action back rather than let it through.
fn time(at: &Timestamp, now: OffsetDateTime) -> OffsetDateTime {
    clock::parse(at.as_str()).unwrap_or(now)
}

/// `at` as the record writes a time.
fn stamp(at: OffsetDateTime) -> Timestamp {
    Timestamp::parse(&clock::format(at)).expect("the clock writes a timestamp")
}

/// The line `agency status` says of the node's requests that their team closed in the last 24 hours (see "What this does
/// not protect" in docs/protocol.md), or `None` when there were none or the record cannot be read (a line of its own
/// says that).
pub fn closed_by_team_line(node: &crate::node::Node) -> Option<String> {
    let record = node.store().rule_breakings().ok()?.pruned(node.now());
    let count = record.closed_by_team.len();
    (count > 0).then(|| {
        format!(
            "Requests the node filed for broken rules that their team closed in the last 24 hours: {count} (the log \
             says which: closed by the team)"
        )
    })
}
