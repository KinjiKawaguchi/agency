//! What a reader is given: each session as it stands at the time of the read, the current one last.
use super::fold::fold;
use super::limits::{age, remember, trim};
use super::state::{stamp, Folded, Millis, Mood, Node, Span, TimelineRecord, DAY, UNCHANGED};
use super::tree::{each, walk};
use agency_proto::timeline::{AgentTimeline, BackgroundRun, Step, StepSpan, StepState};
use std::collections::HashSet;

/// A session with every change applied, and when it ended if it did.
pub(super) struct Seen {
    pub session: String,
    pub folded: Folded,
    pub ended: Option<Millis>,
}

/// The sessions, the current one last: the one with the latest change that shows work, the id that sorts last
/// of two with the same time.
pub(super) fn sessions(record: &TimelineRecord) -> Vec<Seen> {
    let mut ordered: Vec<_> = record.sessions.iter().collect();
    ordered.sort_by(|a, b| (a.1.shown_last, a.0).cmp(&(b.1.shown_last, b.0)));
    ordered
        .iter()
        .enumerate()
        .map(|(index, (id, session))| {
            let folded = fold(session.kept.clone(), session.pending.values());
            let taken_over = ordered[index + 1..]
                .iter()
                .filter_map(|(_, later)| {
                    let first = later.shown_first?;
                    Some(first.max(session.shown_last.unwrap_or(first)))
                })
                .min();
            let ended = folded.ended.into_iter().chain(taken_over).min();
            Seen {
                session: (*id).clone(),
                folded,
                ended,
            }
        })
        .collect()
}

/// What a read at `now` leaves of the sessions: the ended ones stopped where they were left, and nothing that
/// ended before `since` or is over the counts.
pub(super) fn settle(seen: &mut [Seen], now: Millis, since: Millis) {
    for session in seen.iter_mut() {
        if let Some(ended) = session.ended {
            close(&mut session.folded, ended, now);
        }
        age(&mut session.folded, since);
    }
    let mut in_order: Vec<(&mut Folded, bool)> = seen
        .iter_mut()
        .map(|session| (&mut session.folded, session.ended.is_some()))
        .collect();
    trim(&mut in_order);
}

/// The unfinished steps of a session that ended stand where it left them, and leave a day later.
fn close(folded: &mut Folded, ended: Millis, now: Millis) {
    each(&mut folded.steps, &mut |step| step.stop(ended));
    folded.runs.iter_mut().for_each(|run| run.end(ended));
    folded.mood = Mood::Works;
    if now - ended >= DAY {
        let mut left = Vec::new();
        folded.steps = finished_only(std::mem::take(&mut folded.steps), &mut left);
        remember(folded, left.into_iter());
    }
}

/// The finished steps, and the unfinished ones that have a part not dropped among them. `left` takes the ids of
/// the dropped parts that go with the others.
fn finished_only(steps: Vec<Node>, left: &mut Vec<String>) -> Vec<Node> {
    steps
        .into_iter()
        .filter_map(|mut step| {
            step.steps = finished_only(std::mem::take(&mut step.steps), left);
            if step.is_finished() || step.steps.iter().any(Node::is_live) {
                return Some(step);
            }
            left.extend(walk(&step.steps).into_iter().map(|part| part.id.clone()));
            None
        })
        .collect()
}

pub(super) fn timeline(
    record: &TimelineRecord,
    name: &str,
    now: Millis,
    since: Millis,
) -> AgentTimeline {
    let mut seen = sessions(record);
    settle(&mut seen, now, since);
    let mut steps = Vec::new();
    let mut runs = Vec::new();
    for session in &seen {
        let of = |id: &str| format!("{}.{id}", session.session);
        let folded = &session.folded;
        steps.extend(
            folded
                .steps
                .iter()
                .map(|step| view(step, &folded.mood, &of, now)),
        );
        let given: HashSet<&str> = walk(&folded.steps)
            .into_iter()
            .map(|step| step.id.as_str())
            .collect();
        runs.extend(folded.runs.iter().map(|run| BackgroundRun {
            id: of(&run.id),
            text: run.text.clone(),
            step: run.step.as_deref().filter(|id| given.contains(id)).map(of),
            from: stamp(run.from),
            to: run.to.map(stamp),
            outcome: run.outcome,
        }));
    }
    AgentTimeline {
        name: name.into(),
        steps,
        runs,
        requests: Vec::new(),
        is_unreadable: false,
    }
}

/// The state of a step made of others: that of those not dropped.
fn state_of(step: &Node, under: &[Step]) -> StepState {
    let live: Vec<StepState> = under
        .iter()
        .map(|step| step.state)
        .filter(|state| *state != StepState::Dropped)
        .collect();
    if live.is_empty() || step.state == StepState::Dropped {
        return step.state;
    }
    if live.iter().all(|state| *state == StepState::Done) {
        return StepState::Done;
    }
    let is_any = |state: &StepState| live.contains(state);
    [
        StepState::Doing,
        StepState::Waiting,
        StepState::Blocked,
        StepState::Paused,
    ]
    .into_iter()
    .find(is_any)
    .unwrap_or_else(|| {
        if step.is_begun() {
            StepState::Doing
        } else {
            StepState::Todo
        }
    })
}

fn view(step: &Node, mood: &Mood, of: &impl Fn(&str) -> String, now: Millis) -> Step {
    let under: Vec<Step> = step
        .steps
        .iter()
        .map(|step| view(step, mood, of, now))
        .collect();
    let state = state_of(step, &under);
    let changed_at = step.latest();
    let (line, is_line_withheld) = match mood {
        Mood::Waits {
            reason,
            is_withheld,
        } if step.state == StepState::Waiting => (reason.clone(), *is_withheld),
        _ => (step.line.clone(), step.is_line_withheld),
    };
    let is_own_line = state == step.state;
    Step {
        id: of(&step.id),
        title: step.title.clone(),
        reference: step.reference.clone(),
        state,
        line: line.filter(|_| is_own_line),
        is_withheld: step.is_named_withheld || (is_own_line && is_line_withheld),
        changed_at: stamp(changed_at),
        is_unchanged: state == StepState::Doing && now - changed_at >= UNCHANGED,
        spans: spans_of(step),
        steps: under,
    }
}

fn spans_of(step: &Node) -> Vec<StepSpan> {
    let spans = if step.steps.is_empty() {
        step.spans.clone()
    } else {
        merged(&all_spans(step))
    };
    spans
        .into_iter()
        .map(|span| StepSpan {
            state: span.state,
            from: stamp(span.from),
            to: span.to.map(stamp),
        })
        .collect()
}

fn all_spans(step: &Node) -> Vec<Span> {
    let under = step.steps.iter().flat_map(all_spans);
    step.spans.iter().copied().chain(under).collect()
}

fn rank(state: StepState) -> u8 {
    match state {
        StepState::Doing => 4,
        StepState::Waiting => 3,
        StepState::Blocked => 2,
        StepState::Paused => 1,
        StepState::Todo | StepState::Done | StepState::Dropped => 0,
    }
}

/// One row of times from several: at each moment the state that ranks first.
fn merged(spans: &[Span]) -> Vec<Span> {
    let mut points: Vec<Millis> = spans
        .iter()
        .flat_map(|span| [Some(span.from), span.to])
        .flatten()
        .collect();
    points.sort_unstable();
    points.dedup();
    let mut row: Vec<Span> = Vec::new();
    for (index, &from) in points.iter().enumerate() {
        let to = points.get(index + 1).copied();
        let state = spans
            .iter()
            .filter(|span| span.from <= from)
            .filter(|span| span.to.is_none_or(|end| to.is_some_and(|to| end >= to)))
            .map(|span| span.state)
            .max_by_key(|state| rank(*state));
        let Some(state) = state else { continue };
        match row.last_mut() {
            Some(last) if last.state == state && last.to == Some(from) => last.to = to,
            _ => row.push(Span { state, from, to }),
        }
    }
    row
}
