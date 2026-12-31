use super::limits::{PENDING, SPANS};
use super::*;
use agency_proto::clock::{self, Duration};
use agency_proto::timeline::{Step, StepState, Timelines, RUNS, STEPS};
use agency_proto::view::Request;
use agency_proto::{Id, Timestamp};
use proptest::prelude::*;
use serde_json::{json, Value};
use std::collections::HashSet;

mod kept;
mod outcomes;

const BATCH: &str = include_str!("../../../../testdata/timeline-batch.sample.json");
const TIMELINES: &str = include_str!("../../../../testdata/timelines.sample.json");
const DAY_OF_MINUTES: i64 = 24 * 60;

fn minute(n: i64) -> OffsetDateTime {
    clock::parse("2026-11-24T12:00:00Z").unwrap() + Duration::minutes(n)
}

/// A change numbered `seq` of what happened `n` minutes after noon.
fn change(seq: u64, n: i64, op: Value) -> Value {
    let mut change = json!({"seq": seq, "at": clock::format(minute(n))});
    let fields = op.as_object().unwrap().clone();
    change.as_object_mut().unwrap().extend(fields);
    change
}

/// The record after `changes` of `session` arrive `n` minutes after noon.
fn receive(record: TimelineRecord, session: &str, n: i64, changes: Vec<Value>) -> TimelineRecord {
    let batch = json!({"session": session, "changes": changes});
    let batch: TimelineBatch = serde_json::from_value(batch).unwrap();
    record.receive(&batch, minute(n), |text| text.contains("secret"))
}

/// The record of one session whose changes happen a minute apart, from noon on.
fn session(ops: &[Value]) -> TimelineRecord {
    ops.iter()
        .zip(0..)
        .fold(TimelineRecord::default(), |record, (op, n)| {
            let seq = u64::try_from(n).unwrap() + 1;
            receive(record, "s1", n, vec![change(seq, n, op.clone())])
        })
}

/// What a read gives, which every test here also holds to the check a reader on another node makes of it.
fn read(record: &TimelineRecord, n: i64) -> AgentTimeline {
    let timeline = record.timeline("builder", minute(n));
    let answer = Timelines {
        org: Id::parse("acme").unwrap(),
        team: Id::parse("app").unwrap(),
        generated_at: Timestamp::parse(&clock::format(minute(n))).unwrap(),
        since: Timestamp::parse(&clock::format(minute(n - DAY_OF_MINUTES))).unwrap(),
        view_at: None,
        agents: vec![timeline.clone()],
    };
    assert_eq!(
        answer.check(&answer.org, &answer.team),
        Ok(()),
        "{timeline:?}"
    );
    timeline
}

fn after(ops: &[Value]) -> AgentTimeline {
    read(&session(ops), i64::try_from(ops.len()).unwrap())
}

fn add(id: &str) -> Value {
    json!({"op": "add", "step": {"id": id, "title": id}})
}

fn of(op: &str, id: &str) -> Value {
    json!({"op": op, "id": id})
}

fn only(op: &str) -> Value {
    json!({"op": op})
}

fn plan(ids: &[&str]) -> Value {
    let steps: Vec<Value> = ids
        .iter()
        .map(|id| json!({"id": id, "title": id}))
        .collect();
    json!({"op": "plan", "steps": steps})
}

fn all(steps: &[Step]) -> Vec<&Step> {
    steps
        .iter()
        .flat_map(|step| std::iter::once(step).chain(all(&step.steps)))
        .collect()
}

fn states(timeline: &AgentTimeline) -> Vec<(String, StepState)> {
    all(&timeline.steps)
        .iter()
        .map(|step| (step.id.clone(), step.state))
        .collect()
}

fn named(pairs: &[(&str, StepState)]) -> Vec<(String, StepState)> {
    pairs
        .iter()
        .map(|(id, state)| ((*id).to_string(), *state))
        .collect()
}

fn spans(step: &Step) -> Vec<StepState> {
    step.spans.iter().map(|span| span.state).collect()
}

#[test]
fn the_shared_batch_folds_into_the_shared_timeline() {
    let batch: TimelineBatch = serde_json::from_str(BATCH).unwrap();
    let at = clock::parse("2026-11-24T11:45:00Z").unwrap();
    let record = TimelineRecord::default().receive(&batch, at, |_| false);
    let mut timeline = record.timeline("builder", at);
    // The sample's request, raised while the step's part waited on something.
    let asked: Request = serde_json::from_value(json!({
        "id": "r-20261124-111400-a1b2", "kind": "question", "title": "Which one?", "context": "",
        "from": "builder", "createdAt": "2026-11-24T11:14:00Z", "blocks": [], "options": [],
        "answerWith": {"kind": "answer", "target": "r-20261124-111400-a1b2"},
    }))
    .unwrap();
    timeline.requests = link::step_requests("builder", &timeline.steps, &[asked]);
    let folded = serde_json::to_value(timeline).unwrap();
    let shared: Value = serde_json::from_str(TIMELINES).unwrap();
    assert_eq!(folded, shared["agents"][0], "{folded:#}");
}

#[test]
fn a_record_reads_back_as_it_was_written() {
    let batch: TimelineBatch = serde_json::from_str(BATCH).unwrap();
    let at = clock::parse("2026-11-24T11:45:00Z").unwrap();
    let record = TimelineRecord::default().receive(&batch, at, |_| false);
    let written = serde_json::to_string(&record).unwrap();
    let again: TimelineRecord = serde_json::from_str(&written).unwrap();
    assert_eq!(again, record);
}

#[test]
fn a_start_that_comes_before_its_step_applies_once_it_is_named() {
    let timeline = after(&[of("start", "t1"), add("t2"), add("t1")]);
    let want = named(&[("s1.t2", StepState::Todo), ("s1.t1", StepState::Doing)]);
    assert_eq!(states(&timeline), want);
}

#[test]
fn a_change_sent_again_counts_once_and_the_first_one_stays() {
    let record = session(&[add("t1")]);
    let record = receive(record, "s1", 1, vec![change(1, 1, add("t2"))]);
    assert_eq!(
        states(&read(&record, 1)),
        named(&[("s1.t1", StepState::Todo)])
    );
}

#[test]
fn a_change_of_an_unknown_kind_takes_no_seq() {
    let sent = vec![change(1, 0, only("teleport")), change(1, 0, add("t1"))];
    let record = receive(TimelineRecord::default(), "s1", 0, sent);
    assert_eq!(
        states(&read(&record, 0)),
        named(&[("s1.t1", StepState::Todo)])
    );
}

#[test]
fn a_step_that_stopped_with_its_session_waits_for_a_start_of_its_own() {
    let ops = [
        plan(&["t1", "t2"]),
        of("start", "t1"),
        only("end"),
        of("start", "t2"),
    ];
    let want = named(&[("s1.t1", StepState::Paused), ("s1.t2", StepState::Doing)]);
    assert_eq!(states(&after(&ops)), want);
}

#[test]
fn a_change_no_higher_than_the_last_folded_is_discarded() {
    let next_day = DAY_OF_MINUTES + 60;
    let record = receive(
        TimelineRecord::default(),
        "s1",
        0,
        vec![change(10, 0, add("t1"))],
    );
    let record = receive(
        record,
        "s1",
        next_day,
        vec![change(20, next_day, add("t2"))],
    );
    let late = vec![
        change(10, next_day, add("t3")),
        change(5, next_day, add("t4")),
    ];
    let record = receive(record, "s1", next_day, late);
    let ids: Vec<String> = states(&read(&record, next_day))
        .into_iter()
        .map(|s| s.0)
        .collect();
    assert_eq!(ids, ["s1.t1", "s1.t2"]);
}

#[test]
fn a_seq_more_than_a_day_ahead_of_the_clock_is_left_out() {
    let now = u64::try_from(minute(0).unix_timestamp() * 1000).unwrap();
    let day = 24 * 60 * 60 * 1000;
    let sent = vec![
        change(now + day, 0, add("t1")),
        change(now + day + 1, 0, add("t2")),
    ];
    let record = receive(TimelineRecord::default(), "s1", 0, sent);
    assert_eq!(
        states(&read(&record, 0)),
        named(&[("s1.t1", StepState::Todo)])
    );
}

#[test]
fn a_step_still_unnamed_when_its_change_is_folded_is_discarded() {
    let next_day = DAY_OF_MINUTES + 60;
    let record = session(&[of("start", "t1")]);
    let record = receive(record, "s1", next_day, vec![change(2, next_day, add("t1"))]);
    let timeline = read(&record, next_day);
    assert_eq!(states(&timeline), named(&[("s1.t1", StepState::Todo)]));
}

#[test]
fn a_list_sent_again_keeps_what_a_split_made() {
    let split = json!({"op": "split", "id": "t2", "steps": [{"id": "t2a", "title": "Part"}]});
    let timeline = after(&[plan(&["t1", "t2"]), split, plan(&["t1", "t2"])]);
    let want = named(&[
        ("s1.t1", StepState::Todo),
        ("s1.t2", StepState::Todo),
        ("s1.t2a", StepState::Todo),
    ]);
    assert_eq!(states(&timeline), want);
}

#[test]
fn a_list_orders_the_steps_and_keeps_only_what_it_names_or_was_begun() {
    let timeline = after(&[
        plan(&["t1", "t2", "t3", "t4"]),
        of("start", "t1"),
        of("done", "t2"),
        plan(&["t5", "t4"]),
    ]);
    let want = named(&[
        ("s1.t1", StepState::Doing),
        ("s1.t2", StepState::Done),
        ("s1.t5", StepState::Todo),
        ("s1.t4", StepState::Todo),
    ]);
    assert_eq!(states(&timeline), want);
}

#[test]
fn the_state_a_list_names_puts_right_a_change_that_was_lost() {
    let sent = json!({"op": "plan", "steps": [
        {"id": "t1", "title": "t1", "state": "done"},
        {"id": "t2", "title": "t2", "state": "doing"},
    ]});
    let timeline = after(&[plan(&["t1", "t2"]), sent.clone(), sent]);
    let want = named(&[("s1.t1", StepState::Done), ("s1.t2", StepState::Doing)]);
    assert_eq!(states(&timeline), want);
    assert_eq!(
        timeline.steps[1].changed_at.as_str(),
        "2026-11-24T12:01:00Z"
    );
}

#[test]
fn an_added_step_stands_after_the_one_named_and_does_not_move() {
    let beside = json!({"op": "add", "step": {"id": "t3", "title": "t3"}, "after": "t1"});
    let moved = json!({"op": "add", "step": {"id": "t2", "title": "Again"}, "after": "t3"});
    let timeline = after(&[add("t1"), add("t2"), beside, moved]);
    let ids: Vec<&str> = timeline.steps.iter().map(|step| step.id.as_str()).collect();
    assert_eq!(ids, ["s1.t1", "s1.t3", "s1.t2"]);
    assert_eq!(timeline.steps[2].title.as_deref(), Some("Again"));
}

#[test]
fn a_dropped_step_stays_only_when_begun_and_a_finished_one_stays_done() {
    let timeline = after(&[
        plan(&["t1", "t2", "t3"]),
        of("start", "t1"),
        of("done", "t3"),
        of("drop", "t1"),
        of("drop", "t2"),
        of("drop", "t3"),
    ]);
    let want = named(&[("s1.t1", StepState::Dropped), ("s1.t3", StepState::Done)]);
    assert_eq!(states(&timeline), want);
    assert_eq!(spans(&timeline.steps[0]), [StepState::Doing]);
    assert!(timeline.steps[0].spans[0].to.is_some());
}

#[test]
fn a_wait_and_a_pause_are_the_agents_and_end_with_work() {
    let wait = json!({"op": "wait", "reason": "A permission"});
    let now = json!({"op": "start", "id": "t1", "now": "Reading"});
    let mut ops = vec![plan(&["t1", "t2"]), now, wait];
    let waiting = after(&ops);
    assert_eq!(waiting.steps[0].state, StepState::Waiting);
    assert_eq!(waiting.steps[0].line.as_deref(), Some("A permission"));
    ops.push(only("resume"));
    let resumed = after(&ops);
    assert_eq!(resumed.steps[0].line.as_deref(), Some("Reading"));
    ops.push(only("pause"));
    assert_eq!(after(&ops).steps[0].state, StepState::Paused);
    ops.push(of("start", "t2"));
    let both = after(&ops);
    let want = named(&[("s1.t1", StepState::Doing), ("s1.t2", StepState::Doing)]);
    assert_eq!(states(&both), want);
    let want = [
        StepState::Doing,
        StepState::Waiting,
        StepState::Doing,
        StepState::Paused,
        StepState::Doing,
    ];
    assert_eq!(spans(&both.steps[0]), want);
}

#[test]
fn a_blocked_step_waits_for_a_start() {
    let block = json!({"op": "block", "id": "t1", "reason": "Read only"});
    let ops = [add("t1"), block, only("resume")];
    let blocked = after(&ops);
    assert_eq!(blocked.steps[0].state, StepState::Blocked);
    assert_eq!(blocked.steps[0].line.as_deref(), Some("Read only"));
}

#[test]
fn an_ended_session_leaves_its_steps_where_they_stood_and_then_they_leave() {
    let run = json!({"op": "run", "id": "r1", "text": "Tests"});
    let record = session(&[
        plan(&["t1", "t2", "t3"]),
        of("done", "t3"),
        of("start", "t1"),
        run,
        only("end"),
    ]);
    let soon = read(&record, 10);
    let want = named(&[
        ("s1.t1", StepState::Paused),
        ("s1.t2", StepState::Todo),
        ("s1.t3", StepState::Done),
    ]);
    assert_eq!(states(&soon), want);
    assert_eq!(soon.runs[0].step.as_deref(), Some("s1.t1"));
    assert!(soon.runs[0].to.is_some());
    let day_after_the_end = read(&record, 4 + DAY_OF_MINUTES);
    assert!(
        day_after_the_end.steps.is_empty(),
        "{:?}",
        states(&day_after_the_end)
    );
}

#[test]
fn a_finished_step_and_a_run_leave_a_day_later_and_an_unfinished_step_stays() {
    let run = json!({"op": "run", "id": "r1", "text": "Tests"});
    let ops = [plan(&["t1", "t2"]), of("done", "t1"), run, of("ran", "r1")];
    let record = session(&ops);
    assert_eq!(read(&record, DAY_OF_MINUTES).steps.len(), 2);
    let later = read(&record, DAY_OF_MINUTES + 10);
    assert_eq!(states(&later), named(&[("s1.t2", StepState::Todo)]));
    assert!(later.runs.is_empty());
}

#[test]
fn a_finished_step_that_left_with_age_does_not_come_back() {
    let next_day = DAY_OF_MINUTES + 60;
    let record = session(&[plan(&["t1", "t2"]), of("done", "t1")]);
    let record = record.compact(minute(next_day));
    let sent = json!({"op": "plan", "steps": [
        {"id": "t1", "title": "t1", "state": "done"},
        {"id": "t2", "title": "t2"},
    ]});
    let record = receive(record, "s1", next_day, vec![change(9, next_day, sent)]);
    let timeline = read(&record, next_day);
    assert_eq!(states(&timeline), named(&[("s1.t2", StepState::Todo)]));
}

#[test]
fn the_session_with_the_latest_work_is_the_current_one() {
    let record = session(&[add("t1"), of("start", "t1")]);
    let record = receive(record, "s2", 5, vec![change(1, 5, add("t1"))]);
    let late = vec![
        change(3, 6, only("pause")),
        change(4, 6, of("ran", "r1")),
        change(7, 6, json!({"op": "running", "runs": []})),
        change(8, 6, only("end")),
    ];
    let record = receive(record, "s1", 6, late);
    let want = named(&[("s1.t1", StepState::Paused), ("s2.t1", StepState::Todo)]);
    assert_eq!(states(&read(&record, 7)), want);
    let again = vec![
        change(9, 8, only("begin")),
        change(10, 8, of("start", "t1")),
    ];
    let record = receive(record, "s1", 8, again);
    let want = named(&[("s2.t1", StepState::Todo), ("s1.t1", StepState::Doing)]);
    assert_eq!(states(&read(&record, 9)), want);
}

#[test]
fn a_change_from_more_than_a_day_ago_does_not_take_the_current_sessions_place() {
    let record = receive(
        TimelineRecord::default(),
        "s2",
        0,
        vec![change(1, 0, add("t1")), change(2, 0, of("start", "t1"))],
    );
    let old = vec![change(1, -DAY_OF_MINUTES - 5, add("t1"))];
    let record = receive(record, "s1", 1, old);
    let want = named(&[("s1.t1", StepState::Todo), ("s2.t1", StepState::Doing)]);
    assert_eq!(states(&read(&record, 2)), want);
}

#[test]
fn a_change_from_more_than_a_day_ago_does_not_take_an_ended_session_up_again() {
    let record = session(&[add("t1"), of("start", "t1"), only("end")]);
    let old = vec![change(9, -DAY_OF_MINUTES - 5, of("start", "t1"))];
    let record = receive(record, "s1", 4, old);
    assert_eq!(read(&record, 5).steps[0].state, StepState::Paused);
}

#[test]
fn a_start_that_waited_for_its_step_finds_the_agent_as_it_is() {
    let timeline = after(&[of("start", "t1"), only("wait"), add("t1")]);
    assert_eq!(timeline.steps[0].state, StepState::Waiting);
}

#[test]
fn the_steps_of_a_session_that_ended_a_day_ago_are_not_kept() {
    let record = session(&[add("unfinished"), add("t2"), of("done", "t2"), only("end")]);
    let record = record.compact(minute(DAY_OF_MINUTES - 1));
    assert!(serde_json::to_string(&record)
        .unwrap()
        .contains("unfinished"));
    let record = record.compact(minute(DAY_OF_MINUTES + 3));
    assert!(!serde_json::to_string(&record)
        .unwrap()
        .contains("unfinished"));
}

#[test]
fn a_time_far_from_the_nodes_clock_counts_as_the_nodes() {
    for (sent, want) in [(5, "12:05"), (6, "12:00"), (-DAY_OF_MINUTES - 1, "12:00")] {
        let record = receive(
            TimelineRecord::default(),
            "s1",
            0,
            vec![change(1, sent, add("t1"))],
        );
        let changed = read(&record, 0).steps[0].changed_at.clone();
        assert_eq!(changed.as_str(), format!("2026-11-24T{want}:00Z"), "{sent}");
    }
}

#[test]
fn a_step_stands_at_most_four_deep() {
    let split = |whole: &str, part: &str| json!({"op": "split", "id": whole, "steps": [{"id": part, "title": part}]});
    let timeline = after(&[
        add("t1"),
        split("t1", "t2"),
        split("t2", "t3"),
        split("t3", "t4"),
        split("t4", "t5"),
        split("t5", "t6"),
    ]);
    let ids: Vec<String> = states(&timeline).into_iter().map(|step| step.0).collect();
    assert_eq!(ids, ["s1.t1", "s1.t2", "s1.t3", "s1.t4"]);
}

#[test]
fn a_step_named_again_without_words_keeps_those_it_had() {
    let first = json!({"op": "add", "step": {"id": "t1", "title": "Read", "ref": "app#1"}});
    let again = json!({"op": "plan", "steps": [{"id": "t1"}]});
    let timeline = after(&[first, again]);
    let step = &timeline.steps[0];
    assert_eq!(step.title.as_deref(), Some("Read"));
    assert_eq!(step.reference.as_deref(), Some("app#1"));
    assert!(step.is_withheld);
}

#[test]
fn a_text_that_looks_secret_is_not_kept() {
    let add = json!({"op": "add", "step": {"id": "t1", "title": "a secret"}});
    let record = session(&[add, json!({"op": "start", "id": "t1", "now": "a secret"})]);
    assert!(!serde_json::to_string(&record).unwrap().contains("a secret"));
    let step = &read(&record, 2).steps[0];
    assert_eq!((step.state, step.is_withheld), (StepState::Doing, true));
}

#[test]
fn a_step_made_of_others_takes_their_state_and_their_times() {
    let split = json!({"op": "split", "id": "t1", "steps": [
        {"id": "a", "title": "a"}, {"id": "b", "title": "b"},
    ]});
    let mut ops = vec![add("t1"), split, of("start", "a"), of("block", "b")];
    let timeline = after(&ops);
    assert_eq!(timeline.steps[0].state, StepState::Doing);
    assert_eq!(spans(&timeline.steps[0]), [StepState::Doing]);
    assert_eq!(
        timeline.steps[0].changed_at.as_str(),
        "2026-11-24T12:03:00Z"
    );
    ops.push(of("done", "a"));
    let timeline = after(&ops);
    assert_eq!(timeline.steps[0].state, StepState::Blocked);
    assert_eq!(
        spans(&timeline.steps[0]),
        [StepState::Doing, StepState::Blocked]
    );
    ops.push(of("done", "b"));
    assert_eq!(after(&ops).steps[0].state, StepState::Done);
}

#[test]
fn a_run_goes_on_until_it_is_no_longer_named_as_running() {
    let run = |id: &str| json!({"op": "run", "id": id, "text": id});
    let running = json!({"op": "running", "runs": ["r2"]});
    let timeline = after(&[run("r1"), run("r2"), running]);
    let open: Vec<bool> = timeline.runs.iter().map(|run| run.to.is_none()).collect();
    assert_eq!(open, [false, true]);
}

#[test]
fn a_step_being_done_is_unchanged_after_half_an_hour() {
    let record = session(&[add("t1"), of("start", "t1")]);
    assert!(!read(&record, 30).steps[0].is_unchanged);
    assert!(read(&record, 31).steps[0].is_unchanged);
    let record = session(&[add("t1")]);
    assert!(!read(&record, 60).steps[0].is_unchanged);
}

#[test]
fn past_the_count_of_steps_an_ended_sessions_leave_first() {
    let many = |prefix: &str, count: usize| {
        let ids: Vec<String> = (0..count).map(|n| format!("{prefix}{n}")).collect();
        plan(&ids.iter().map(String::as_str).collect::<Vec<_>>())
    };
    let record = receive(
        TimelineRecord::default(),
        "s1",
        0,
        vec![change(1, 0, many("a", 50))],
    );
    let record = receive(record, "s2", 1, vec![change(1, 1, many("b", STEPS))]);
    let ids: Vec<String> = states(&read(&record, 2))
        .into_iter()
        .map(|step| step.0)
        .collect();
    assert_eq!(ids.len(), STEPS);
    assert!(ids.iter().all(|id| id.starts_with("s2.")));
    let more = vec![change(2, 3, add("extra"))];
    let record = receive(record, "s2", 3, more);
    let ids: Vec<String> = states(&read(&record, 4))
        .into_iter()
        .map(|step| step.0)
        .collect();
    assert_eq!(ids.len(), STEPS);
    assert!(!ids.contains(&"s2.extra".to_string()));
}

#[test]
fn a_dropped_step_that_is_named_again_comes_back() {
    let timeline = after(&[
        add("t1"),
        of("start", "t1"),
        of("drop", "t1"),
        plan(&["t1"]),
    ]);
    assert_eq!(states(&timeline), named(&[("s1.t1", StepState::Todo)]));
}

#[test]
fn a_step_named_as_being_done_is_taken_up_again() {
    let sent = json!({"op": "plan", "steps": [{"id": "t1", "title": "t1", "state": "doing"}]});
    let timeline = after(&[add("t1"), of("start", "t1"), only("end"), sent]);
    assert_eq!(states(&timeline), named(&[("s1.t1", StepState::Doing)]));
}

#[test]
fn a_step_made_of_others_is_done_without_those_that_were_given_up() {
    let split = json!({"op": "split", "id": "t1", "steps": [
        {"id": "a", "title": "a"}, {"id": "b", "title": "b"},
    ]});
    let ops = [
        add("t1"),
        split,
        of("start", "a"),
        of("drop", "a"),
        of("done", "b"),
    ];
    assert_eq!(after(&ops).steps[0].state, StepState::Done);
}

#[test]
fn past_the_count_of_steps_the_oldest_finished_one_leaves() {
    let ids: Vec<String> = (0..STEPS).map(|n| format!("t{n}")).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let timeline = after(&[plan(&ids), of("done", "t7"), add("extra")]);
    let kept: Vec<String> = states(&timeline).into_iter().map(|step| step.0).collect();
    assert_eq!(kept.len(), STEPS);
    assert!(!kept.contains(&"s1.t7".to_string()));
    assert!(kept.contains(&"s1.extra".to_string()));
}

#[test]
fn past_their_counts_the_oldest_runs_and_spans_leave() {
    let runs = (0..=RUNS)
        .flat_map(|n| {
            let id = format!("r{n}");
            [
                json!({"op": "run", "id": id, "text": "Run"}),
                of("ran", &id),
            ]
        })
        .zip(1..)
        .map(|(op, seq)| change(seq, 0, op))
        .collect::<Vec<_>>();
    let mut record = TimelineRecord::default();
    for batch in runs.chunks(100) {
        record = receive(record, "s1", 0, batch.to_vec());
    }
    let ids: Vec<String> = read(&record, 0)
        .runs
        .into_iter()
        .map(|run| run.id)
        .collect();
    assert_eq!(ids.len(), RUNS);
    assert!(!ids.contains(&"s1.r0".to_string()));

    let turns = (0..SPANS)
        .flat_map(|_| [only("wait"), only("resume")])
        .zip(3..)
        .map(|(op, seq)| change(seq, 0, op))
        .collect::<Vec<_>>();
    let mut record = receive(
        TimelineRecord::default(),
        "s1",
        0,
        vec![change(1, 0, add("t1")), change(2, 0, of("start", "t1"))],
    );
    for batch in turns.chunks(100) {
        record = receive(record, "s1", 0, batch.to_vec());
    }
    assert_eq!(read(&record, 0).steps[0].spans.len(), SPANS);
}

#[test]
fn past_the_count_of_changes_the_lowest_are_folded_in() {
    let mut record = session(&[add("t1")]);
    for round in 0..PENDING / 100 + 1 {
        let first = u64::try_from(round * 100 + 2).unwrap();
        let batch = (first..first + 100)
            .map(|seq| change(seq, 0, of("start", "t1")))
            .collect();
        record = receive(record, "s1", 0, batch);
    }
    let pending = &record.sessions["s1"].pending;
    assert_eq!(pending.len(), PENDING);
    assert_eq!(read(&record, 0).steps[0].state, StepState::Doing);
}

#[test]
fn a_session_that_holds_nothing_is_not_kept() {
    let record = session(&[only("begin"), only("end")]);
    let record = record.compact(minute(2 * DAY_OF_MINUTES));
    assert_eq!(record.sessions.len(), 1, "the current session stays");
    let record = receive(record, "s2", 2 * DAY_OF_MINUTES, vec![]);
    let record = receive(
        record,
        "s2",
        2 * DAY_OF_MINUTES,
        vec![change(1, 2 * DAY_OF_MINUTES, add("t1"))],
    );
    let record = record.compact(minute(4 * DAY_OF_MINUTES));
    assert_eq!(record.sessions.keys().collect::<Vec<_>>(), ["s2"]);
}

/// An outcome told by a name, or one that no release knows.
fn outcome_of(name: &str) -> &'static str {
    match name.as_bytes()[1] {
        b'0' => "failed",
        b'1' => "succeeded",
        b'2' => "stopped",
        _ => "lost",
    }
}

fn any_op() -> impl Strategy<Value = Value> {
    let id = prop_oneof!["t[0-3]", "r[0-1]"];
    let kind = prop_oneof![
        Just("plan"),
        Just("add"),
        Just("split"),
        Just("start"),
        Just("done"),
        Just("drop"),
        Just("block"),
        Just("wait"),
        Just("pause"),
        Just("resume"),
        Just("run"),
        Just("ran"),
        Just("running"),
        Just("begin"),
        Just("end"),
    ];
    (kind, id.clone(), id).prop_map(|(kind, a, b)| match kind {
        "plan" => plan(&[&a]),
        "add" => json!({"op": kind, "step": {"id": a, "title": a}, "after": b}),
        "split" => json!({"op": kind, "id": a, "steps": [{"id": b, "title": b}]}),
        "run" => json!({"op": kind, "id": a, "text": a}),
        "running" => json!({"op": kind, "runs": [a]}),
        "ran" => json!({"op": kind, "id": a, "outcome": outcome_of(&b)}),
        _ => json!({"op": kind, "id": a}),
    })
}

fn arriving(order: &[(usize, Value)]) -> AgentTimeline {
    let record = order
        .iter()
        .fold(TimelineRecord::default(), |record, (n, op)| {
            let seq = u64::try_from(*n).unwrap() + 1;
            let sent = change(seq, i64::try_from(*n).unwrap(), op.clone());
            receive(record, "s1", 40, vec![sent])
        });
    read(&record, 40)
}

proptest! {
    /// Whatever order the changes of a session arrive in, a reader is given the same, no step or run id stands
    /// twice, and no step is deeper than four.
    #[test]
    fn any_order_of_arrival_gives_the_same_timeline(
        (ops, shuffled) in proptest::collection::vec(any_op(), 1..30).prop_flat_map(|ops| {
            let numbered: Vec<(usize, Value)> = ops.into_iter().enumerate().collect();
            (Just(numbered.clone()), Just(numbered).prop_shuffle())
        }),
    ) {
        let in_order = arriving(&ops);
        prop_assert_eq!(&arriving(&shuffled), &in_order);
        let ids: Vec<&str> = all(&in_order.steps).iter().map(|step| step.id.as_str()).collect();
        prop_assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len());
        let runs: HashSet<&str> = in_order.runs.iter().map(|run| run.id.as_str()).collect();
        prop_assert_eq!(runs.len(), in_order.runs.len());
        prop_assert!(in_order.runs.iter().all(|run| run.outcome.is_none() || run.to.is_some()));
        for step in &in_order.steps {
            prop_assert!(deepest(step) <= 4);
        }
    }
}

fn deepest(step: &Step) -> usize {
    1 + step.steps.iter().map(deepest).max().unwrap_or(0)
}
fn split(whole: &str, part: &str) -> Value {
    json!({"op": "split", "id": whole, "steps": [{"id": part, "title": part}]})
}
