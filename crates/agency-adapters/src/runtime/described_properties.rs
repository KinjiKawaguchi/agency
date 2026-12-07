//! Properties of when a team runtime is described again, over any times of calls, any ops they want, and any moment at
//! which the runtime starts to list the op:
//! - bounded: two describes of a team are at least `lacking_after` apart, so a runtime that truly lacks an op is not
//!   asked on every call for it;
//! - live: a call that wants an op the runtime lists by then gets a description that lists it, once the last describe
//!   is `lacking_after` old;
//! - quiet: a call that wants nothing the kept description lacks does not describe until it is `kept_for` old.
//!
//! Assumed: calls come in the order of their times, and a describe answers at once with what the runtime lists then (a
//! describe that does not answer stamps the time all the same, which
//! `a_describe_asked_by_one_call_is_not_asked_by_the_next` shows). The times are those `Descriptions` is given, so no
//! clock is read.
use super::*;
use proptest::prelude::*;

const OP: &str = "message";

fn description(listing: bool) -> Describe {
    let ops: &[&str] = if listing {
        &["describe", OP]
    } else {
        &["describe"]
    };
    Describe {
        runtimes: vec!["agency-runtime/1".into()],
        ops: ops.iter().map(|op| (*op).to_owned()).collect(),
        label: "App".into(),
        version: None,
        features: vec![],
    }
}

fn key() -> (Id, Id) {
    (
        Id::try_from("acme".to_owned()).unwrap(),
        Id::try_from("app".to_owned()).unwrap(),
    )
}

const AGAIN: DescribeAgain = DescribeAgain {
    kept_for: Duration::from_secs(300),
    lacking_after: Duration::from_secs(30),
};

/// A call: seconds after the one before, and whether it wants the op.
fn calls() -> impl Strategy<Value = Vec<(u64, bool)>> {
    proptest::collection::vec((0u64..90, any::<bool>()), 1..60)
}

/// Runs `calls` against a runtime that lists the op from second `lists_from` on. Gives, for each call, its second,
/// whether it described, and whether the description it used lists the op.
fn run(calls: &[(u64, bool)], lists_from: u64) -> Vec<(u64, bool, bool)> {
    let start = Instant::now();
    let descriptions = Descriptions {
        again: AGAIN,
        ..Descriptions::default()
    };
    let mut second = 0;
    let mut seen = vec![];
    for (after, wants) in calls {
        second += after;
        let now = start + Duration::from_secs(second);
        let wanted = |description: &Describe| !wants || description.supports(OP);
        let (described, used) = match descriptions.next(&key(), wanted, now).unwrap() {
            Next::Use(used) => (false, used),
            Next::Describe { .. } => {
                let answer = description(second >= lists_from);
                descriptions.keep(key(), answer.clone(), now).unwrap();
                (true, answer)
            }
        };
        seen.push((second, described, used.supports(OP)));
    }
    seen
}

proptest! {
    #[test]
    fn two_describes_of_a_team_are_at_least_lacking_after_apart(calls in calls(), lists_from in 0u64..3000) {
        let times: Vec<u64> = run(&calls, lists_from)
            .into_iter()
            .filter(|(_, described, _)| *described)
            .map(|(second, _, _)| second)
            .collect();
        for pair in times.windows(2) {
            prop_assert!(pair[1] - pair[0] >= AGAIN.lacking_after.as_secs(), "{:?}", times);
        }
    }

    #[test]
    fn a_call_for_an_op_the_runtime_lists_gets_it_once_the_last_describe_is_lacking_after_old(
        calls in calls(),
        lists_from in 0u64..3000,
    ) {
        let mut last_described = None;
        for (index, (second, described, lists)) in run(&calls, lists_from).into_iter().enumerate() {
            let is_due = last_described
                .is_none_or(|last| second >= last + AGAIN.lacking_after.as_secs());
            if calls[index].1 && second >= lists_from && is_due {
                prop_assert!(lists, "second {}: the runtime lists it since {}", second, lists_from);
            }
            if described {
                last_described = Some(second);
            }
        }
    }

    #[test]
    fn a_call_that_lacks_nothing_describes_only_when_what_is_kept_is_kept_for_old(calls in calls()) {
        let wants_nothing: Vec<(u64, bool)> = calls.iter().map(|(after, _)| (*after, false)).collect();
        let mut last_described: Option<u64> = None;
        for (second, described, _) in run(&wants_nothing, 0) {
            let is_old = last_described.is_none_or(|last| second >= last + AGAIN.kept_for.as_secs());
            prop_assert_eq!(described, is_old, "second {}", second);
            if described {
                last_described = Some(second);
            }
        }
    }
}

#[test]
fn a_describe_asked_by_one_call_is_not_asked_by_the_next() {
    let descriptions = Descriptions::default();
    let start = Instant::now();
    descriptions.keep(key(), description(false), start).unwrap();
    let later = start + descriptions.again.lacking_after;
    let lists = |description: &Describe| description.supports(OP);
    assert!(matches!(
        descriptions.next(&key(), lists, later),
        Some(Next::Describe { kept: Some(_) })
    ));
    // The first one's describe has not answered (or never does): the next call uses what is kept.
    assert!(matches!(
        descriptions.next(&key(), lists, later),
        Some(Next::Use(_))
    ));
}

#[test]
fn a_runtime_that_no_longer_speaks_the_version_is_forgotten() {
    let descriptions = Descriptions::default();
    let now = Instant::now();
    descriptions.keep(key(), description(true), now).unwrap();
    descriptions.forget(&key()).unwrap();
    assert!(matches!(
        descriptions.next(&key(), |_| true, now),
        Some(Next::Describe { kept: None })
    ));
}
