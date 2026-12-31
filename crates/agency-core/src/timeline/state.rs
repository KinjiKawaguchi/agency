//! What a node keeps of one agent's timeline: for each session of the agent, a folded state and the changes not
//! yet folded into it.
use agency_proto::clock::{self, OffsetDateTime};
use agency_proto::timeline::{RunOutcome, StepState, TimelineOp};
use agency_proto::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Milliseconds since the Unix epoch.
pub(super) type Millis = i64;

pub(super) const MINUTE: Millis = 60_000;
pub(super) const DAY: Millis = 24 * 60 * MINUTE;
/// How long after a session was last heard of the node remembers which of its steps left.
pub(super) const REMEMBERED: Millis = 7 * DAY;
/// How long after its latest batch an agent's whole record is kept: one that left without ending its session would
/// keep its unfinished steps for ever.
pub(super) const UNHEARD: Millis = 30 * DAY;
/// How far ahead of the node's clock an `at` may be.
pub(super) const AHEAD: Millis = 5 * MINUTE;
/// A step being done that nothing changed for this long is unchanged.
pub(super) const UNCHANGED: Millis = 30 * MINUTE;

pub(super) fn millis(at: OffsetDateTime) -> Millis {
    Millis::try_from(at.unix_timestamp_nanos() / 1_000_000).unwrap_or(Millis::MAX)
}

pub(super) fn stamp(at: Millis) -> Timestamp {
    let time = OffsetDateTime::from_unix_timestamp_nanos(i128::from(at) * 1_000_000)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH);
    let text = if at % 1000 == 0 {
        clock::format(time)
    } else {
        clock::format_millis(time)
    };
    Timestamp::parse(&text).expect("a formatted time is a timestamp")
}

/// One agent's timeline as a node keeps it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineRecord {
    pub(super) sessions: BTreeMap<String, Session>,
    /// When the latest batch of the agent came.
    pub(super) heard: Millis,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Session {
    pub kept: Folded,
    /// The highest `seq` folded into `kept`. A change at or below it is discarded.
    pub folded_seq: Option<u64>,
    pub pending: BTreeMap<u64, Held>,
    /// The first and the latest time of a change that shows work, which decide the current session.
    pub shown_first: Option<Millis>,
    pub shown_last: Option<Millis>,
}

impl Session {
    /// Whether the session is still kept for the ids of the steps that left it, when it holds nothing else.
    pub fn remembers(&self, now: Millis) -> bool {
        let is_recent = self.shown_last.is_some_and(|last| now - last < REMEMBERED);
        !self.kept.gone.is_empty() && is_recent
    }
}

/// A change the node has taken and not yet folded.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Held {
    pub at: Millis,
    /// It happened more than a day before the node got it, so `at` is not when it happened.
    pub is_old: bool,
    pub is_withheld: bool,
    pub change: TimelineOp,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Folded {
    pub steps: Vec<Node>,
    pub runs: Vec<Run>,
    /// The ids of finished steps that left with age, the latest last, so that a list sent again does not
    /// bring them back.
    pub gone: Vec<String>,
    pub mood: Mood,
    /// When the session said it ended, unless a later change showed work again.
    pub ended: Option<Millis>,
    /// When the latest change that showed work happened.
    pub last: Option<Millis>,
    /// The steps and runs named by the change being folded, for the changes that wait for them.
    #[serde(skip)]
    pub named: Vec<Name>,
}

/// What a change is about, when it cannot apply before that is named.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Name {
    Step(String),
    Run(String),
}

/// Whether the agent works, waits, or has paused: of the agent, not of one step.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Mood {
    #[default]
    Works,
    Waits {
        reason: Option<String>,
        is_withheld: bool,
    },
    Pauses,
}

impl Folded {
    pub fn is_gone(&self, id: &str) -> bool {
        self.gone.iter().any(|gone| gone == id)
    }
}

impl Mood {
    /// The state of a step that is being done.
    pub fn doing(&self) -> StepState {
        match self {
            Self::Works => StepState::Doing,
            Self::Waits { .. } => StepState::Waiting,
            Self::Pauses => StepState::Paused,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Node {
    pub id: String,
    pub title: Option<String>,
    pub reference: Option<String>,
    pub is_named_withheld: bool,
    pub state: StepState,
    /// It has had a state other than `todo`, whatever of its times are still kept.
    pub was_begun: bool,
    pub line: Option<String>,
    pub is_line_withheld: bool,
    pub changed_at: Millis,
    pub spans: Vec<Span>,
    pub steps: Vec<Node>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Span {
    pub state: StepState,
    pub from: Millis,
    pub to: Option<Millis>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Run {
    pub id: String,
    pub text: Option<String>,
    pub step: Option<String>,
    pub from: Millis,
    pub to: Option<Millis>,
    /// How it ended, once a `ran` said it. A record of an earlier release has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<RunOutcome>,
}

impl Run {
    pub fn end(&mut self, at: Millis) {
        self.to.get_or_insert(at.max(self.from));
    }
}
