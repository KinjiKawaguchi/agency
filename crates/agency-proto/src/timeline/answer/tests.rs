use super::super::{
    AgentTimeline, BackgroundRun, RunOutcome, Step, StepRequest, StepSpan, Timelines,
};
use super::{
    AGENTS, DEPTH, LINE, REF, REQUESTS, RUNS, SPANS_OF_AGENT, SPANS_OF_STEP, STEPS, TITLE,
};
use crate::ids::Id;
use crate::timestamp::Timestamp;

const SAMPLE: &str = include_str!("../../../../../testdata/timelines.sample.json");

fn sample() -> Timelines {
    serde_json::from_str(SAMPLE).unwrap()
}

fn refused(answer: &Timelines) -> bool {
    let (org, team) = (Id::parse("acme").unwrap(), Id::parse("app").unwrap());
    answer.check(&org, &team).is_err()
}

/// The sample with its one agent changed by `change`.
fn with(change: impl FnOnce(&mut AgentTimeline)) -> Timelines {
    let mut answer = sample();
    change(&mut answer.agents[0]);
    answer
}

/// A step of the sample with no parts and no times, under the id `s1.<n>`.
fn step(n: usize) -> Step {
    let mut step = sample().agents[0].steps[0].clone();
    step.id = format!("s1.t{n}");
    step.spans = Vec::new();
    step.steps = Vec::new();
    step
}

fn steps(count: usize) -> AgentTimeline {
    AgentTimeline {
        name: "builder".into(),
        steps: (0..count).map(step).collect(),
        runs: Vec::new(),
        requests: Vec::new(),
        is_unreadable: false,
    }
}

fn request(id: &str, step: &str) -> StepRequest {
    StepRequest {
        id: id.into(),
        step: step.into(),
    }
}

/// One step inside another, `deep` of them.
fn nested(deep: usize) -> Step {
    (1..deep).rev().fold(step(deep), |under, n| {
        let mut over = step(n);
        over.steps = vec![under];
        over
    })
}

fn run(n: usize) -> BackgroundRun {
    let mut run = sample().agents[0].runs[1].clone();
    run.id = format!("s1.r{n}");
    run
}

fn spans(count: usize) -> Vec<StepSpan> {
    vec![sample().agents[0].steps[0].spans[0].clone(); count]
}

#[test]
fn the_sample_is_taken_for_its_own_org_and_team_only() {
    assert!(!refused(&sample()));
    for (org, team) in [("other", "app"), ("acme", "other")] {
        let mut answer = sample();
        answer.org = Id::parse(org).unwrap();
        answer.team = Id::parse(team).unwrap();
        assert!(refused(&answer), "{org}/{team}");
    }
}

/// The sample is made at 2026-11-24T11:45:00Z.
#[test]
fn an_answer_reaches_back_no_more_than_a_day_and_not_past_itself() {
    let from = |since: &str| {
        let mut answer = sample();
        answer.since = Timestamp::parse(since).unwrap();
        answer
    };
    assert!(!refused(&from("2026-11-23T11:45:00Z")));
    assert!(!refused(&from("2026-11-24T11:45:00Z")));
    assert!(refused(&from("2026-11-23T11:44:59Z")));
    assert!(refused(&from("2026-11-24T11:45:01Z")));
}

#[test]
fn an_answer_goes_by_a_view_of_the_five_minutes_before_it() {
    const OLDER: &str = include_str!("../../../../../testdata/timelines-older-view.sample.json");
    let shared: Timelines = serde_json::from_str(OLDER).unwrap();
    assert!(!refused(&shared));
    let written = serde_json::to_value(&shared).unwrap();
    assert_eq!(
        written,
        serde_json::from_str::<serde_json::Value>(OLDER).unwrap()
    );
    let at = |view_at: &str| Timelines {
        view_at: Some(Timestamp::parse(view_at).unwrap()),
        ..sample()
    };
    assert!(!refused(&at("2026-11-24T11:45:00Z")));
    assert!(!refused(&at("2026-11-24T11:40:00Z")));
    assert!(refused(&at("2026-11-24T11:39:59Z")));
    assert!(refused(&at("2026-11-24T11:45:01Z")));
}

/// A reader that knows no `viewAt` is given the answer it has always had while the view is read for it.
#[test]
fn an_answer_by_a_view_read_for_it_does_not_name_the_views_time() {
    assert_eq!(sample().view_at, None);
    assert!(!serde_json::to_string(&sample()).unwrap().contains("viewAt"));
}

#[test]
fn an_answer_names_each_agent_once_and_no_more_than_a_team_keeps() {
    let named = |name: &str| with(|agent| agent.name = name.into());
    assert!(refused(&named("")));
    assert!(refused(&named("a\u{202e}b")));
    let mut twice = sample();
    twice.agents.push(twice.agents[0].clone());
    assert!(refused(&twice));
    let many = |count: usize| {
        let mut answer = sample();
        answer.agents = (0..count)
            .map(|n| AgentTimeline {
                name: format!("agent{n}"),
                ..steps(0)
            })
            .collect();
        answer
    };
    assert!(!refused(&many(AGENTS)));
    assert!(refused(&many(AGENTS + 1)));
}

#[test]
fn an_agent_that_cannot_be_read_is_given_with_nothing() {
    let unreadable = |agent: AgentTimeline| {
        with(|one| {
            *one = agent;
            one.is_unreadable = true;
        })
    };
    assert!(!refused(&unreadable(steps(0))));
    assert!(refused(&unreadable(steps(1))));
    let mut running = steps(0);
    running.runs = vec![run(1)];
    assert!(refused(&unreadable(running)));
    let mut asking = steps(0);
    asking.requests = vec![request("r-1", "s1.t1")];
    assert!(refused(&unreadable(asking)));
}

#[test]
fn a_request_is_named_once_by_a_line_and_of_a_step_that_is_given() {
    let asked = |requests: Vec<StepRequest>| {
        with(|agent| {
            *agent = steps(1);
            agent.requests = requests;
        })
    };
    let many = |count| {
        asked(
            (0..count)
                .map(|n| request(&format!("r-{n}"), "s1.t0"))
                .collect(),
        )
    };
    assert!(!refused(&many(REQUESTS)));
    assert!(refused(&many(REQUESTS + 1)));
    assert!(refused(&asked(vec![
        request("r-1", "s1.t0"),
        request("r-1", "s1.t0")
    ])));
    assert!(refused(&asked(vec![request("two\nlines", "s1.t0")])));
    assert!(refused(&asked(vec![request("r-1", "s1.gone")])));
}

#[test]
fn steps_stand_so_deep_and_no_deeper() {
    let deep = |levels| {
        with(|agent| {
            *agent = AgentTimeline {
                steps: vec![nested(levels)],
                ..steps(0)
            }
        })
    };
    assert!(!refused(&deep(DEPTH)));
    assert!(refused(&deep(DEPTH + 1)));
}

#[test]
fn an_agent_has_so_many_steps_each_under_an_id_of_its_own() {
    let many = |count| with(|agent| *agent = steps(count));
    assert!(!refused(&many(STEPS)));
    assert!(refused(&many(STEPS + 1)));
    let mut twice = steps(2);
    twice.steps[1].id = twice.steps[0].id.clone();
    assert!(refused(&with(|agent| *agent = twice)));
    for id in ["t1", "S1.t1", "s1.T1", "s1.", ".t1"] {
        let mut one = steps(1);
        one.steps[0].id = id.into();
        assert!(refused(&with(|agent| *agent = one)), "{id}");
    }
}

#[test]
fn steps_have_so_many_times_one_by_one_and_together() {
    let timed = |counts: &[usize]| {
        let mut agent = steps(counts.len());
        for (step, &count) in agent.steps.iter_mut().zip(counts) {
            step.spans = spans(count);
        }
        with(|one| *one = agent)
    };
    assert!(!refused(&timed(&[SPANS_OF_STEP])));
    assert!(refused(&timed(&[SPANS_OF_STEP + 1])));
    let full = vec![SPANS_OF_STEP; SPANS_OF_AGENT / SPANS_OF_STEP];
    assert!(!refused(&timed(&full)));
    assert!(refused(&timed(&[full, vec![1]].concat())));
}

/// Puts a text into one of a step's fields.
type Put = fn(&mut Step, String);

#[test]
fn each_text_is_one_line_of_its_length() {
    let set: [(Put, usize); 3] = [
        (|step, text| step.title = Some(text), TITLE),
        (|step, text| step.reference = Some(text), REF),
        (|step, text| step.line = Some(text), LINE),
    ];
    for (put, limit) in set {
        let holding = |text: String| with(|agent| put(&mut agent.steps[0], text));
        assert!(!refused(&holding("x".repeat(limit))));
        assert!(refused(&holding("x".repeat(limit + 1))));
        assert!(refused(&holding("two\nlines".into())));
    }
    let said = |text: String| with(|agent| agent.runs[0].text = Some(text));
    assert!(!refused(&said("x".repeat(LINE))));
    assert!(refused(&said("x".repeat(LINE + 1))));
}

#[test]
fn an_agent_has_so_many_runs_each_once_and_of_a_step_that_is_given() {
    let many = |count| with(|agent| agent.runs = (0..count).map(run).collect());
    assert!(!refused(&many(RUNS)));
    assert!(refused(&many(RUNS + 1)));
    assert!(refused(&with(|agent| agent.runs = vec![run(1), run(1)])));
    assert!(refused(&with(|agent| agent.runs[0].id = "r1".into())));
    assert!(refused(&with(|agent| {
        agent.runs[0].step = Some("0a1b2c3d.gone".into());
    })));
}

#[test]
fn an_outcome_is_that_of_a_run_that_is_over() {
    let given = |to: bool, outcome| {
        with(|agent| {
            let run = &mut agent.runs[0];
            run.to = run.to.take().filter(|_| to);
            run.outcome = outcome;
        })
    };
    for outcome in [
        RunOutcome::Succeeded,
        RunOutcome::Failed,
        RunOutcome::Stopped,
    ] {
        assert!(!refused(&given(true, Some(outcome))));
        assert!(refused(&given(false, Some(outcome))));
    }
    assert!(!refused(&given(false, None)));
}
