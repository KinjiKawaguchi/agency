use super::step_requests;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::timeline::{Step, StepRequest, StepState, REQUESTS};
use agency_proto::view::{AnswerWith, Request, RequestKind};
use agency_proto::{EnvelopeKind, Timestamp};
use proptest::prelude::*;
use serde_json::{json, Value};

fn minute(n: i64) -> String {
    let noon: OffsetDateTime = clock::parse("2026-11-24T12:00:00Z").unwrap();
    clock::format(noon + Duration::minutes(n))
}

/// A time of a step: its state from one minute after noon to another, or on.
fn span(state: &str, from: i64, to: Option<i64>) -> Value {
    let mut span = json!({"state": state, "from": minute(from)});
    if let Some(to) = to {
        span["to"] = minute(to).into();
    }
    span
}

fn step(id: &str, spans: Vec<Value>, under: Vec<Step>) -> Step {
    serde_json::from_value(json!({
        "id": id, "state": "doing", "isWithheld": false, "changedAt": minute(0), "isUnchanged": false,
        "spans": spans, "steps": under,
    }))
    .unwrap()
}

/// A request `from` raised `n` minutes after noon.
fn request(id: &str, from: &str, n: i64) -> Request {
    Request {
        id: id.into(),
        kind: RequestKind::Question,
        title: "Which one?".into(),
        context: String::new(),
        document: None,
        from: from.into(),
        to: None,
        created_at: Timestamp::parse(&minute(n)).unwrap(),
        issue: None,
        blocks: Vec::new(),
        options: Vec::new(),
        thread: None,
        explanation: None,
        answer_with: AnswerWith {
            kind: EnvelopeKind::Answer,
            target: id.into(),
        },
        waiting: None,
        via: None,
    }
}

/// The step `builder`'s request raised at minute `n` is given to, among `steps`.
fn at(steps: &[Step], n: i64) -> Option<String> {
    let linked = step_requests("builder", steps, &[request("r-1", "builder", n)]);
    linked.into_iter().next().map(|one| one.step)
}

#[test]
fn a_request_is_of_a_step_the_agent_was_at_when_it_raised_it() {
    for state in ["doing", "waiting", "blocked"] {
        let steps = [step("s1.t1", vec![span(state, 10, Some(20))], vec![])];
        assert_eq!(at(&steps, 10).as_deref(), Some("s1.t1"), "{state}: from");
        assert_eq!(at(&steps, 19).as_deref(), Some("s1.t1"), "{state}: within");
        assert_eq!(at(&steps, 9), None, "{state}: before");
        assert_eq!(at(&steps, 20), None, "{state}: at its end");
    }
    for state in ["todo", "paused", "done", "dropped"] {
        let steps = [step("s1.t1", vec![span(state, 10, None)], vec![])];
        assert_eq!(at(&steps, 15), None, "{state}");
    }
    let ongoing = [step("s1.t1", vec![span("doing", 10, None)], vec![])];
    assert_eq!(at(&ongoing, 500).as_deref(), Some("s1.t1"));
}

#[test]
fn a_request_is_of_the_deepest_step_under_way_and_of_two_as_deep_the_one_begun_last() {
    let doing = |from| vec![span("doing", from, None)];
    let part = step("s1.part", doing(1), vec![]);
    let whole = step("s1.whole", doing(1), vec![part]);
    let later = step("s2.later", doing(5), vec![]);
    let steps = [whole, later];
    assert_eq!(at(&steps, 10).as_deref(), Some("s1.part"));
    assert_eq!(at(&steps[1..], 10).as_deref(), Some("s2.later"));
    let two = [
        step("s9.early", doing(1), vec![]),
        step("s1.late", doing(2), vec![]),
    ];
    assert_eq!(at(&two, 10).as_deref(), Some("s1.late"));
}

#[test]
fn only_the_agents_own_requests_with_an_id_that_can_be_given_are_named_and_each_once() {
    let steps = [step("s1.t1", vec![span("doing", 0, None)], vec![])];
    let requests = [
        request("mine", "builder", 1),
        request("mine", "builder", 2),
        request("theirs", "reviewer", 1),
        request("two\nlines", "builder", 1),
        request("early", "builder", -1),
    ];
    let linked = step_requests("builder", &steps, &requests);
    let expected = StepRequest {
        id: "mine".into(),
        step: "s1.t1".into(),
    };
    assert_eq!(linked, [expected]);
}

/// The times of a step: any state, beginning and end.
fn any_spans() -> impl Strategy<Value = Vec<Value>> {
    let state = prop_oneof![
        Just("doing"),
        Just("waiting"),
        Just("blocked"),
        Just("paused"),
    ];
    let one = (state, 0_i64..30, proptest::option::of(1_i64..10))
        .prop_map(|(state, from, length)| span(state, from, length.map(|length| from + length)));
    proptest::collection::vec(one, 0..3)
}

/// Whether the times of `step` say the agent was at it `n` minutes after noon.
fn was_at(step: &Step, n: i64) -> bool {
    let at = minute(n);
    step.spans.iter().any(|span| {
        let is_at_it = !matches!(span.state, StepState::Paused);
        let is_before_end = span.to.as_ref().is_none_or(|to| at.as_str() < to.as_str());
        is_at_it && span.from.as_str() <= at.as_str() && is_before_end
    })
}

proptest! {
    /// Whatever times the steps have, a request is given to a step the agent was at when it raised it, never to a
    /// step over such a part, and is left out only when there is none.
    #[test]
    fn a_request_is_given_to_a_step_the_agent_was_at(
        parts in proptest::collection::vec((any_spans(), any_spans()), 1..6),
        n in 0_i64..40,
    ) {
        let steps: Vec<Step> = parts
            .into_iter()
            .enumerate()
            .map(|(index, (own, under))| {
                let part = step(&format!("s1.p{index}"), under, vec![]);
                step(&format!("s1.t{index}"), own, vec![part])
            })
            .collect();
        match at(&steps, n) {
            Some(id) => {
                let mut all = steps.iter().chain(steps.iter().flat_map(|step| &step.steps));
                let given = all.find(|step| step.id == id);
                prop_assert!(given.is_some_and(|step| was_at(step, n)), "{id}");
                let is_over_one = id.starts_with("s1.t") && steps.iter().any(|whole| was_at(&whole.steps[0], n));
                prop_assert!(!is_over_one, "{id} is over a part under way");
            }
            None => {
                let mut all = steps.iter().chain(steps.iter().flat_map(|step| &step.steps));
                prop_assert!(!all.any(|step| was_at(step, n)));
            }
        }
    }
}

#[test]
fn past_the_count_the_latest_raised_stay() {
    let steps = [step("s1.t1", vec![span("doing", 0, None)], vec![])];
    let count = i64::try_from(REQUESTS).unwrap();
    let requests: Vec<Request> = (0..=count)
        .map(|n| request(&format!("r-{n}"), "builder", n))
        .collect();
    let linked = step_requests("builder", &steps, &requests);
    assert_eq!(linked.len(), REQUESTS);
    assert_eq!(linked[0].id, format!("r-{count}"));
    assert!(linked.iter().all(|one| one.id != "r-0"));
}
