//! What stays: across a session's end and a compact, after a day, and at the counts.
use super::*;
use crate::timeline::limits::GONE_OF_AGENT;

#[test]
fn a_step_that_stopped_with_its_session_does_not_take_on_a_later_wait() {
    let mut ops = vec![
        plan(&["t1", "t2"]),
        of("start", "t1"),
        only("end"),
        only("begin"),
        of("start", "t2"),
        only("wait"),
    ];
    let want = named(&[("s1.t1", StepState::Paused), ("s1.t2", StepState::Waiting)]);
    assert_eq!(states(&after(&ops)), want);
    ops.push(only("resume"));
    let want = named(&[("s1.t1", StepState::Paused), ("s1.t2", StepState::Doing)]);
    assert_eq!(states(&after(&ops)), want);
}

#[test]
fn a_step_started_again_stays_when_its_first_end_is_a_day_old() {
    let record = session(&[plan(&["t1"]), of("start", "t1"), of("done", "t1")]);
    let record = receive(record, "s1", 900, vec![change(9, 900, of("start", "t1"))]);
    let later = DAY_OF_MINUTES + 60;
    let want = named(&[("s1.t1", StepState::Doing)]);
    assert_eq!(states(&read(&record, later)), want);
    assert_eq!(states(&read(&record.compact(minute(later)), later)), want);
}

#[test]
fn a_step_with_a_new_part_stays_when_its_other_parts_ended_a_day_ago() {
    let record = session(&[add("t1"), split("t1", "a"), of("done", "a")]);
    let more = vec![
        change(9, 900, split("t1", "b")),
        change(10, 901, of("start", "b")),
    ];
    let record = receive(record, "s1", 900, more);
    let later = DAY_OF_MINUTES + 60;
    let before = states(&read(&record, later));
    assert_eq!(states(&read(&record.compact(minute(later)), later)), before);
    assert!(before.contains(&("s1.b".to_string(), StepState::Doing)));
}

#[test]
fn a_step_that_is_done_stays_while_a_part_of_it_is_unfinished() {
    let record = session(&[
        add("t1"),
        split("t1", "a"),
        of("start", "a"),
        of("done", "t1"),
    ]);
    let want = named(&[("s1.t1", StepState::Doing), ("s1.a", StepState::Doing)]);
    assert_eq!(states(&read(&record, 60)), want);
    assert_eq!(states(&read(&record, DAY_OF_MINUTES + 60)), want);
}

#[test]
fn a_drop_that_finds_no_step_takes_none_that_is_named_later() {
    let ops = [
        plan(&["t1", "t2"]),
        plan(&["t2"]),
        of("drop", "t1"),
        plan(&["t1", "t2"]),
    ];
    let want = named(&[("s1.t1", StepState::Todo), ("s1.t2", StepState::Todo)]);
    assert_eq!(states(&after(&ops)), want);
}

/// Taking changes and reading far past the count of times takes a bounded time. The bound leaves room for a slow
/// machine that runs other tests beside this one, and code whose time grows with the square of what is past the
/// count still takes many times as long.
#[test]
fn a_timeline_at_its_counts_is_taken_and_read_in_bounded_time() {
    let steps: Vec<Value> = (0..STEPS)
        .map(|n| json!({"id": format!("t{n}"), "title": "Step", "state": "doing"}))
        .collect();
    let turns = (0..200).flat_map(|_| [only("wait"), only("resume")]);
    let changes: Vec<Value> = std::iter::once(json!({"op": "plan", "steps": steps}))
        .chain(turns)
        .zip(1..)
        .map(|(op, seq)| change(seq, 0, op))
        .collect();
    let begun = std::time::Instant::now();
    let record = changes
        .chunks(100)
        .fold(TimelineRecord::default(), |record, batch| {
            receive(record, "s1", 0, batch.to_vec())
        });
    assert_eq!(states(&read(&record, 0)).len(), STEPS);
    assert!(begun.elapsed().as_secs() < 10, "{:?}", begun.elapsed());
}

#[test]
fn a_start_changes_no_other_step_that_is_being_done() {
    let timeline = after(&[plan(&["t1", "t2"]), of("start", "t1"), of("start", "t2")]);
    let changed: Vec<&str> = timeline
        .steps
        .iter()
        .map(|step| step.changed_at.as_str())
        .collect();
    assert_eq!(changed, ["2026-11-24T12:01:00Z", "2026-11-24T12:02:00Z"]);
}

#[test]
fn a_session_taken_up_again_does_nothing_until_it_says_so() {
    let record = session(&[add("t1"), of("start", "t1")]);
    let record = receive(record, "s1", 5, vec![change(3, 5, only("resume"))]);
    let record = receive(record, "s1", 30, vec![change(4, 30, only("begin"))]);
    let step = &read(&record, 30).steps[0];
    assert_eq!(step.state, StepState::Paused);
    let stopped = step.spans[0].to.as_ref().map(|to| to.as_str());
    assert_eq!(stopped, Some("2026-11-24T12:05:00Z"));
}

#[test]
fn a_step_being_done_stays_when_its_only_part_was_given_up() {
    let record = session(&[
        add("t1"),
        of("start", "t1"),
        split("t1", "a"),
        of("start", "a"),
        of("drop", "a"),
    ]);
    let want = named(&[("s1.t1", StepState::Doing), ("s1.a", StepState::Dropped)]);
    assert_eq!(states(&read(&record, 60)), want);
    assert_eq!(states(&read(&record, DAY_OF_MINUTES + 60)), want);
}

#[test]
fn a_step_a_list_names_as_being_done_goes_on_after_a_pause() {
    let ops = [
        plan(&["t1"]),
        of("start", "t1"),
        only("end"),
        only("begin"),
        only("pause"),
        json!({"op": "plan", "steps": [{"id": "t1", "title": "Step", "state": "doing"}]}),
        only("resume"),
    ];
    assert_eq!(states(&after(&ops)), named(&[("s1.t1", StepState::Doing)]));
}

#[test]
fn a_finished_step_of_a_session_taken_up_again_does_not_come_back() {
    let record = session(&[plan(&["t1"]), of("done", "t1")]);
    let record = receive(record, "s2", 60, vec![change(1, 60, plan(&["x"]))]);
    let record = receive(record, "s2", 1800, vec![change(2, 1800, of("start", "x"))]);
    let again = json!({"op": "plan", "steps": [
        {"id": "t1", "title": "Step", "state": "done"},
        {"id": "t2", "title": "Step"},
    ]});
    let more = vec![change(8, 1860, only("begin")), change(9, 1860, again)];
    let record = receive(record, "s1", 1860, more);
    let shown = states(&read(&record, 1860));
    assert!(!shown.iter().any(|(id, _)| id == "s1.t1"), "{shown:?}");
}

#[test]
fn a_finished_step_that_a_later_list_names_reads_the_same_after_a_compact() {
    let record = session(&[plan(&["t1", "t2"]), split("t1", "a"), of("done", "a")]);
    // With the titles the steps have, so that naming them changes nothing of them.
    let list = json!({"op": "plan", "steps": [
        {"id": "t1", "title": "t1", "state": "todo"},
        {"id": "t2", "title": "t2"},
    ]});
    let record = receive(record, "s1", 900, vec![change(9, 900, list)]);
    let later = DAY_OF_MINUTES + 60;
    let compacted = record.clone().compact(minute(later));
    assert_eq!(
        states(&read(&compacted, later)),
        states(&read(&record, later))
    );
}

#[test]
fn a_run_named_again_after_its_end_reads_the_same_after_a_compact() {
    let run = || json!({"op": "run", "id": "r1", "text": "Run"});
    let record = session(&[add("t1"), run(), of("ran", "r1")]);
    let record = receive(record, "s1", 900, vec![change(9, 900, run())]);
    let later = DAY_OF_MINUTES + 60;
    let compacted = record.clone().compact(minute(later));
    assert_eq!(read(&compacted, later).runs, read(&record, later).runs);
}

/// Splitting a part that has left says the state of a step standing elsewhere, at this compact and after it.
#[test]
fn a_split_of_a_part_that_left_reads_the_same_after_a_compact() {
    let record = session(&[plan(&["t1", "t2"]), split("t1", "a"), of("done", "a")]);
    let more = json!({"op": "split", "id": "a", "steps": [{"id": "t2", "state": "done"}]});
    let record = receive(record, "s1", 900, vec![change(9, 900, more)]);
    let later = DAY_OF_MINUTES + 60;
    let compacted = record.clone().compact(minute(later));
    assert_eq!(
        states(&read(&compacted, later)),
        states(&read(&record, later))
    );
}

#[test]
fn a_step_added_after_one_that_left_keeps_its_place_after_a_compact() {
    let record = session(&[plan(&["t1", "t2"]), of("done", "t1")]);
    let more = json!({"op": "add", "step": {"id": "n", "title": "n"}, "after": "t1"});
    let record = receive(record, "s1", 900, vec![change(9, 900, more)]);
    let later = DAY_OF_MINUTES + 60;
    let compacted = record.clone().compact(minute(later));
    let want = named(&[("s1.n", StepState::Todo), ("s1.t2", StepState::Todo)]);
    assert_eq!(states(&read(&record, later)), want);
    assert_eq!(states(&read(&compacted, later)), want);
}

/// The newest closed time is that of the step the count of steps leaves out, and a change not folded yet names it.
#[test]
fn a_step_kept_only_for_a_change_to_come_takes_no_time_of_the_others() {
    let steps: Vec<Value> = (0..STEPS)
        .map(|n| {
            let state = if n == 0 { "todo" } else { "doing" };
            json!({"id": format!("t{n}"), "title": "Step", "state": state})
        })
        .collect();
    let mut ops = vec![json!({"op": "plan", "steps": steps})];
    ops.extend((0..6).flat_map(|_| [only("wait"), only("resume")]));
    ops.extend([of("start", "t0"), of("done", "t0")]);
    // As much waits as a session may, so that all above is folded in and what follows is not.
    ops.extend((0..PENDING).map(|_| json!({"op": "running", "runs": []})));
    ops.push(json!({"op": "add", "step": {"id": "new", "title": "Step"}, "after": "t0"}));
    let changes: Vec<Value> = ops
        .into_iter()
        .zip(1..)
        .map(|(op, seq)| change(seq, i64::try_from(seq.min(30)).unwrap(), op))
        .collect();
    let record = changes
        .chunks(100)
        .fold(TimelineRecord::default(), |record, batch| {
            receive(record, "s1", 30, batch.to_vec())
        });
    let timeline = read(&record, 30);
    let times: usize = all(&timeline.steps)
        .iter()
        .map(|step| step.spans.len())
        .sum();
    assert_eq!(times, SPANS);
}

#[test]
fn an_agent_remembers_so_many_ids_of_steps_that_left() {
    let steps: Vec<Value> = (0..STEPS)
        .map(|n| json!({"id": format!("t{n}"), "title": "Step", "state": "done"}))
        .collect();
    let list = json!({"op": "plan", "steps": steps});
    let record = (0..6i64).fold(TimelineRecord::default(), |record, n| {
        let at = n * 1500;
        let changes = vec![change(1, at, list.clone())];
        receive(record, &format!("s{n}"), at, changes)
    });
    let record = record.compact(minute(9000));
    let sessions: Vec<&str> = record.sessions.keys().map(String::as_str).collect();
    assert_eq!(sessions, ["s1", "s2", "s3", "s4", "s5"]);
    let ids = record
        .sessions
        .values()
        .map(|session| session.kept.gone.len());
    assert_eq!(ids.sum::<usize>(), GONE_OF_AGENT);
}

#[test]
fn a_session_remembers_its_steps_that_left_for_a_week() {
    let record = session(&[plan(&["t1"]), of("done", "t1")]);
    let record = receive(record, "s2", 1800, vec![change(1, 1800, plan(&["x"]))]);
    let week = 7 * DAY_OF_MINUTES;
    let within = record.clone().compact(minute(week - 60));
    assert!(within.sessions.contains_key("s1"));
    let after = record.compact(minute(week + 60));
    assert!(!after.sessions.contains_key("s1"));
}

#[test]
fn a_run_says_no_step_once_that_step_has_left() {
    let run = json!({"op": "run", "id": "r1", "text": "Run"});
    let record = session(&[add("t1"), of("start", "t1"), run, of("done", "t1")]);
    assert_eq!(read(&record, 60).runs[0].step.as_deref(), Some("s1.t1"));
    assert_eq!(read(&record, DAY_OF_MINUTES + 60).runs[0].step, None);
}

#[test]
fn a_run_begins_beside_no_step_whose_parts_are_all_done() {
    let run = json!({"op": "run", "id": "r1", "text": "Run"});
    let record = session(&[
        add("t1"),
        of("start", "t1"),
        split("t1", "a"),
        of("done", "a"),
        run,
    ]);
    assert_eq!(read(&record, 60).runs[0].step, None);
}

#[test]
fn an_unfinished_step_of_an_ended_session_leaves_with_its_dropped_parts() {
    let record = session(&[
        add("t1"),
        of("start", "t1"),
        split("t1", "a"),
        of("start", "a"),
        of("drop", "a"),
        only("end"),
    ]);
    let later = DAY_OF_MINUTES + 60;
    assert_eq!(states(&read(&record, later)), named(&[]));
    // The part has left too: splitting it off again as before does not bring it back.
    let again = vec![
        change(8, later, only("begin")),
        change(9, later, add("t1")),
        change(10, later, split("t1", "a")),
    ];
    let record = receive(record.compact(minute(later)), "s1", later, again);
    let want = named(&[("s1.t1", StepState::Todo)]);
    assert_eq!(states(&read(&record, later)), want);
}

/// The changes of a day or more: the minutes since the one before, what it does, and to which name.
fn any_days() -> impl Strategy<Value = Vec<(i64, u8, usize)>> {
    proptest::collection::vec((0i64..600, 0u8..13, 0usize..8), 1..24)
}

/// A list that names every step there has been, each with a state, and no words.
fn listed(steps: &[String], which: usize) -> Value {
    let states = ["todo", "doing", "done", "dropped"];
    let steps: Vec<Value> = steps
        .iter()
        .zip(which..)
        .map(|(id, at)| json!({"id": id, "state": states[at % states.len()]}))
        .collect();
    json!({"op": "plan", "steps": steps})
}

/// What a change of the kind `kind` does, told from what there is at the time: it is about a step or a run the
/// reader is given then, so that none waits for a name. A list names every step there has been, and a run is also
/// named again after it left.
fn does(
    kind: u8,
    which: usize,
    new: &str,
    shown: &AgentTimeline,
    named: &(Vec<String>, Vec<String>),
) -> Value {
    let pick = |ids: Vec<&String>| {
        let id = ids.get(which % ids.len().max(1))?;
        id.strip_prefix("s1.").or(Some(id)).map(String::from)
    };
    let step = pick(all(&shown.steps).iter().map(|step| &step.id).collect());
    let run = pick(shown.runs.iter().map(|run| &run.id).collect());
    let on = |op: &str| step.as_ref().map_or_else(|| add(new), |id| of(op, id));
    match kind {
        0 => add(new),
        1 => step.as_ref().map_or_else(|| add(new), |id| split(id, new)),
        2 => on("start"),
        3 => on("done"),
        4 => on("block"),
        5 => on("drop"),
        6 => only(["wait", "pause", "resume"][which % 3]),
        7 => only("begin"),
        8 => only("end"),
        9 => json!({"op": "run", "id": new, "text": "Run"}),
        10 => run.map_or_else(
            || only("resume"),
            |id| {
                let outcome = outcome_of(["r0", "r1", "r2", "r3"][which % 4]);
                json!({"op": "ran", "id": id, "outcome": outcome})
            },
        ),
        11 => pick(named.1.iter().collect()).map_or_else(
            || only("resume"),
            |id| json!({"op": "run", "id": id, "text": "Run"}),
        ),
        _ => listed(&named.0, which),
    }
}

/// One session's life, and when it was last heard of.
fn lived(changes: &[(i64, u8, usize)]) -> (TimelineRecord, i64) {
    let steps: Vec<String> = ["t0", "t1", "t2"].map(String::from).into();
    let mut named = (steps, Vec::new());
    let first = vec![change(1, 0, plan(&["t0", "t1", "t2"]))];
    let mut record = receive(TimelineRecord::default(), "s1", 0, first);
    let mut now = 0;
    for ((later, kind, which), seq) in changes.iter().zip(2..) {
        now += later;
        let new = format!("n{seq}");
        let op = does(*kind, *which, &new, &read(&record, now), &named);
        match kind {
            0 | 1 => named.0.push(new),
            9 => named.1.push(new),
            _ => {}
        }
        record = receive(record, "s1", now, vec![change(seq, now, op)]);
    }
    (record, now)
}

proptest! {
    /// What a node drops to keep less is nothing a read at that time would still give.
    #[test]
    fn a_read_is_the_same_before_and_after_a_compact(changes in any_days(), later in 0i64..1500) {
        let (record, now) = lived(&changes);
        let at = now + later;
        let compacted = record.clone().compact(minute(at));
        prop_assert_eq!(read(&compacted, at), read(&record, at));
    }
}
