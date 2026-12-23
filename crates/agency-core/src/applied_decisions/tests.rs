use super::*;
use serde_json::{json, Value};

/// A message of a request's thread, and when it came.
#[derive(Clone, Copy)]
enum Message {
    /// The team wrote it.
    Team(&'static str),
    /// A member picked an option, or answered a request that has none.
    Decision(&'static str),
    /// A member sent words back with no option picked, on a request that has options.
    Comment(&'static str),
}
use Message::{Comment, Decision, Team};

/// A request raised at 08:00, with two options or none, and these thread messages.
fn request(has_options: bool, thread: &[Message]) -> Request {
    let thread: Vec<Value> = thread
        .iter()
        .map(|message| match *message {
            Team(at) => json!({ "from": "lead", "text": "and now?", "at": at }),
            Decision(at) => {
                let choice = has_options.then_some("a");
                json!({ "from": "owner", "text": "yes", "choice": choice, "by": "alice", "at": at })
            }
            Comment(at) => json!({ "from": "owner", "text": "why?", "by": "alice", "at": at }),
        })
        .collect();
    let options = if has_options {
        json!([
            { "key": "a", "text": "go", "isRecommended": false },
            { "key": "b", "text": "stop", "isRecommended": false },
        ])
    } else {
        json!([])
    };
    serde_json::from_value(json!({
        "id": "r-1", "kind": "question", "title": "t", "context": "c", "from": "lead",
        "createdAt": "2026-11-23T08:00:00Z", "blocks": [], "options": options,
        "thread": thread,
        "answerWith": { "kind": "answer", "target": "r-1" },
    }))
    .unwrap()
}

/// What a decision that picks an option on a request with options is given.
fn asked(thread: &[Message]) -> Option<String> {
    asked_at(&request(true, thread), Some("a"))
}

fn at(raw: &str) -> Option<String> {
    Some(raw.to_owned())
}

#[test]
fn a_request_no_one_decided_on_was_asked_when_it_was_raised() {
    let raised = at("2026-11-23T08:00:00Z");
    assert_eq!(asked(&[]), raised);
    // The team added to its own request before any answer.
    assert_eq!(asked(&[Team("2026-11-23T09:00:00Z")]), raised);
}

#[test]
fn a_request_that_came_back_was_asked_by_the_first_reply_after_the_last_decision() {
    let thread = [
        Decision("2026-11-23T09:00:00Z"),
        Team("2026-11-23T10:00:00Z"),
        Decision("2026-11-23T11:00:00Z"),
        Team("2026-11-23T12:00:00Z"),
        Team("2026-11-23T13:00:00Z"),
    ];
    assert_eq!(asked(&thread), at("2026-11-23T12:00:00Z"));
}

#[test]
fn a_comment_ends_no_wait_and_starts_none_again() {
    let comment = [
        Comment("2026-11-23T09:00:00Z"),
        Team("2026-11-23T10:00:00Z"),
    ];
    assert_eq!(asked(&comment), at("2026-11-23T08:00:00Z"));
    let after_a_decision = [
        Decision("2026-11-23T09:00:00Z"),
        Team("2026-11-23T10:00:00Z"),
        Comment("2026-11-23T11:00:00Z"),
        Team("2026-11-23T12:00:00Z"),
    ];
    assert_eq!(asked(&after_a_decision), at("2026-11-23T10:00:00Z"));
    // The comment's own line.
    assert_eq!(asked_at(&request(true, &[]), None), None);
}

#[test]
fn a_judgement_in_words_alone_decides_though_the_request_has_options() {
    let judged = |thread: &[Message]| {
        let mut pending = request(true, thread);
        pending.answer_with.kind = EnvelopeKind::Judge;
        asked_at(&pending, None)
    };
    assert_eq!(judged(&[]), at("2026-11-23T08:00:00Z"));
    // Words with no option picked were a judgement too, so what came back after them starts the next wait.
    let came_back = [
        Comment("2026-11-23T09:00:00Z"),
        Team("2026-11-23T10:00:00Z"),
    ];
    assert_eq!(judged(&came_back), at("2026-11-23T10:00:00Z"));
}

#[test]
fn words_on_a_request_without_options_are_its_decision() {
    assert_eq!(
        asked_at(&request(false, &[]), None),
        at("2026-11-23T08:00:00Z")
    );
    let answered = [
        Decision("2026-11-23T09:00:00Z"),
        Team("2026-11-23T10:00:00Z"),
    ];
    assert_eq!(
        asked_at(&request(false, &answered), None),
        at("2026-11-23T10:00:00Z")
    );
}

#[test]
fn a_decision_with_nothing_after_it_gives_no_time_to_count_from() {
    assert_eq!(asked(&[Decision("2026-11-23T09:00:00Z")]), None);
}
