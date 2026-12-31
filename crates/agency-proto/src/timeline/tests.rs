use super::*;
use proptest::prelude::*;
use serde_json::{json, Value};

const BATCH: &str = include_str!("../../../../testdata/timeline-batch.sample.json");
const TIMELINES: &str = include_str!("../../../../testdata/timelines.sample.json");

fn batch() -> TimelineBatch {
    serde_json::from_str(BATCH).unwrap()
}

fn round_trips<T: Serialize + for<'de> Deserialize<'de>>(sample: &str) {
    let parsed: T = serde_json::from_str(sample).unwrap();
    let again = serde_json::to_value(parsed).unwrap();
    assert_eq!(again, serde_json::from_str::<Value>(sample).unwrap());
    assert!(!sample.contains("null"), "an optional field is left out");
}

fn op(value: Value) -> TimelineOp {
    serde_json::from_value(value).unwrap()
}

fn change(op: Value) -> TimelineChange {
    let mut value = json!({"seq": 1, "at": "2026-11-24T11:00:00Z"});
    value
        .as_object_mut()
        .unwrap()
        .extend(op.as_object().unwrap().clone());
    serde_json::from_value(value).unwrap()
}

fn taken(value: Value) -> TimelineChange {
    change(value).taken(|_| false).unwrap()
}

/// The change as JSON, as a node would keep it.
fn kept(value: Value) -> Value {
    serde_json::to_value(taken(value)).unwrap()
}

#[test]
fn the_samples_round_trip() {
    round_trips::<TimelineBatch>(BATCH);
    round_trips::<Timelines>(TIMELINES);
}

#[test]
fn the_batch_holds_every_change_and_each_is_taken_as_it_is() {
    assert_eq!(batch().check(), Ok(()));
    let named: HashSet<String> = batch()
        .changes
        .iter()
        .map(|change| change["op"].as_str().unwrap().to_string())
        .collect();
    for wanted in [
        "begin", "end", "plan", "add", "split", "start", "done", "drop", "block", "wait", "pause",
        "resume", "run", "ran", "running",
    ] {
        assert!(named.contains(wanted), "{wanted}");
    }
    for (change, sent) in batch().read().zip(batch().changes) {
        let taken = change.unwrap().taken(|_| false).unwrap();
        assert_eq!(serde_json::to_value(taken).unwrap(), sent);
    }
}

#[test]
fn a_change_that_cannot_be_read_loses_no_other() {
    let sent = json!({"session": "s1", "changes": [
        {"seq": 1, "at": "2026-11-24T11:00:00Z", "op": "add", "step": {"id": "t1", "title": "Read"}},
        {"seq": 2, "at": "2026-11-24T11:00:01Z", "op": "start"},
        {"seq": 3, "at": "yesterday", "op": "start", "id": "t1"},
        {"seq": 4, "at": "2026-11-24T11:00:02Z", "op": "start", "id": "t1"},
    ]});
    let batch: TimelineBatch = serde_json::from_value(sent).unwrap();
    let readable: Vec<bool> = batch.read().map(|change| change.is_some()).collect();
    assert_eq!(readable, [true, false, false, true]);
}

#[test]
fn a_state_this_release_does_not_know_loses_no_step() {
    let plan = change(json!({"op": "plan", "steps": [
        {"id": "t1", "title": "Read", "state": "done"},
        {"id": "t2", "title": "Write", "state": "skipped"},
        {"id": "t3", "title": "Test", "state": 3},
    ]}));
    let TimelineOp::Plan { steps } = plan.op else {
        panic!("not a plan");
    };
    let states: Vec<Option<StepState>> = steps.iter().map(|step| step.state).collect();
    assert_eq!(states, [Some(StepState::Done), None, None]);
}

#[test]
fn an_outcome_this_release_does_not_know_loses_no_end_of_a_run() {
    let said = |outcome: Value| kept(json!({"op": "ran", "id": "r1", "outcome": outcome}));
    for known in ["succeeded", "failed", "stopped"] {
        assert_eq!(said(json!(known))["outcome"], known);
    }
    for other in [json!("lost"), json!("Failed"), json!(3), json!(null)] {
        let ran = said(other);
        assert_eq!((&ran["op"], &ran["id"]), (&json!("ran"), &json!("r1")));
        assert_eq!(ran.get("outcome"), None);
    }
}

#[test]
fn a_run_with_an_outcome_the_reader_does_not_know_is_kept_without_it() {
    let read = |outcome: Value| {
        let mut answer: Value = serde_json::from_str(TIMELINES).unwrap();
        answer["agents"][0]["runs"][0]["outcome"] = outcome;
        let answer: Timelines = serde_json::from_value(answer).unwrap();
        assert_eq!(answer.agents[0].runs.len(), 2);
        answer.agents[0].runs[0].outcome
    };
    assert_eq!(read(json!("stopped")), Some(RunOutcome::Stopped));
    assert_eq!(read(json!("lost")), None);
    assert_eq!(read(json!(null)), None);
}

#[test]
fn a_change_of_an_unknown_kind_parses_and_is_ignored() {
    let unknown = change(json!({"op": "teleport", "id": "t1"}));
    assert_eq!(unknown.op, TimelineOp::Unknown);
    assert_eq!(unknown.op.check(), Ok(()));
}

#[test]
fn a_text_that_breaks_a_rule_is_left_out_and_the_change_stays() {
    let done = |result: &str| kept(json!({"op": "done", "id": "t1", "result": result}));
    let fits = "x".repeat(LINE);
    assert_eq!(done(&fits)["result"], json!(fits));
    assert_eq!(done(&fits).get("isWithheld"), None);
    for bad in ["", "  ", "two\nlines", "a\u{202e}b", &"x".repeat(LINE + 1)] {
        let kept = done(bad);
        assert_eq!(kept.get("result"), None, "{bad:?}");
        assert_eq!(kept["isWithheld"], json!(true), "{bad:?}");
        assert_eq!(kept["op"], json!("done"));
    }
}

#[test]
fn every_text_of_every_change_is_judged() {
    let long = "x".repeat(LINE + 1);
    let step = json!({"id": "t1", "title": long, "ref": long});
    for sent in [
        json!({"op": "plan", "steps": [step]}),
        json!({"op": "add", "step": step}),
        json!({"op": "split", "id": "t0", "steps": [step]}),
        json!({"op": "start", "id": "t1", "now": long}),
        json!({"op": "done", "id": "t1", "result": long}),
        json!({"op": "block", "id": "t1", "reason": long}),
        json!({"op": "wait", "reason": long}),
        json!({"op": "run", "id": "r1", "text": long}),
    ] {
        let kept = kept(sent.clone());
        assert!(!kept.to_string().contains(&long), "{sent}");
        assert_eq!(kept["isWithheld"], json!(true), "{sent}");
    }
}

#[test]
fn a_title_and_a_ref_have_limits_of_their_own() {
    let add = |title: String, reference: String| {
        kept(json!({"op": "add", "step": {"id": "t1", "title": title, "ref": reference}}))
    };
    let whole = add("x".repeat(TITLE), "r".repeat(REF));
    assert_eq!(whole.get("isWithheld"), None);
    let over = add("x".repeat(TITLE + 1), "r".repeat(REF + 1));
    assert_eq!(over["step"], json!({"id": "t1"}));
}

#[test]
fn a_text_that_looks_secret_is_left_out_and_the_rest_stays() {
    let held = |sent: Value| change(sent).taken(|text| text.contains("token")).unwrap();
    let add = held(json!({"op": "add", "step": {"id": "t1", "title": "Read", "ref": "a token"}}));
    assert!(add.is_withheld);
    assert_eq!(
        add.op,
        op(json!({"op": "add", "step": {"id": "t1", "title": "Read"}}))
    );
    let start = held(json!({"op": "start", "id": "t1", "now": "a token"}));
    assert!(start.is_withheld);
    assert_eq!(start.op, op(json!({"op": "start", "id": "t1"})));
}

#[test]
fn a_step_or_a_run_named_without_words_says_that_they_were_withheld() {
    let step = json!({"id": "t1"});
    for sent in [
        json!({"op": "plan", "steps": [step]}),
        json!({"op": "add", "step": step}),
        json!({"op": "split", "id": "t0", "steps": [step]}),
        json!({"op": "run", "id": "r1"}),
    ] {
        assert!(taken(sent.clone()).is_withheld, "{sent}");
    }
    assert!(!taken(json!({"op": "start", "id": "t1"})).is_withheld);
}

proptest! {
    /// Whatever a harness sends as a line, the node keeps it only when it is one printable line within its
    /// limit, and says so when it does not.
    #[test]
    fn a_line_that_is_kept_is_printable_and_one_left_out_is_said(
        text in prop_oneof![
            "[a-z \\n\\r\\t\u{0}\u{7}\u{200b}\u{202e}\u{2028}é語]{0,12}",
            "[a-z]{190,210}",
        ],
    ) {
        let taken = change(json!({"op": "start", "id": "t1", "now": text})).taken(|_| false).unwrap();
        match taken.op {
            TimelineOp::Start { now: Some(now), .. } => {
                prop_assert_eq!(&now, &text);
                prop_assert!((1..=LINE).contains(&now.chars().count()));
                let hides = now
                    .chars()
                    .any(|c| c.is_control() || ['\u{200b}', '\u{202e}', '\u{2028}'].contains(&c));
                prop_assert!(!hides);
                prop_assert!(!taken.is_withheld);
            }
            _ => prop_assert!(taken.is_withheld),
        }
    }
}

#[test]
fn a_change_with_a_malformed_id_is_left_out_whole() {
    let step = json!({"id": "t1", "title": "Read"});
    for bad in ["", "T1", "t 1", &"a".repeat(65)] {
        let other = json!({"id": bad, "title": "Read"});
        for sent in [
            json!({"op": "plan", "steps": [other]}),
            json!({"op": "add", "step": other}),
            json!({"op": "add", "step": step, "after": bad}),
            json!({"op": "split", "id": bad, "steps": [step]}),
            json!({"op": "start", "id": bad}),
            json!({"op": "done", "id": bad}),
            json!({"op": "drop", "id": bad}),
            json!({"op": "block", "id": bad}),
            json!({"op": "run", "id": bad, "text": "Run"}),
            json!({"op": "ran", "id": bad}),
            json!({"op": "running", "runs": ["r1", bad]}),
        ] {
            assert!(change(sent.clone()).taken(|_| false).is_err(), "{sent}");
        }
    }
}

#[test]
fn a_step_is_named_once_and_is_not_made_of_itself() {
    let step = json!({"id": "t1", "title": "Read"});
    for sent in [
        json!({"op": "plan", "steps": [step, step]}),
        json!({"op": "split", "id": "t0", "steps": [step, step]}),
        json!({"op": "split", "id": "t1", "steps": [step]}),
    ] {
        assert!(op(sent.clone()).check().is_err(), "{sent}");
    }
}

#[test]
fn a_change_names_no_more_than_a_timeline_holds() {
    let plan = |count: usize| {
        let steps = (0..count)
            .map(|n| NewStep {
                id: format!("t{n}"),
                title: Some("Read".into()),
                reference: None,
                state: None,
            })
            .collect();
        TimelineOp::Plan { steps }.check()
    };
    assert_eq!(plan(STEPS), Ok(()));
    assert!(plan(STEPS + 1).is_err());
    let running = |count: usize| {
        let runs = (0..count).map(|n| format!("r{n}")).collect();
        TimelineOp::Running { runs }.check()
    };
    assert_eq!(running(RUNS), Ok(()));
    assert!(running(RUNS + 1).is_err());
}

#[test]
fn the_largest_plan_the_limits_allow_fits_a_batch() {
    let widest = |count: usize| "\u{20000}".repeat(count);
    let steps: Vec<Value> = (0..STEPS)
        .map(|n| {
            json!({"id": format!("{n:0>64}"), "title": widest(TITLE), "ref": widest(REF), "state": "dropped"})
        })
        .collect();
    let sent = json!({"session": "a".repeat(64), "changes": [
        {"seq": u64::MAX, "at": "2026-11-24T11:00:00.000Z", "isWithheld": true, "op": "plan", "steps": steps},
    ]});
    let text = sent.to_string();
    assert!(text.len() <= BATCH_BYTES, "{} bytes", text.len());
    let batch: TimelineBatch = serde_json::from_str(&text).unwrap();
    let plan = batch.read().next().unwrap().unwrap();
    assert_eq!(plan.op.check(), Ok(()));
}

#[test]
fn a_batch_of_too_many_changes_or_a_malformed_session_is_refused() {
    let mut full = batch();
    full.changes = vec![full.changes[0].clone(); CHANGES];
    assert_eq!(full.check(), Ok(()));
    full.changes.push(full.changes[0].clone());
    assert!(full.check().is_err());
    let mut named = batch();
    named.session = "A/B".into();
    assert!(named.check().is_err());
}
