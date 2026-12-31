//! Folds changes, in the order of their `seq`, into what a session has so far.
use super::limits::is_over;
use super::state::{Folded, Held, Millis, Mood, Name, Node, Run};
use super::tree::{depth, drop_step, each, find, insert_after, walk};
use agency_proto::timeline::{NewStep, StepState, TimelineOp, DEPTH};
use std::collections::HashMap;

/// A change about an id that nothing has named yet waits, and applies as soon as the id is named. One still
/// waiting at the end is not kept.
pub(super) fn fold<'a>(mut folded: Folded, changes: impl IntoIterator<Item = &'a Held>) -> Folded {
    let mut waiting: HashMap<Name, Vec<&Held>> = HashMap::new();
    for held in changes {
        of_the_agent(&mut folded, held);
        if !of_the_steps(&mut folded, held) {
            if let Some(name) = waits_for(&held.change) {
                waiting.entry(name).or_default().push(held);
            }
        }
        // Only the changes that wait for what was just named are looked at again.
        while let Some(name) = folded.named.pop() {
            for held in waiting.remove(&name).unwrap_or_default() {
                of_the_steps(&mut folded, held);
            }
        }
    }
    folded
}

fn waits_for(change: &TimelineOp) -> Option<Name> {
    match change {
        TimelineOp::Start { id, .. }
        | TimelineOp::Done { id, .. }
        | TimelineOp::Block { id, .. }
        | TimelineOp::Split { id, .. } => Some(Name::Step(id.clone())),
        TimelineOp::Ran { id, .. } => Some(Name::Run(id.clone())),
        _ => None,
    }
}

/// The steps and runs a change is about. `running` names the runs that go on, which changes nothing of one that left.
pub(super) fn named_by(change: &TimelineOp) -> Vec<Name> {
    let step = |id: &String| Name::Step(id.clone());
    let new =
        |steps: &[NewStep]| -> Vec<Name> { steps.iter().map(|named| step(&named.id)).collect() };
    match change {
        TimelineOp::Plan { steps } => new(steps),
        TimelineOp::Split { id, steps } => {
            let mut names: Vec<Name> = new(steps);
            names.push(step(id));
            names
        }
        TimelineOp::Add { step: added, after } => {
            std::iter::once(&added.id).chain(after).map(step).collect()
        }
        TimelineOp::Start { id, .. }
        | TimelineOp::Done { id, .. }
        | TimelineOp::Block { id, .. }
        | TimelineOp::Drop { id } => vec![step(id)],
        TimelineOp::Run { id, .. } | TimelineOp::Ran { id, .. } => vec![Name::Run(id.clone())],
        TimelineOp::Running { .. }
        | TimelineOp::Begin
        | TimelineOp::End
        | TimelineOp::Wait { .. }
        | TimelineOp::Pause
        | TimelineOp::Resume
        | TimelineOp::Unknown => Vec::new(),
    }
}

/// Whether a change shows the agent at work, which `end`, `ran`, `running`, and `pause` do not.
pub(super) fn shows_work(change: &TimelineOp) -> bool {
    !matches!(
        change,
        TimelineOp::End
            | TimelineOp::Ran { .. }
            | TimelineOp::Running { .. }
            | TimelineOp::Pause
            | TimelineOp::Unknown
    )
}

/// What a change says of the agent, whatever steps it names.
fn of_the_agent(folded: &mut Folded, held: &Held) {
    let at = held.at;
    if held.change == TimelineOp::Begin {
        begin(folded);
    }
    if shows_work(&held.change) && !held.is_old {
        folded.ended = None;
        folded.last = Some(folded.last.map_or(at, |last| last.max(at)));
    }
    match &held.change {
        TimelineOp::End => end(folded, at),
        TimelineOp::Wait { reason } => {
            let waits = Mood::Waits {
                reason: reason.clone(),
                is_withheld: held.is_withheld,
            };
            turn(folded, waits, at);
        }
        TimelineOp::Pause => turn(folded, Mood::Pauses, at),
        TimelineOp::Resume | TimelineOp::Start { .. } => wake(folded, at),
        _ => {}
    }
}

fn end(folded: &mut Folded, at: Millis) {
    folded.ended = Some(at);
    stop(folded, at);
}

/// A session that begins or is taken up again does nothing yet: what it was doing when last heard of stops
/// there, so that the time it was away is not counted.
fn begin(folded: &mut Folded) {
    if let Some(last) = folded.last {
        stop(folded, last);
    }
}

fn stop(folded: &mut Folded, at: Millis) {
    folded.mood = Mood::Works;
    each(&mut folded.steps, &mut |step| step.stop(at));
    folded.runs.iter_mut().for_each(|run| run.end(at));
}

/// The agent's mood changes, and every step being done takes it on. A step that its session stopped is not being
/// done.
fn turn(folded: &mut Folded, mood: Mood, at: Millis) {
    let state = mood.doing();
    folded.mood = mood;
    each(&mut folded.steps, &mut |step| {
        let is_being_done = matches!(
            step.state,
            StepState::Doing | StepState::Waiting | StepState::Paused
        );
        if is_being_done && step.is_going_on() {
            step.move_to(state, at);
            step.changed_at = at;
        }
    });
}

fn wake(folded: &mut Folded, at: Millis) {
    if folded.mood != Mood::Works {
        turn(folded, Mood::Works, at);
    }
}

/// Applies what a change says of steps and runs. `false` when it names one the session does not have yet.
fn of_the_steps(folded: &mut Folded, held: &Held) -> bool {
    let at = held.at;
    match &held.change {
        TimelineOp::Plan { steps } => plan(folded, steps, held),
        TimelineOp::Add { step, after } => add(folded, step, after.as_deref(), held),
        TimelineOp::Split { id, steps } => return split(folded, id, steps, held),
        TimelineOp::Start { id, now } => {
            let state = folded.mood.doing();
            return of_step(folded, id, |step| start(step, state, now.as_ref(), held));
        }
        TimelineOp::Done { id, result } => {
            return of_step(folded, id, |step| {
                settle(step, StepState::Done, result.as_ref(), held)
            });
        }
        TimelineOp::Block { id, reason } => {
            return of_step(folded, id, |step| {
                settle(step, StepState::Blocked, reason.as_ref(), held)
            });
        }
        // Changes come in the order of `seq`: a drop that finds no step is not about one named later.
        TimelineOp::Drop { id } => {
            drop_step(&mut folded.steps, id, at);
        }
        TimelineOp::Run { id, text } => run(folded, id, text.as_ref(), at),
        TimelineOp::Ran { id, outcome } => {
            let Some(run) = folded.runs.iter_mut().find(|run| &run.id == id) else {
                return false;
            };
            run.end(at);
            // The first that says it counts, also of a run that had ended without a word.
            run.outcome = run.outcome.or(*outcome);
        }
        TimelineOp::Running { runs } => folded
            .runs
            .iter_mut()
            .filter(|run| !runs.contains(&run.id))
            .for_each(|run| run.end(at)),
        TimelineOp::Begin
        | TimelineOp::End
        | TimelineOp::Wait { .. }
        | TimelineOp::Pause
        | TimelineOp::Resume
        | TimelineOp::Unknown => {}
    }
    true
}

fn of_step(folded: &mut Folded, id: &str, apply: impl FnOnce(&mut Node)) -> bool {
    match find(&mut folded.steps, id) {
        Some(step) => {
            apply(step);
            true
        }
        None => folded.is_gone(id),
    }
}

/// `state` is that of a step being done: a start that waited for its step's name may find the agent waiting.
fn start(step: &mut Node, state: StepState, now: Option<&String>, held: &Held) {
    let moved = step.move_to(state, held.at);
    if moved || now.is_some() || held.is_withheld {
        step.line = now.cloned();
        step.is_line_withheld = now.is_none() && held.is_withheld;
    }
    step.changed_at = held.at;
}

/// The step is done or blocked, with the words that say how.
fn settle(step: &mut Node, state: StepState, line: Option<&String>, held: &Held) {
    step.move_to(state, held.at);
    step.line = line.cloned();
    step.is_line_withheld = line.is_none() && held.is_withheld;
    step.changed_at = held.at;
}

/// Gives a step the words and the state it is named with. Words that are left out keep those it had.
fn name(step: &mut Node, named: &NewStep, is_withheld: bool, mood: &Mood, at: Millis) {
    let mut changed = false;
    if named.title.is_some() && step.title != named.title {
        step.title.clone_from(&named.title);
        changed = true;
    }
    if named.reference.is_some() && step.reference != named.reference {
        step.reference.clone_from(&named.reference);
        changed = true;
    }
    if is_withheld || named.title.is_some() {
        step.is_named_withheld = is_withheld;
    }
    if state_as_named(step, named.state, mood, at) {
        step.line = None;
        step.is_line_withheld = false;
        changed = true;
    }
    if changed {
        step.changed_at = at;
    }
}

/// Whether naming the step moved it. A dropped step that is named again comes back.
fn state_as_named(step: &mut Node, named: Option<StepState>, mood: &Mood, at: Millis) -> bool {
    let target = match named {
        None if step.state == StepState::Dropped => StepState::Todo,
        None | Some(StepState::Dropped) => return false,
        Some(StepState::Doing | StepState::Waiting | StepState::Paused) => mood.doing(),
        Some(state) => state,
    };
    step.move_to(target, at)
}

/// A new step, unless it is one that left finished and is not named as work again.
fn make(folded: &mut Folded, named: &NewStep, is_withheld: bool, at: Millis) -> Option<Node> {
    let is_over = matches!(
        named.state,
        None | Some(StepState::Done | StepState::Dropped)
    );
    if is_over && folded.is_gone(&named.id) {
        return None;
    }
    folded.gone.retain(|gone| gone != &named.id);
    folded.named.push(Name::Step(named.id.clone()));
    let mut step = Node::new(&named.id, at);
    name(&mut step, named, is_withheld, &folded.mood, at);
    Some(step)
}

/// Whether the step was there already, and was named where it stands.
fn rename(folded: &mut Folded, named: &NewStep, is_withheld: bool, at: Millis) -> bool {
    let Some(step) = find(&mut folded.steps, &named.id) else {
        return false;
    };
    name(step, named, is_withheld, &folded.mood, at);
    true
}

/// The top steps in the order named. One still to do that is left out leaves; one begun or finished stays,
/// before them.
fn plan(folded: &mut Folded, steps: &[NewStep], held: &Held) {
    for named in steps {
        let is_withheld = held.is_withheld && named.title.is_none();
        if !rename(folded, named, is_withheld, held.at) {
            let step = make(folded, named, is_withheld, held.at);
            folded.steps.extend(step);
        }
    }
    let place = |id: &str| steps.iter().position(|named| named.id == id);
    folded
        .steps
        .retain(|step| place(&step.id).is_some() || step.is_begun());
    folded.steps.sort_by_key(|step| place(&step.id));
}

fn add(folded: &mut Folded, named: &NewStep, after: Option<&str>, held: &Held) {
    if rename(folded, named, held.is_withheld, held.at) {
        return;
    }
    let Some(step) = make(folded, named, held.is_withheld, held.at) else {
        return;
    };
    let unplaced = match after {
        Some(after) => insert_after(&mut folded.steps, after, step),
        None => Some(step),
    };
    folded.steps.extend(unplaced);
}

fn split(folded: &mut Folded, id: &str, steps: &[NewStep], held: &Held) -> bool {
    let Some(deep) = depth(&folded.steps, id) else {
        return folded.is_gone(id);
    };
    if deep >= DEPTH {
        return true;
    }
    for named in steps {
        let is_withheld = held.is_withheld && named.title.is_none();
        if rename(folded, named, is_withheld, held.at) {
            continue;
        }
        let step = make(folded, named, is_withheld, held.at);
        if let Some(whole) = find(&mut folded.steps, id) {
            whole.steps.extend(step);
        }
    }
    true
}

/// A run begins beside the step being done that changed last. One whose parts are all finished is not being done.
fn run(folded: &mut Folded, id: &str, text: Option<&String>, at: Millis) {
    if let Some(run) = folded.runs.iter_mut().find(|run| run.id == id) {
        if let Some(text) = text {
            run.text = Some(text.clone());
        }
        return;
    }
    let step = walk(&folded.steps)
        .into_iter()
        .filter(|step| {
            matches!(step.state, StepState::Doing | StepState::Waiting) && !is_over(step)
        })
        .max_by_key(|step| step.changed_at)
        .map(|step| step.id.clone());
    folded.named.push(Name::Run(id.into()));
    folded.runs.push(Run {
        id: id.into(),
        text: text.cloned(),
        step,
        from: at,
        to: None,
        outcome: None,
    });
}
