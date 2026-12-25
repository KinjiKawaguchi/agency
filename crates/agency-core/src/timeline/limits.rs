//! How long and how much a node keeps of a timeline.
use super::fold::{fold, named_by};
use super::read::{sessions, settle, Seen};
use super::state::{Folded, Held, Millis, Name, Node, TimelineRecord, DAY};
use super::tree::{each, walk};
use agency_proto::timeline::{TimelineOp, RUNS, STEPS};
use std::collections::{BTreeMap, HashSet};

pub(super) const SPANS: usize = 1000;
/// The most changes not yet folded, a list counting as many as it names.
pub(super) const PENDING: usize = 2000;
/// The most ids of steps that left a session remembers.
const GONE: usize = STEPS;
/// The most ids an agent's sessions remember together.
pub(super) const GONE_OF_AGENT: usize = 5 * STEPS;

/// Removes what is more than a day old: a finished top step with all under it, a span, and an ended run. The
/// finished steps under an unfinished one stay with it.
pub(super) fn age(folded: &mut Folded, now: Millis) {
    let cutoff = now - DAY;
    let (old, kept): (Vec<Node>, Vec<Node>) = std::mem::take(&mut folded.steps)
        .into_iter()
        .partition(|step| is_over(step) && step.latest() < cutoff);
    folded.steps = kept;
    remember(folded, walk(&old).into_iter().map(|step| step.id.clone()));
    age_times(folded, cutoff, &HashSet::new());
}

/// Removes the old times and the old ended runs, but for the runs named in `named`.
fn age_times(folded: &mut Folded, cutoff: Millis, named: &HashSet<Name>) {
    each(&mut folded.steps, &mut |step| {
        step.spans
            .retain(|span| span.to.is_none_or(|to| to >= cutoff));
    });
    folded.runs.retain(|run| {
        run.to.is_none_or(|to| to >= cutoff) || named.contains(&Name::Run(run.id.clone()))
    });
}

pub(super) fn remember(folded: &mut Folded, ids: impl Iterator<Item = String>) {
    folded.gone.extend(ids);
    let beyond = folded.gone.len().saturating_sub(GONE);
    folded.gone.drain(..beyond);
}

/// Whether a step has nothing left to do: one made of others, when none of those not dropped has, whatever its own
/// state. With none of these, its own state says.
pub(super) fn is_over(step: &Node) -> bool {
    step.steps.iter().all(is_over) && (step.is_finished() || step.steps.iter().any(Node::is_live))
}

/// Keeps the counts an agent's timeline may have. `sessions` come oldest first, the current one last, each with
/// whether it ended. What is over a count is found once and removed together, so that the time this takes is
/// bounded by what there is.
pub(super) fn trim(sessions: &mut [(&mut Folded, bool)]) {
    trim_steps(sessions);
    trim_runs(sessions);
    trim_spans(sessions, &[]);
}

/// The top steps of ended sessions first, then the finished top steps changed longest ago, and last the newest
/// steps.
fn trim_steps(sessions: &mut [(&mut Folded, bool)]) {
    let count: usize = sessions
        .iter()
        .map(|(folded, _)| walk(&folded.steps).len())
        .sum();
    let mut over = count.saturating_sub(STEPS);
    if over == 0 {
        return;
    }
    let mut tops = Vec::new();
    for (at, (folded, is_ended)) in sessions.iter().enumerate() {
        for (index, step) in folded.steps.iter().enumerate() {
            let size = 1 + walk(&step.steps).len();
            if *is_ended {
                tops.push(((false, 0), at, index, size));
            } else if is_over(step) {
                tops.push(((true, step.latest()), at, index, size));
            }
        }
    }
    tops.sort_unstable();
    let mut leaving = HashSet::new();
    for (_, at, index, size) in tops {
        if over == 0 {
            break;
        }
        over = over.saturating_sub(size);
        leaving.insert((at, index));
    }
    for (at, (folded, _)) in sessions.iter_mut().enumerate() {
        let mut index = 0;
        folded.steps.retain(|_| {
            index += 1;
            !leaving.contains(&(at, index - 1))
        });
    }
    for (folded, _) in sessions.iter_mut().rev() {
        cut_from_end(&mut folded.steps, &mut over);
    }
}

fn cut_from_end(steps: &mut Vec<Node>, over: &mut usize) {
    while *over > 0 {
        let Some(last) = steps.last_mut() else {
            return;
        };
        cut_from_end(&mut last.steps, over);
        if *over > 0 {
            steps.pop();
            *over -= 1;
        }
    }
}

/// The runs that ended longest ago, those of ended sessions first; then the newest.
fn trim_runs(sessions: &mut [(&mut Folded, bool)]) {
    let count: usize = sessions.iter().map(|(folded, _)| folded.runs.len()).sum();
    let mut over = count.saturating_sub(RUNS);
    let mut ended = Vec::new();
    for (at, (folded, is_ended)) in sessions.iter().enumerate() {
        for (index, run) in folded.runs.iter().enumerate() {
            if let Some(to) = run.to {
                ended.push(((!is_ended, to), at, index));
            }
        }
    }
    ended.sort_unstable();
    let leaving: HashSet<(usize, usize)> = ended
        .into_iter()
        .take(over)
        .map(|(_, at, index)| (at, index))
        .collect();
    over -= leaving.len();
    for (at, (folded, _)) in sessions.iter_mut().enumerate() {
        let mut index = 0;
        folded.runs.retain(|_| {
            index += 1;
            !leaving.contains(&(at, index - 1))
        });
    }
    for (folded, _) in sessions.iter_mut().rev() {
        let cut = over.min(folded.runs.len());
        folded.runs.truncate(folded.runs.len() - cut);
        over -= cut;
    }
}

/// The closed spans that ended longest ago, those of ended sessions first. `unread` has, for each session, the ids
/// of the steps a reader is not given, whose times are not counted.
fn trim_spans(sessions: &mut [(&mut Folded, bool)], unread: &[HashSet<String>]) {
    let is_read = |at: usize, step: &Node| unread.get(at).is_none_or(|ids| !ids.contains(&step.id));
    let mut count: usize = 0;
    let mut closed = Vec::new();
    for (at, (folded, is_ended)) in sessions.iter().enumerate() {
        let steps = walk(&folded.steps).into_iter();
        for span in steps
            .filter(|step| is_read(at, step))
            .flat_map(|step| &step.spans)
        {
            if let Some(to) = span.to {
                closed.push((!is_ended, to, count));
            }
            count += 1;
        }
    }
    closed.sort_unstable();
    let leaving: HashSet<usize> = closed
        .into_iter()
        .take(count.saturating_sub(SPANS))
        .map(|(_, _, ordinal)| ordinal)
        .collect();
    let mut ordinal = 0;
    for (at, (folded, _)) in sessions.iter_mut().enumerate() {
        each(&mut folded.steps, &mut |step| {
            if !is_read(at, step) {
                return;
            }
            step.spans.retain(|_| {
                ordinal += 1;
                !leaving.contains(&(ordinal - 1))
            });
        });
    }
}

fn weight(held: &Held) -> usize {
    match &held.change {
        TimelineOp::Plan { steps } | TimelineOp::Split { steps, .. } => 1 + steps.len(),
        TimelineOp::Running { runs } => 1 + runs.len(),
        _ => 1,
    }
}

/// How many of each session's changes, from its lowest `seq` up, are to be folded in: those more than a day
/// old, and then, past the count, those of ended sessions first and the lowest `seq` first.
fn to_fold(record: &TimelineRecord, now: Millis) -> BTreeMap<String, usize> {
    let cutoff = now - DAY;
    let mut counts: BTreeMap<String, usize> = record
        .sessions
        .iter()
        .map(|(id, session)| {
            let old = session.pending.values().take_while(|held| held.at < cutoff);
            (id.clone(), old.count())
        })
        .collect();
    let mut held: usize = record
        .sessions
        .iter()
        .flat_map(|(id, session)| session.pending.values().skip(counts[id]))
        .map(weight)
        .sum();
    if held <= PENDING {
        return counts;
    }
    let ended: HashSet<String> = sessions(record)
        .into_iter()
        .filter(|seen| seen.ended.is_some())
        .map(|seen| seen.session)
        .collect();
    while held > PENDING {
        let next = record
            .sessions
            .iter()
            .filter_map(|(id, session)| {
                let (seq, change) = session.pending.iter().nth(counts[id])?;
                Some(((!ended.contains(id), *seq), id, weight(change)))
            })
            .min_by_key(|(order, _, _)| *order);
        let Some((_, id, weight)) = next else { break };
        *counts.entry(id.clone()).or_default() += 1;
        held -= weight;
    }
    counts
}

fn fold_in(mut record: TimelineRecord, now: Millis) -> TimelineRecord {
    for (id, count) in to_fold(&record, now) {
        let Some(session) = record.sessions.get_mut(&id) else {
            continue;
        };
        if count == 0 {
            continue;
        }
        let first_kept = session.pending.keys().nth(count).copied();
        let kept_back =
            first_kept.map_or_else(BTreeMap::new, |seq| session.pending.split_off(&seq));
        let folding = std::mem::replace(&mut session.pending, kept_back);
        session.folded_seq = folding.keys().next_back().copied();
        session.kept = fold(std::mem::take(&mut session.kept), folding.values());
    }
    record
}

/// The ids a session has with every change applied.
struct Had {
    steps: HashSet<String>,
    runs: HashSet<String>,
}

impl Had {
    fn of(folded: &Folded) -> Self {
        let steps = walk(&folded.steps).into_iter();
        Self {
            steps: steps.map(|step| step.id.clone()).collect(),
            runs: folded.runs.iter().map(|run| run.id.clone()).collect(),
        }
    }
}

fn without(steps: &mut Vec<Node>, leaving: &HashSet<&String>) {
    steps.retain(|step| !leaving.contains(&step.id));
    for step in steps {
        without(&mut step.steps, leaving);
    }
}

fn is_named(step: &Node, named: &HashSet<Name>) -> bool {
    named.contains(&Name::Step(step.id.clone()))
        || step.steps.iter().any(|part| is_named(part, named))
}

/// The ids of the top steps of `kept` that a change not folded yet names, or one under them, with all under them.
fn waited_for(kept: &Folded, named: &HashSet<Name>) -> HashSet<String> {
    let tops = kept.steps.iter().filter(|top| is_named(top, named));
    tops.flat_map(|top| walk(std::slice::from_ref(top)))
        .map(|step| step.id.clone())
        .collect()
}

/// Takes out of `kept` what a read no longer has for its age or the counts. That is judged with every change
/// applied, so that a step a later change takes up again stays. What a change not folded yet names stays too, so
/// that the change still finds it. Returns the ids of the steps that stay and that the read does not have.
fn let_go(
    kept: &mut Folded,
    had: &Had,
    read: &Folded,
    named: &HashSet<Name>,
    now: Millis,
) -> HashSet<String> {
    let has = Had::of(read);
    let waited = waited_for(kept, named);
    let leaving: HashSet<&String> = had
        .steps
        .difference(&has.steps)
        .filter(|id| !waited.contains(*id))
        .collect();
    without(&mut kept.steps, &leaving);
    let aged = read.gone.iter().filter(|id| leaving.contains(id));
    remember(kept, aged.cloned());
    kept.runs.retain(|run| {
        has.runs.contains(&run.id)
            || !had.runs.contains(&run.id)
            || named.contains(&Name::Run(run.id.clone()))
    });
    age_times(kept, now - DAY, named);
    waited.difference(&has.steps).cloned().collect()
}

/// Forgets the ids past the count an agent's sessions remember together, those of the session heard of longest ago
/// first.
fn forget(record: &mut TimelineRecord, oldest_first: &[Seen]) {
    let sessions = record.sessions.values();
    let count: usize = sessions.map(|session| session.kept.gone.len()).sum();
    let mut over = count.saturating_sub(GONE_OF_AGENT);
    for seen in oldest_first {
        if let Some(session) = record.sessions.get_mut(&seen.session) {
            let cut = over.min(session.kept.gone.len());
            session.kept.gone.drain(..cut);
            over -= cut;
        }
    }
}

/// The record without what it no longer keeps: changes folded in, what is old or over the counts, and sessions
/// that hold nothing and remember nothing.
pub(super) fn compact(record: TimelineRecord, now: Millis) -> TimelineRecord {
    let mut record = fold_in(record, now);
    let mut seen: Vec<Seen> = sessions(&record);
    let had: Vec<Had> = seen.iter().map(|seen| Had::of(&seen.folded)).collect();
    settle(&mut seen, now);
    let mut kept: Vec<(&str, Folded, bool)> = Vec::new();
    let mut unread = Vec::new();
    for (seen, had) in seen.iter().zip(&had) {
        if let Some(session) = record.sessions.get_mut(&seen.session) {
            let pending = session.pending.values();
            let named = pending.flat_map(|held| named_by(&held.change)).collect();
            let mut folded = std::mem::take(&mut session.kept);
            unread.push(let_go(&mut folded, had, &seen.folded, &named, now));
            kept.push((&seen.session, folded, seen.ended.is_some()));
        }
    }
    let mut in_order: Vec<(&mut Folded, bool)> = kept
        .iter_mut()
        .map(|(_, folded, is_ended)| (folded, *is_ended))
        .collect();
    trim_spans(&mut in_order, &unread);
    for (id, folded, _) in kept {
        if let Some(session) = record.sessions.get_mut(id) {
            session.kept = folded;
        }
    }
    forget(&mut record, &seen);
    let current = seen.last().map(|seen| &seen.session);
    record.sessions.retain(|id, session| {
        let holds_something = !session.pending.is_empty()
            || !session.kept.steps.is_empty()
            || !session.kept.runs.is_empty();
        holds_something || session.remembers(now) || current == Some(id)
    });
    record
}
