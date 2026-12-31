//! An agent's timeline (docs/protocol.md, "Timeline"): the steps it plans, what it does now, and what it did in
//! the last day. A harness's hooks send changes; the team's node folds them and gives a reader the state, never
//! the changes themselves. An optional field is left out when absent, never written as `null`.
use crate::ids::Id;
use crate::org::has_hidden;
use crate::timestamp::Timestamp;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashSet;
use ts_rs::TS;

/// A step's title, in characters.
pub const TITLE: usize = 120;
/// The item reference of the work item or pull request a step is for.
pub const REF: usize = 100;
/// The largest batch a node reads, in bytes: the largest plan the limits allow fits it.
pub const BATCH_BYTES: usize = 256 * 1024;
/// The line beside a step (what it does now, its result, why it waits) and a background run's words.
pub const LINE: usize = 200;
/// The most steps one agent's timeline holds, and one `plan` names.
pub const STEPS: usize = 200;
/// The most background runs one agent's timeline holds, and one `running` names.
pub const RUNS: usize = 200;
/// The most requests one agent's timeline names.
pub const REQUESTS: usize = 200;
/// The most changes one batch holds.
pub const CHANGES: usize = 100;
/// The most times a timeline keeps of one agent's steps.
pub const SPANS: usize = 1000;
/// How deep steps stand, a top step being 1 deep.
pub const DEPTH: usize = 4;
/// The most agents of one team a node keeps a timeline of.
pub const AGENTS: usize = 200;
/// The longest answer to a read of a team's timelines, in bytes of its JSON: under the most a node reads of another
/// node's answer, so that the answer a team's node gives is one the reader's node takes.
pub const ANSWER_BYTES: usize = 1536 * 1024;
/// How old, in seconds, the team's view may be that an answer is given by while the team's runtime does not answer.
pub const VIEW_AGE_SECONDS: i64 = 300;
/// The id of a session, a step, or a run: 1 to this many characters of `a-z`, `0-9`, and `-`.
const ID_LENGTH: usize = 64;

mod answer;

/// What a harness sends for one agent: the changes of one session of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TimelineBatch {
    pub session: String,
    /// Each is read on its own (`TimelineBatch::read`), so that one that cannot be read loses no other.
    #[ts(as = "Vec<TimelineChange>")]
    pub changes: Vec<serde_json::Value>,
}

/// One change. `seq` goes up over the changes of a session, and the node folds them in its order, so that it
/// reaches the same state in whatever order they arrive.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TimelineChange {
    #[ts(type = "number")]
    pub seq: u64,
    pub at: Timestamp,
    /// A text of this change was left out: it broke a rule of texts, looked as if it held a secret, or named
    /// what a timeline does not carry. The change itself still counts.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, type = "boolean")]
    pub is_withheld: bool,
    #[serde(flatten)]
    #[ts(flatten)]
    pub op: TimelineOp,
}

/// A step as it is first named. `title` is left out only when it was withheld.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct NewStep {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The item reference of the work item or pull request the step is for.
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    #[ts(rename = "ref")]
    pub reference: Option<String>,
    /// Where the step stands, when it is named again as a harness sends its whole list, so that a start or
    /// an end that was lost is put right. A state this release does not know is read as none.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "known"
    )]
    pub state: Option<StepState>,
}

/// A word of a closed list, or none when this release does not know it.
fn known<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(T::deserialize(value).ok())
}

/// What a change does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export, optional_fields)]
pub enum TimelineOp {
    /// The session began, or was taken up again.
    Begin,
    /// The session ended.
    End,
    /// The whole plan, in order.
    Plan { steps: Vec<NewStep> },
    /// One more step, after the step `after` or at the end.
    Add {
        step: NewStep,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        after: Option<String>,
    },
    /// The steps that the step `id` is made of.
    Split { id: String, steps: Vec<NewStep> },
    /// Work on the step began, or what it is doing now changed.
    Start {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        now: Option<String>,
    },
    Done {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        result: Option<String>,
    },
    /// The step is given up and leaves the plan.
    Drop { id: String },
    /// The step cannot go on.
    Block {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    /// The agent waits for a permission or an answer: the step it is doing waits with it.
    Wait {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    /// The agent stopped working without finishing the step it was doing.
    Pause,
    /// The agent works again: a wait or a pause is over.
    Resume,
    /// A run in the background began, in the agent's own words for it, never its command. `text` is left out
    /// only when it was withheld.
    Run {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
    },
    /// The run ended.
    Ran {
        id: String,
        /// How it ended, when the harness was told. One this release does not know is read as none.
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            deserialize_with = "known"
        )]
        outcome: Option<RunOutcome>,
    },
    /// The runs that are running now: every other run begun before this change has ended.
    Running { runs: Vec<String> },
    /// A change this release does not know. It is ignored, so that a newer harness keeps working.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// How a background run ended, as its harness was told.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RunOutcome {
    /// It came to its end and reported no failure.
    Succeeded,
    /// It reported a failure, could not be started, or ran past a time limit.
    Failed,
    /// The agent, a person or the harness ended it before its end.
    Stopped,
}

/// Where a step stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum StepState {
    Todo,
    Doing,
    Waiting,
    Blocked,
    Paused,
    Done,
    /// Begun, then given up.
    Dropped,
}

/// A time over which a step had one state. `to` is absent while it still has it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct StepSpan {
    pub state: StepState,
    pub from: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct Step {
    pub id: String,
    /// Left out when it was withheld.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    #[ts(rename = "ref")]
    pub reference: Option<String>,
    pub state: StepState,
    /// What it does now, its result, or why it waits, by its state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    /// A title or a line of the step was withheld, so that a screen can say so.
    pub is_withheld: bool,
    /// When anything about the step last changed.
    pub changed_at: Timestamp,
    /// The step is being done and nothing about it changed for a while. The node judges it at each read, so
    /// that every screen calls the same steps unchanged.
    pub is_unchanged: bool,
    /// Its times in the last day, oldest first.
    pub spans: Vec<StepSpan>,
    /// The steps it is made of.
    pub steps: Vec<Step>,
}

/// A run in the background. `to` is absent while it runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct BackgroundRun {
    pub id: String,
    /// Left out when it was withheld.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The step that was being done when the run began.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
    pub from: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Timestamp>,
    /// How it ended, when that was told; never of a run that goes on. One this release does not know is read as none.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "known"
    )]
    pub outcome: Option<RunOutcome>,
}

/// A request the agent raised while a step of its was under way, so that a screen can go from the one to the other.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StepRequest {
    /// The request's id, as the team's view gives it.
    pub id: String,
    /// The step that was under way when the request was raised.
    pub step: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AgentTimeline {
    /// The agent's name in the team.
    pub name: String,
    /// The unfinished steps of its plan, and the steps it finished or gave up in the last day.
    pub steps: Vec<Step>,
    pub runs: Vec<BackgroundRun>,
    /// The open requests of the agent that a step here was under way for.
    #[serde(default)]
    pub requests: Vec<StepRequest>,
    /// What the node keeps under the name cannot be read, or cannot be told to be this agent's by the older view the
    /// answer is given by (`Timelines::view_at`), so that none of it is given: not an agent with no plan.
    pub is_unreadable: bool,
}

/// The timelines of a team's agents.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Timelines {
    pub org: Id,
    pub team: Id,
    pub generated_at: Timestamp,
    /// From when the answer holds what ended: finished steps, ended runs and past times. A day before
    /// `generated_at`, or later when a day of them is longer than an answer holds, so that a screen does not show
    /// what was left out as a time with nothing in it.
    pub since: Timestamp,
    /// Of which time the team's view is that says who the agents are, when the team's runtime did not answer and the
    /// node went by the view it read last: at most `VIEW_AGE_SECONDS` before `generated_at`. Absent when the view was
    /// read for this answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub view_at: Option<Timestamp>,
    pub agents: Vec<AgentTimeline>,
}

fn check_id(what: &str, id: &str) -> Result<(), String> {
    let is_allowed = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    if (1..=ID_LENGTH).contains(&id.len()) && id.bytes().all(is_allowed) {
        return Ok(());
    }
    Err(format!("a {what} has a malformed id"))
}

/// Whether `text` is one printable line of 1 to `limit` characters, not white space only.
pub fn is_line(text: &str, limit: usize) -> bool {
    !text.trim().is_empty() && text.chars().count() <= limit && !has_hidden(text)
}

/// Steps named together: well-formed ids, each once, never `whole` (the step they are made into), and no more
/// than a timeline holds.
fn check_steps(steps: &[NewStep], whole: Option<&str>) -> Result<(), String> {
    if steps.len() > STEPS {
        return Err(format!("more than {STEPS} steps"));
    }
    let mut ids: HashSet<&str> = whole.into_iter().collect();
    for step in steps {
        check_id("step", &step.id)?;
        if !ids.insert(&step.id) {
            return Err("a step is named twice, or made of itself".into());
        }
    }
    Ok(())
}

type Texts<'a> = Vec<(&'a mut Option<String>, usize)>;

impl NewStep {
    fn texts(&mut self) -> Texts<'_> {
        vec![(&mut self.title, TITLE), (&mut self.reference, REF)]
    }
}

impl TimelineOp {
    /// Every id well formed, no step named twice or made of itself, and no more named than a timeline holds.
    /// A change that breaks this is left out whole.
    pub fn check(&self) -> Result<(), String> {
        match self {
            Self::Plan { steps } => check_steps(steps, None),
            Self::Add { step, after } => {
                after.as_ref().map_or(Ok(()), |id| check_id("step", id))?;
                check_id("step", &step.id)
            }
            Self::Split { id, steps } => {
                check_id("step", id)?;
                check_steps(steps, Some(id))
            }
            Self::Start { id, .. }
            | Self::Done { id, .. }
            | Self::Block { id, .. }
            | Self::Drop { id } => check_id("step", id),
            Self::Run { id, .. } | Self::Ran { id, .. } => check_id("run", id),
            Self::Running { runs } => {
                if runs.len() > RUNS {
                    return Err(format!("more than {RUNS} runs"));
                }
                runs.iter().try_for_each(|id| check_id("run", id))
            }
            Self::Begin
            | Self::End
            | Self::Wait { .. }
            | Self::Pause
            | Self::Resume
            | Self::Unknown => Ok(()),
        }
    }

    /// Each text the change carries, with the most characters it may have.
    fn texts(&mut self) -> Texts<'_> {
        match self {
            Self::Plan { steps } | Self::Split { steps, .. } => {
                steps.iter_mut().flat_map(NewStep::texts).collect()
            }
            Self::Add { step, .. } => step.texts(),
            Self::Start { now: line, .. }
            | Self::Done { result: line, .. }
            | Self::Block { reason: line, .. }
            | Self::Wait { reason: line }
            | Self::Run { text: line, .. } => vec![(line, LINE)],
            _ => Vec::new(),
        }
    }

    /// Whether a step or a run this change names has no words for it.
    fn leaves_a_name_out(&self) -> bool {
        match self {
            Self::Plan { steps } | Self::Split { steps, .. } => {
                steps.iter().any(|step| step.title.is_none())
            }
            Self::Add { step, .. } => step.title.is_none(),
            Self::Run { text, .. } => text.is_none(),
            _ => false,
        }
    }
}

impl TimelineChange {
    /// The change as a node takes it, or why it takes none of it. A change that breaks `TimelineOp::check` is
    /// left out whole. A text that is not a line within its limit, or that `looks_secret`, is left out alone, and
    /// the change says so, so that a start or an end is not lost for its words. Each text is judged whole, as it
    /// arrived.
    pub fn taken(mut self, looks_secret: impl Fn(&str) -> bool) -> Result<Self, String> {
        self.op.check()?;
        let mut is_left_out = false;
        for (text, limit) in self.op.texts() {
            if text
                .as_deref()
                .is_some_and(|text| !is_line(text, limit) || looks_secret(text))
            {
                *text = None;
                is_left_out = true;
            }
        }
        self.is_withheld |= is_left_out || self.op.leaves_a_name_out();
        Ok(self)
    }
}

impl TimelineBatch {
    /// The batch as a whole: its session's id and how many changes it holds.
    pub fn check(&self) -> Result<(), String> {
        check_id("session", &self.session)?;
        if self.changes.len() > CHANGES {
            return Err(format!("more than {CHANGES} changes"));
        }
        Ok(())
    }

    /// Each change on its own, `None` for one that cannot be read.
    pub fn read(&self) -> impl Iterator<Item = Option<TimelineChange>> + '_ {
        self.changes
            .iter()
            .map(|change| TimelineChange::deserialize(change).ok())
    }
}

#[cfg(test)]
mod tests;
