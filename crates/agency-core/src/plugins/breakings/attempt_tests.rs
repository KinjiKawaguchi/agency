//! A request's attempt: the steps `spec/rule-requests/RuleRequestWrite.tla` models (`Ask`, `Settle`, `Expire`,
//! `GiveUp`, `Restart`), each with the case its model's break stands for.
use super::*;
use crate::ports::NodeWriteError;
use agency_proto::agent_tools::Asked;
use agency_proto::clock::Duration;
use agency_proto::plugin::RuleState;
use agency_proto::runtime::RuntimeError;

fn rule() -> RuleOf {
    let id = |text: &str| Id::parse(text).expect("an id");
    RuleOf {
        org: id("acme"),
        unit: id("app"),
        plugin: id("deps"),
        rule: id("critical"),
    }
}

fn at(minutes: i64) -> OffsetDateTime {
    OffsetDateTime::UNIX_EPOCH + Duration::days(20_000) + Duration::minutes(minutes)
}

fn call(key: Option<&str>, title: &str) -> Option<RequestCall> {
    Some(RequestCall {
        write_id: key.map(String::from),
        words: RequestWords {
            title: title.into(),
            context: "The context.".into(),
        },
    })
}

/// A broken rule whose request is claimed at minute 0 under `key`, with the words "First".
fn claimed(key: Option<&str>) -> RuleBreakings {
    RuleBreakings::default()
        .observed(&rule(), RuleState::Broken, &[Action::Request], at(0))
        .claimed(&rule(), Action::Request, call(key, "First"), at(0))
}

fn step(record: &RuleBreakings) -> Step {
    record
        .breaking(&rule())
        .and_then(|one| one.step(Action::Request))
        .cloned()
        .expect("a request step")
}

fn error(status: u16) -> RuntimeError {
    RuntimeError {
        status,
        message: "no".into(),
    }
}

fn answered(status: u16) -> NodeWriteError {
    NodeWriteError::Answered(error(status))
}

#[test]
fn each_result_of_a_call_settles_as_the_protocol_says() {
    let first = |has_key| CallMade {
        has_key,
        is_resend: false,
    };
    let resend = CallMade {
        has_key: true,
        is_resend: true,
    };
    let filed = Ok(Asked { id: "r-1".into() });
    let not_run = NodeWriteError::NotRun(error(503));
    let not_listed = NodeWriteError::NotListed(error(409));
    let cases = [
        (filed, first(true), Outcome::Filed("r-1".into()), "filed"),
        (
            Err(answered(429)),
            first(true),
            Outcome::Refused429,
            "waited",
        ),
        (Err(answered(503)), first(false), Outcome::Retry, "waited"),
        (Err(not_run), first(false), Outcome::Retry, "waited"),
        (
            Err(NodeWriteError::NoAnswer),
            first(true),
            Outcome::Retry,
            "waited",
        ),
        (
            Err(NodeWriteError::NoAnswer),
            first(false),
            Outcome::Ended,
            "lost",
        ),
        (Err(answered(500)), first(false), Outcome::Ended, "lost"),
        (Err(answered(500)), first(true), Outcome::Retry, "waited"),
        (
            Err(answered(400)),
            first(true),
            Outcome::Ended,
            "refused: 400",
        ),
        (
            Err(answered(409)),
            first(true),
            Outcome::Ended,
            "refused: 409",
        ),
        (Err(answered(409)), resend, Outcome::Ended, "lost"),
        (
            Err(not_listed.clone()),
            first(true),
            Outcome::Ended,
            "refused: 409",
        ),
        (Err(not_listed), resend, Outcome::Ended, "lost"),
    ];
    for (result, made, outcome, said) in cases {
        let what = format!("{result:?} {made:?}");
        let (got, word) = outcome_of(result, made);
        assert_eq!(
            (got, word.to_string()),
            (outcome, said.to_owned()),
            "{what}"
        );
    }
}

/// `Ask` sends the kept words on a resend: a call under the same key never sends the words of now.
#[test]
fn a_call_made_again_sends_the_key_time_and_words_of_the_first_call() {
    let record = claimed(Some("w1"))
        .settled(&rule(), Action::Request, Outcome::Retry, at(0))
        .claimed(
            &rule(),
            Action::Request,
            call(Some("w2"), "Renamed"),
            at(15),
        );
    let kept = kept_call(&step(&record)).expect("a kept call");
    assert_eq!(kept, call(Some("w1"), "First").expect("a call"));
    let Step::Claimed { first_call_at, .. } = step(&record) else {
        panic!("claimed");
    };
    assert_eq!(first_call_at, Some(stamp(at(0))));
}

/// `Settle` of a 429 draws a new key: the next call is the first under it, with the words of then.
#[test]
fn a_429_clears_the_key_and_the_next_call_is_the_first_under_a_new_one() {
    let record = claimed(Some("w1")).settled(&rule(), Action::Request, Outcome::Refused429, at(0));
    assert_eq!(kept_call(&step(&record)), None);
    assert_eq!(
        step(&record),
        Step::Claimed {
            at: stamp(at(0)),
            write_id: None,
            first_call_at: None,
            words: None,
            retry_at: Some(stamp(at(15))),
        }
    );
    let record = record.claimed(
        &rule(),
        Action::Request,
        call(Some("w2"), "Renamed"),
        at(15),
    );
    assert_eq!(kept_call(&step(&record)), call(Some("w2"), "Renamed"));
    let Step::Claimed { first_call_at, .. } = step(&record) else {
        panic!("claimed");
    };
    assert_eq!(first_call_at, Some(stamp(at(15))));
}

/// `Expire`: the bound counts from the key's first call, never from a later one.
#[test]
fn a_key_is_sent_again_only_within_45_minutes_of_its_first_call() {
    let record = claimed(Some("w1"))
        .settled(&rule(), Action::Request, Outcome::Retry, at(0))
        .claimed(&rule(), Action::Request, call(Some("w1"), "First"), at(15))
        .settled(&rule(), Action::Request, Outcome::Retry, at(15));
    assert!(!is_past_resend(&step(&record), at(44)));
    assert!(is_past_resend(&step(&record), at(45)));
    let without_key = claimed(None).settled(&rule(), Action::Request, Outcome::Retry, at(0));
    assert!(!is_past_resend(&step(&without_key), at(600)));
}

/// `Restart`: a call in flight with a key is made again now, under it; without one it counts as taken.
#[test]
fn a_restart_makes_a_keyed_call_again_and_counts_one_without_a_key_as_lost() {
    let (record, lost) = claimed(Some("w1")).restarted(at(5));
    assert_eq!(lost, vec![]);
    let Step::Claimed { retry_at, .. } = step(&record) else {
        panic!("claimed");
    };
    assert_eq!(retry_at, Some(stamp(at(5))));
    assert_eq!(kept_call(&step(&record)), call(Some("w1"), "First"));

    let (record, lost) = claimed(None).restarted(at(5));
    assert_eq!(lost, vec![rule()]);
    assert_eq!(step(&record), Step::Done);
}

#[test]
fn a_restart_leaves_a_claim_that_waits_for_its_retry() {
    for outcome in [Outcome::Retry, Outcome::Refused429] {
        let record = claimed(None).settled(&rule(), Action::Request, outcome, at(0));
        let (after, lost) = record.clone().restarted(at(5));
        assert_eq!((after, lost), (record, vec![]));
    }
}

#[test]
fn the_record_keeps_the_first_call_and_its_words_and_reads_a_claim_without_them() {
    let record = claimed(Some("0123456789abcdef0123456789abcdef"));
    let text = serde_json::to_string(&record).expect("written");
    for field in [
        "\"writeId\"",
        "\"firstCallAt\"",
        "\"words\":{\"title\":\"First\"",
    ] {
        assert!(text.contains(field), "{field} in {text}");
    }
    assert!(
        !text.contains("write_id") && !text.contains("first_call_at"),
        "{text}"
    );
    let read: RuleBreakings = serde_json::from_str(&text).expect("read");
    assert_eq!(read, record);
    let older = text.replace(
        &format!(",\"firstCallAt\":\"{}\"", stamp(at(0)).as_str()),
        "",
    );
    let read: RuleBreakings = serde_json::from_str(&older).expect("read without the first call");
    assert!(matches!(
        step(&read),
        Step::Claimed {
            first_call_at: None,
            ..
        }
    ));
}
/// A resend that was not run (the runtime could not be described, or its command did not start) sent nothing: the
/// attempt keeps the key, words and time of its first call, so the 45 minutes still count from that call.
#[test]
fn a_resend_that_was_not_run_leaves_the_first_call_as_it_was() {
    let resend = claimed(Some("w1"))
        .settled(&rule(), Action::Request, Outcome::Retry, at(0))
        .claimed(
            &rule(),
            Action::Request,
            call(Some("w2"), "Renamed"),
            at(15),
        );
    let made = CallMade {
        has_key: true,
        is_resend: true,
    };
    let (outcome, said) = outcome_of(Err(NodeWriteError::NotRun(error(503))), made);
    assert_eq!((outcome.clone(), said), (Outcome::Retry, Said::Waited));
    let record = resend.settled(&rule(), Action::Request, outcome, at(15));
    let Step::Claimed { first_call_at, .. } = step(&record) else {
        panic!("claimed");
    };
    assert_eq!(first_call_at, Some(stamp(at(0))));
    assert_eq!(kept_call(&step(&record)), call(Some("w1"), "First"));
    assert!(!is_past_resend(&step(&record), at(44)));
    assert!(
        is_past_resend(&step(&record), at(46)),
        "counted from the first call, not the resend"
    );
}

#[test]
fn a_request_given_up_before_its_claim_is_done_and_counts_for_no_bound() {
    let record = RuleBreakings::default()
        .observed(&rule(), RuleState::Broken, &[Action::Request], at(0))
        .given_up(&rule(), Action::Request);
    assert_eq!(step(&record), Step::Done);
    assert_eq!((record.last.len(), record.notices.len()), (0, 0));
    let claimed = claimed(Some("w1"));
    assert_eq!(
        claimed.clone().given_up(&rule(), Action::Request),
        claimed,
        "a claim is settled, never given up"
    );
}

/// A request the node filed at minute 5, under the id `r-1`.
fn filed() -> RuleBreakings {
    claimed(Some("w1")).settled(
        &rule(),
        Action::Request,
        Outcome::Filed("r-1".into()),
        at(5),
    )
}

/// A view read at a time says a request no longer waits only if the request was filed before it: one filed while the
/// view was being read counts as waiting.
#[test]
fn a_request_is_gone_only_by_a_view_read_after_its_filing() {
    let one = filed().requests[0].clone();
    assert!(!one.filed_at_before(at(5)), "filed at the read's own time");
    assert!(one.filed_at_before(at(6)));
}

/// A request the team closed is no longer kept, and its time is counted for 24 hours.
#[test]
fn a_request_closed_by_the_team_is_dropped_and_counted_for_a_day() {
    let closed = filed().closed_by_team("r-1", at(6));
    assert!(closed.requests.is_empty());
    assert_eq!(closed.closed_by_team, vec![stamp(at(6))]);
    assert_eq!(
        closed
            .clone()
            .pruned(at(6 + 24 * 60 - 1))
            .closed_by_team
            .len(),
        1
    );
    assert!(closed.pruned(at(6 + 24 * 60)).closed_by_team.is_empty());
}

/// The record writes a filing time in whole seconds, and a view's read time has its fraction. A request filed 400 ms after
/// the view was read, in the same second, was not in that view; it still waits and is kept.
#[test]
fn a_request_filed_after_the_view_was_read_in_the_same_second_is_kept() {
    let read_at = at(5) + Duration::milliseconds(500);
    let filed_late = claimed(Some("w1")).settled(
        &rule(),
        Action::Request,
        Outcome::Filed("r-1".into()),
        at(5) + Duration::milliseconds(900),
    );
    assert!(
        !filed_late.requests[0].filed_at_before(read_at),
        "filed after the read"
    );
    let gone = |_: &FiledRequest| true;
    let is_gone = |one: &FiledRequest| one.filed_at_before(read_at) && gone(one);
    let kept: Vec<&FiledRequest> = filed_late
        .requests
        .iter()
        .filter(|one| !is_gone(one))
        .collect();
    assert_eq!(
        kept.len(),
        1,
        "a request filed after the view's read is kept"
    );
}
