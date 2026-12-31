//! Checking what a node answers to a read of a team's timelines: another node's answer is shown only when it is
//! what a node that keeps timelines by the rules could give (docs/protocol.md, "Timeline", "Who reads it").
use super::{
    check_id, is_line, AgentTimeline, BackgroundRun, Step, StepRequest, Timelines, AGENTS,
    ANSWER_BYTES, DEPTH, LINE, REF, REQUESTS, RUNS, SPANS, STEPS, TITLE, VIEW_AGE_SECONDS,
};
use crate::clock::{self, Duration};
use crate::ids::Id;
use crate::org::has_hidden;
use crate::timestamp::Timestamp;
use std::collections::HashSet;

/// The most times one step of an answer has: a step made of others has the times of its parts put into one row,
/// which cuts it at each start and end of theirs.
const SPANS_OF_STEP: usize = 2 * SPANS;
/// The most times all the steps of one agent have: each level of steps may give the times under it again.
const SPANS_OF_AGENT: usize = DEPTH * SPANS_OF_STEP;

impl Timelines {
    /// Whether the answer is short enough for a reader's node to take it (`ANSWER_BYTES`).
    pub fn fits(&self) -> bool {
        serde_json::to_vec(self).is_ok_and(|json| json.len() <= ANSWER_BYTES)
    }

    /// Whether `at` is not after `generated_at`, nor more than `most` before it.
    fn is_within(&self, at: &Timestamp, most: Duration) -> bool {
        let time = |at: &Timestamp| clock::parse(at.as_str());
        let (Some(at), Some(made)) = (time(at), time(&self.generated_at)) else {
            return false;
        };
        at <= made && made - at <= most
    }

    /// The answer is for `org`'s team `team`, by a view that is not too old, names each agent once, and stays within
    /// what a timeline holds.
    pub fn check(&self, org: &Id, team: &Id) -> Result<(), String> {
        if self.org != *org || self.team != *team {
            return Err("answered for another team".into());
        }
        if !self.is_within(&self.since, Duration::days(1)) {
            return Err("answered from a time that is not within a day before it".into());
        }
        let most = Duration::seconds(VIEW_AGE_SECONDS);
        if self
            .view_at
            .as_ref()
            .is_some_and(|at| !self.is_within(at, most))
        {
            return Err(format!(
                "answered by a view that is not of the {VIEW_AGE_SECONDS} seconds before it"
            ));
        }
        if self.agents.len() > AGENTS {
            return Err(format!("answered with more than {AGENTS} agents"));
        }
        let mut names = HashSet::new();
        for agent in &self.agents {
            let is_name = !agent.name.is_empty() && !has_hidden(&agent.name);
            if !is_name || !names.insert(&agent.name) {
                return Err("answered with a malformed name, or one name twice".into());
            }
            agent
                .check()
                .map_err(|what| format!("answered with {what}"))?;
        }
        Ok(())
    }
}

/// What has been counted of the steps of one agent so far.
#[derive(Default)]
struct Counted<'a> {
    ids: HashSet<&'a str>,
    spans: usize,
}

impl AgentTimeline {
    fn check(&self) -> Result<(), String> {
        if self.is_unreadable && !(self.steps.is_empty() && self.runs.is_empty()) {
            return Err("steps of an agent whose record cannot be read".into());
        }
        let mut counted = Counted::default();
        check_steps(&self.steps, 1, &mut counted)?;
        check_runs(&self.runs, &counted.ids)?;
        check_requests(&self.requests, &counted.ids)
    }
}

fn check_text(text: Option<&String>, limit: usize) -> Result<(), String> {
    match text {
        Some(text) if !is_line(text, limit) => {
            Err("a text that is not one line of its length".into())
        }
        _ => Ok(()),
    }
}

/// The id a reader is given: the session's and the step's or run's own, joined by a dot.
fn check_read_id(id: &str) -> Result<(), String> {
    let (session, own) = id.split_once('.').ok_or("a malformed id")?;
    check_id("session", session)?;
    check_id("part", own)
}

fn check_steps<'a>(
    steps: &'a [Step],
    deep: usize,
    counted: &mut Counted<'a>,
) -> Result<(), String> {
    for step in steps {
        if deep > DEPTH {
            return Err(format!("steps deeper than {DEPTH}"));
        }
        check_read_id(&step.id)?;
        if !counted.ids.insert(&step.id) {
            return Err("a step twice".into());
        }
        counted.spans += step.spans.len();
        let is_over = counted.ids.len() > STEPS
            || step.spans.len() > SPANS_OF_STEP
            || counted.spans > SPANS_OF_AGENT;
        if is_over {
            return Err("more steps or times than a timeline holds".into());
        }
        check_text(step.title.as_ref(), TITLE)?;
        check_text(step.reference.as_ref(), REF)?;
        check_text(step.line.as_ref(), LINE)?;
        check_steps(&step.steps, deep + 1, counted)?;
    }
    Ok(())
}

fn check_requests(requests: &[StepRequest], steps: &HashSet<&str>) -> Result<(), String> {
    if requests.len() > REQUESTS {
        return Err(format!("more than {REQUESTS} requests"));
    }
    let mut ids = HashSet::new();
    for request in requests {
        if !is_line(&request.id, LINE) || !ids.insert(&request.id) {
            return Err("a malformed request id, or one request twice".into());
        }
        if !steps.contains(request.step.as_str()) {
            return Err("a request of a step that is not given".into());
        }
    }
    Ok(())
}

fn check_runs(runs: &[BackgroundRun], steps: &HashSet<&str>) -> Result<(), String> {
    if runs.len() > RUNS {
        return Err(format!("more than {RUNS} runs"));
    }
    let mut ids = HashSet::new();
    for run in runs {
        check_read_id(&run.id)?;
        if !ids.insert(&run.id) {
            return Err("a run twice".into());
        }
        check_text(run.text.as_ref(), LINE)?;
        if run.outcome.is_some() && run.to.is_none() {
            return Err("an outcome of a run that goes on".into());
        }
        if run
            .step
            .as_ref()
            .is_some_and(|id| !steps.contains(id.as_str()))
        {
            return Err("a run of a step that is not given".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
