use super::*;
use agency_proto::clock::Duration;
use agency_proto::plugin::RuleState;
use proptest::prelude::*;

fn id(text: &str) -> Id {
    Id::parse(text).expect("an id")
}

fn rule(unit: &str, name: &str) -> RuleOf {
    RuleOf {
        org: id("acme"),
        unit: id(unit),
        plugin: id("deps"),
        rule: id(name),
    }
}

fn at(minutes: i64) -> OffsetDateTime {
    OffsetDateTime::UNIX_EPOCH + Duration::days(20_000) + Duration::minutes(minutes)
}

const BOTH: [Action; 2] = [Action::Notify, Action::Request];

fn words(title: &str) -> RequestWords {
    RequestWords {
        title: title.into(),
        context: "The context.".into(),
    }
}

/// A request's first call under `key`, with the words "First".
fn call(key: Option<&str>) -> Option<RequestCall> {
    Some(RequestCall {
        write_id: key.map(String::from),
        words: words("First"),
    })
}

fn due_now(record: &RuleBreakings, minutes: i64) -> Vec<(RuleOf, Action)> {
    due(record, at(minutes), |_| true, BOUNDS)
        .into_iter()
        .map(|one| (one.rule, one.action))
        .collect()
}

#[test]
fn an_actions_word_is_its_name_in_on_broken() {
    for action in BOTH {
        let named = serde_json::to_value(action).expect("written");
        assert_eq!(named, action.word(), "{action:?}");
    }
}

#[test]
fn a_broken_rule_starts_a_breaking_whose_actions_are_due_once() {
    let app = rule("app", "outdated");
    let record = RuleBreakings::default().observed(&app, RuleState::Broken, &BOTH, at(0));
    assert_eq!(
        due_now(&record, 0),
        vec![
            (app.clone(), Action::Notify),
            (app.clone(), Action::Request)
        ]
    );
    let record = record
        .claimed(&app, Action::Notify, None, at(0))
        .claimed(&app, Action::Request, call(Some("w1")), at(0))
        .settled(&app, Action::Notify, Outcome::Told, at(0))
        .settled(&app, Action::Request, Outcome::Filed("r1".into()), at(0));
    // Read broken again, it is the same breaking: nothing is due.
    let record = record.observed(&app, RuleState::Broken, &BOTH, at(60));
    assert_eq!(due_now(&record, 60), vec![]);
    assert_eq!(record.requests.len(), 1);
}

#[test]
fn unknown_ends_nothing_and_ok_ends_the_breaking_and_closes_its_request() {
    let app = rule("app", "outdated");
    let record = RuleBreakings::default()
        .observed(&app, RuleState::Broken, &[Action::Request], at(0))
        .claimed(&app, Action::Request, call(None), at(0))
        .settled(&app, Action::Request, Outcome::Filed("r1".into()), at(0))
        .observed(&app, RuleState::Unknown, &[Action::Request], at(10));
    assert!(record.breaking(&app).is_some());
    let record = record.observed(&app, RuleState::Ok, &[Action::Request], at(20));
    assert!(record.breaking(&app).is_none());
    assert!(record.requests[0].to_close);
}

#[test]
fn a_request_filed_after_its_breaking_ended_is_still_the_nodes_and_to_close() {
    let app = rule("app", "outdated");
    let record = RuleBreakings::default()
        .observed(&app, RuleState::Broken, &BOTH, at(0))
        .claimed(&app, Action::Request, call(Some("w1")), at(0))
        // The rule is kept again while the runtime is asked: the claim stays, and the rule is not broken again yet.
        .observed(&app, RuleState::Ok, &BOTH, at(5))
        .observed(&app, RuleState::Broken, &BOTH, at(10));
    assert!(record.breaking(&app).is_some_and(|one| one.is_ended));
    assert_eq!(due_now(&record, 10), vec![]);
    let record = record.settled(&app, Action::Request, Outcome::Filed("r1".into()), at(11));
    assert!(record.breaking(&app).is_none());
    assert_eq!(record.requests.len(), 1);
    assert!(record.requests[0].to_close, "the node closes it");
}

/// A request filed for a breaking whose attachment still names `request` stays the owner's to answer: following the
/// attachment marks for closing only the requests of a breaking that no longer names it.
#[test]
fn a_filed_request_of_a_breaking_that_still_names_request_is_not_marked_to_close() {
    let (app, web) = (rule("app", "outdated"), rule("web", "outdated"));
    let filed = |record: RuleBreakings, rule: &RuleOf, id: &str| {
        record
            .observed(rule, RuleState::Broken, &BOTH, at(0))
            .claimed(rule, Action::Request, call(Some("w1")), at(0))
            .settled(rule, Action::Request, Outcome::Filed(id.into()), at(1))
    };
    let record = filed(filed(RuleBreakings::default(), &app, "r1"), &web, "r2").followed(|one| {
        match one.unit.as_str() {
            "app" => Some(BOTH.to_vec()),
            _ => Some(vec![Action::Notify]),
        }
    });
    let marked: Vec<(&str, bool)> = record
        .requests
        .iter()
        .map(|one| (one.id.as_str(), one.to_close))
        .collect();
    assert_eq!(marked, vec![("r1", false), ("r2", true)]);
}

#[test]
fn a_request_filed_for_a_claim_the_record_no_longer_holds_is_kept_to_be_closed() {
    let app = rule("app", "outdated");
    // The record was lost while the runtime was asked: no breaking.
    let record =
        RuleBreakings::default().settled(&app, Action::Request, Outcome::Filed("r1".into()), at(1));
    assert_eq!(record.requests.len(), 1);
    assert!(record.requests[0].to_close);
    // The attachment stopped naming `request` while it was asked: the breaking stays open for `notify`, and the claim
    // stays until it is settled, so the request it filed is the node's; the next follow has it closed.
    let unnamed = |_: &RuleOf| Some(vec![Action::Notify]);
    let record = RuleBreakings::default()
        .observed(&app, RuleState::Broken, &BOTH, at(0))
        .claimed(&app, Action::Request, call(Some("w1")), at(0))
        .followed(unnamed);
    assert!(matches!(
        record.breaking(&app).and_then(|one| one.step(Action::Request)),
        Some(Step::Claimed { write_id: Some(key), .. }) if key == "w1"
    ));
    let record = record
        .settled(&app, Action::Request, Outcome::Filed("r2".into()), at(1))
        .followed(unnamed);
    assert!(record.breaking(&app).is_some());
    assert_eq!(
        record
            .breaking(&app)
            .and_then(|one| one.step(Action::Request)),
        None,
        "settled, and not named: nothing more in this breaking"
    );
    let kept: Vec<(&str, bool)> = record
        .requests
        .iter()
        .map(|one| (one.id.as_str(), one.to_close))
        .collect();
    assert_eq!(kept, vec![("r2", true)]);
    // The same answer settled twice is one request.
    let again = record.settled(&app, Action::Request, Outcome::Filed("r2".into()), at(2));
    assert_eq!(again.requests.len(), 1);
}

#[test]
fn an_action_waits_24_hours_after_it_was_last_taken_for_the_rule_even_across_a_detach() {
    let app = rule("app", "outdated");
    let record = RuleBreakings::default()
        .observed(&app, RuleState::Broken, &[Action::Notify], at(0))
        .claimed(&app, Action::Notify, None, at(0))
        .settled(&app, Action::Notify, Outcome::Told, at(0))
        // The attachment is taken away and made again: the breaking ends, the time it was taken stays.
        .followed(|_| None)
        .observed(&app, RuleState::Broken, &[Action::Notify], at(30));
    assert_eq!(due_now(&record, 30), vec![]);
    assert_eq!(due_now(&record, 24 * 60 - 1), vec![]);
    assert_eq!(due_now(&record, 24 * 60), vec![(app, Action::Notify)]);
}

#[test]
fn a_failed_call_waits_and_is_made_again_with_its_first_write_id() {
    let app = rule("app", "outdated");
    let record = RuleBreakings::default()
        .observed(&app, RuleState::Broken, &[Action::Request], at(0))
        .claimed(&app, Action::Request, call(Some("w1")), at(0))
        .settled(&app, Action::Request, Outcome::Retry, at(0));
    assert_eq!(due_now(&record, 14), vec![]);
    let again = due(&record, at(15), |_| true, BOUNDS);
    assert!(again[0].is_retry);
    let record = record.claimed(&app, Action::Request, call(Some("w2")), at(15));
    let Some(Step::Claimed { write_id, .. }) = record
        .breaking(&app)
        .and_then(|one| one.step(Action::Request))
    else {
        panic!("claimed");
    };
    assert_eq!(write_id.as_deref(), Some("w1"));
}

#[test]
fn a_request_waits_while_the_rules_last_request_waits_and_a_close_that_fails_three_times_lets_it_go(
) {
    let app = rule("app", "outdated");
    let record = RuleBreakings::default()
        .observed(&app, RuleState::Broken, &[Action::Request], at(0))
        .claimed(&app, Action::Request, call(None), at(0))
        .settled(&app, Action::Request, Outcome::Filed("r1".into()), at(0))
        .observed(&app, RuleState::Ok, &[Action::Request], at(10))
        .observed(&app, RuleState::Broken, &[Action::Request], at(25 * 60));
    assert_eq!(due_now(&record, 25 * 60), vec![]);
    let record = record.close_failed("r1").close_failed("r1");
    assert_eq!(due_now(&record, 25 * 60), vec![]);
    let record = record.close_failed("r1");
    assert_eq!(due_now(&record, 25 * 60), vec![(app, Action::Request)]);
}

#[test]
fn the_node_bounds_hold_requests_by_team_and_in_all_and_notices() {
    let bounds = Bounds {
        per_team: 1,
        per_node: 2,
        notices: 1,
    };
    let rules = [
        rule("app", "a"),
        rule("app", "b"),
        rule("web", "a"),
        rule("ops", "a"),
    ];
    let record = rules.iter().fold(RuleBreakings::default(), |record, one| {
        record.observed(one, RuleState::Broken, &BOTH, at(0))
    });
    let found: Vec<(RuleOf, Action)> = due(&record, at(0), |_| true, bounds)
        .into_iter()
        .map(|one| (one.rule, one.action))
        .collect();
    assert_eq!(
        found,
        vec![
            (rules[0].clone(), Action::Notify),
            (rules[0].clone(), Action::Request),
            (rules[2].clone(), Action::Request),
        ]
    );
}

#[test]
fn a_request_claimed_and_not_settled_takes_its_teams_room() {
    let bounds = Bounds {
        per_team: 1,
        per_node: 2,
        notices: 2,
    };
    let (first, second) = (rule("app", "a"), rule("app", "b"));
    let record = RuleBreakings::default()
        .observed(&first, RuleState::Broken, &[Action::Request], at(0))
        .claimed(&first, Action::Request, call(Some("w1")), at(0))
        .observed(&second, RuleState::Broken, &[Action::Request], at(0));
    let found: Vec<(RuleOf, Action)> = due(&record, at(0), |_| true, bounds)
        .into_iter()
        .map(|one| (one.rule, one.action))
        .collect();
    assert_eq!(found, vec![], "app's one request is the claimed one");
}

#[test]
fn a_record_with_a_time_the_clock_cannot_read_is_not_read() {
    let record = RuleBreakings {
        notices: vec![Timestamp::parse("2026-12-08T00:00:00Z").expect("a time")],
        ..RuleBreakings::default()
    };
    let text = serde_json::to_string(&record).expect("written");
    assert!(serde_json::from_str::<RuleBreakings>(&text).is_ok());
    let changed = text.replace("2026-12-08", "2026-13-08");
    assert!(serde_json::from_str::<RuleBreakings>(&changed).is_err());
}

#[test]
fn a_claim_is_written_with_the_field_names_of_the_protocol_and_read_back() {
    let app = rule("app", "outdated");
    let record = RuleBreakings::default()
        .observed(&app, RuleState::Broken, &[Action::Request], at(0))
        .claimed(&app, Action::Request, call(Some("w1")), at(0))
        .settled(&app, Action::Request, Outcome::Retry, at(0));
    let text = serde_json::to_string(&record).unwrap();
    for field in [
        "\"step\":\"claimed\"",
        "\"writeId\":\"w1\"",
        "\"retryAt\"",
        "\"firstCallAt\"",
        "\"words\"",
    ] {
        assert!(text.contains(field), "{field} in {text}");
    }
    assert!(
        !text.contains("write_id") && !text.contains("retry_at") && !text.contains("first_call_at"),
        "{text}"
    );
    assert_eq!(
        serde_json::from_str::<RuleBreakings>(&text).unwrap(),
        record
    );
}

#[test]
fn a_claim_is_written_before_the_call_and_counts_at_once() {
    let app = rule("app", "outdated");
    let record = RuleBreakings::default()
        .observed(&app, RuleState::Broken, &BOTH, at(0))
        .claimed(&app, Action::Notify, None, at(3))
        .claimed(&app, Action::Request, call(Some("w1")), at(3));
    let breaking = record.breaking(&app).expect("open");
    let notify = Step::Claimed {
        at: stamp(at(3)),
        write_id: None,
        first_call_at: None,
        words: None,
        retry_at: None,
    };
    let request = Step::Claimed {
        at: stamp(at(3)),
        write_id: Some("w1".into()),
        first_call_at: Some(stamp(at(3))),
        words: Some(words("First")),
        retry_at: None,
    };
    assert_eq!(breaking.step(Action::Notify), Some(&notify));
    assert_eq!(breaking.step(Action::Request), Some(&request));
    assert_eq!(record.notices, vec![stamp(at(3))]);
    assert_eq!(record.last.len(), 2);
    assert!(record
        .last
        .iter()
        .all(|one| one.rule == app && one.at == stamp(at(3))));
}

#[test]
fn an_attachment_that_names_fewer_actions_ends_those_and_one_that_names_none_ends_the_breaking() {
    let (app, web) = (rule("app", "outdated"), rule("web", "outdated"));
    let record = RuleBreakings::default()
        .observed(&app, RuleState::Broken, &BOTH, at(0))
        .observed(&web, RuleState::Broken, &BOTH, at(0))
        .followed(|one| match one.unit.as_str() {
            "app" => Some(vec![Action::Request]),
            _ => Some(vec![]),
        });
    let breaking = record.breaking(&app).expect("still open");
    assert_eq!(breaking.step(Action::Notify), None);
    assert_eq!(breaking.step(Action::Request), Some(&Step::Waiting));
    assert!(record.breaking(&web).is_none());
}

/// A request that only waited is dropped when its action is no longer named, and naming it again starts nothing in
/// this breaking; a breaking left with no named action that has a step ends, keeping its claimed request to be settled.
#[test]
fn an_unnamed_request_that_waited_is_gone_for_the_breaking_and_one_with_no_named_step_ends() {
    let app = rule("app", "outdated");
    let notify_only = |_: &RuleOf| Some(vec![Action::Notify]);
    let record = RuleBreakings::default()
        .observed(&app, RuleState::Broken, &BOTH, at(0))
        .followed(notify_only)
        .followed(|_| Some(BOTH.to_vec()));
    let breaking = record.breaking(&app).expect("open for notify");
    assert_eq!(
        breaking.step(Action::Request),
        None,
        "named again, nothing starts"
    );
    let claimed = RuleBreakings::default()
        .observed(&app, RuleState::Broken, &BOTH, at(0))
        .claimed(&app, Action::Request, call(Some("w1")), at(0))
        .followed(notify_only);
    let ended = claimed.followed(|_| Some(vec![]));
    let breaking = ended.breaking(&app).expect("kept for its claim");
    assert!(
        breaking.is_ended,
        "no named action with a step: {breaking:?}"
    );
    assert!(matches!(
        breaking.step(Action::Request),
        Some(Step::Claimed { .. })
    ));
}

/// A claimed notice is dropped when the attachment stops naming notify: kept, it would be sent again at its retry
/// time after the owner took notify off. Only a claimed request is kept, for what the runtime may have filed.
#[test]
fn a_claimed_notice_is_gone_once_notify_is_no_longer_named() {
    let app = rule("app", "outdated");
    let record = RuleBreakings::default()
        .observed(&app, RuleState::Broken, &BOTH, at(0))
        .claimed(&app, Action::Notify, None, at(0))
        .followed(|_| Some(vec![Action::Request]));
    let breaking = record.breaking(&app).expect("open for request");
    assert_eq!(breaking.step(Action::Notify), None, "{breaking:?}");
    assert_eq!(breaking.step(Action::Request), Some(&Step::Waiting));
}

#[test]
fn an_answered_request_is_no_longer_kept_and_the_others_are() {
    let (app, web) = (rule("app", "outdated"), rule("web", "outdated"));
    let filed = |record: RuleBreakings, rule: &RuleOf, id: &str| {
        record
            .observed(rule, RuleState::Broken, &[Action::Request], at(0))
            .claimed(rule, Action::Request, call(None), at(0))
            .settled(rule, Action::Request, Outcome::Filed(id.into()), at(0))
    };
    let record =
        filed(filed(RuleBreakings::default(), &app, "r1"), &web, "r2").without_request("r1");
    let ids: Vec<&str> = record.requests.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(ids, vec!["r2"]);
}

#[test]
fn a_notice_counts_for_the_bound_for_24_hours() {
    let one_notice = Bounds {
        notices: 1,
        ..BOUNDS
    };
    let (app, web) = (rule("app", "outdated"), rule("web", "outdated"));
    let record = RuleBreakings::default()
        .observed(&app, RuleState::Broken, &[Action::Notify], at(0))
        .claimed(&app, Action::Notify, None, at(0))
        .settled(&app, Action::Notify, Outcome::Told, at(0))
        .observed(&web, RuleState::Broken, &[Action::Notify], at(5));
    let due_at = |minutes| due(&record, at(minutes), |_| true, one_notice).len();
    assert_eq!(due_at(24 * 60 - 1), 0);
    assert_eq!(due_at(24 * 60), 1);
}

#[test]
fn the_24_hours_of_an_action_hold_back_only_the_same_action_of_the_same_rule() {
    let (app, web) = (rule("app", "outdated"), rule("web", "outdated"));
    let record = RuleBreakings::default()
        .observed(&app, RuleState::Broken, &[Action::Notify], at(0))
        .claimed(&app, Action::Notify, None, at(0))
        .settled(&app, Action::Notify, Outcome::Told, at(0))
        .followed(|_| None)
        .observed(&app, RuleState::Broken, &[Action::Request], at(30))
        .observed(&web, RuleState::Broken, &[Action::Notify], at(30));
    assert_eq!(
        due_now(&record, 30),
        vec![(app, Action::Request), (web, Action::Notify)]
    );
}

#[test]
fn the_times_of_actions_and_notices_are_kept_24_hours() {
    let app = rule("app", "outdated");
    let record = RuleBreakings::default()
        .observed(&app, RuleState::Broken, &[Action::Notify], at(0))
        .claimed(&app, Action::Notify, None, at(0));
    let kept = record.clone().pruned(at(24 * 60 - 1));
    assert_eq!((kept.last.len(), kept.notices.len()), (1, 1));
    let gone = record.pruned(at(24 * 60));
    assert_eq!((gone.last.len(), gone.notices.len()), (0, 0));
}

#[test]
fn a_filed_request_writes_its_close_failures_only_once_there_are_some() {
    let app = rule("app", "outdated");
    let record = RuleBreakings::default()
        .observed(&app, RuleState::Broken, &[Action::Request], at(0))
        .claimed(&app, Action::Request, call(None), at(0))
        .settled(&app, Action::Request, Outcome::Filed("r1".into()), at(0));
    let text = serde_json::to_string(&record).expect("written");
    assert!(!text.contains("closeFailures"), "{text}");
    let record = record.close_failed("r1");
    let text = serde_json::to_string(&record).expect("written");
    assert!(text.contains("\"closeFailures\":1"), "{text}");
    let read: RuleBreakings = serde_json::from_str(&text).expect("read back");
    assert_eq!(read, record);
}

/// What can happen between two passes of the node.
#[derive(Clone, Debug)]
enum Event {
    Read { rule: usize, state: u8 },
    Wait { minutes: i64 },
    Detach { rule: usize },
    Settle { outcome: u8 },
    Answered,
    CloseFailed,
}

fn event() -> impl Strategy<Value = Event> {
    prop_oneof![
        (0..4usize, 0..4u8).prop_map(|(rule, state)| Event::Read { rule, state }),
        prop_oneof![1..30i64, 60..1_500i64].prop_map(|minutes| Event::Wait { minutes }),
        (0..4usize).prop_map(|rule| Event::Detach { rule }),
        (0..5u8).prop_map(|outcome| Event::Settle { outcome }),
        Just(Event::Answered),
        Just(Event::CloseFailed),
    ]
}

const SMALL: Bounds = Bounds {
    per_team: 1,
    per_node: 2,
    notices: 2,
};

/// A claim the node made: which rule and action, in which breaking, when, and whether it was a call made again.
struct Claim {
    rule: RuleOf,
    action: Action,
    started: Timestamp,
    at: OffsetDateTime,
    is_retry: bool,
}

/// Runs the events, with a pass of the node after each (every due action claimed), the record written out and read back
/// between any two (a restart), and answers what was claimed and the requests that waited after each pass.
fn run(events: &[Event]) -> (Vec<Claim>, Vec<Vec<FiledRequest>>) {
    let rules = [
        rule("app", "a"),
        rule("app", "b"),
        rule("web", "a"),
        rule("ops", "a"),
    ];
    let states = [
        RuleState::Ok,
        RuleState::Broken,
        RuleState::Unknown,
        RuleState::Off,
    ];
    let (mut record, mut now, mut detached) = (RuleBreakings::default(), at(0), [false; 4]);
    let (mut claims, mut waiting) = (Vec::new(), Vec::new());
    for event in events {
        record = match event.clone() {
            Event::Read { rule, state } if !detached[rule] => {
                // A rule is read at most once in 5 minutes, so no two breakings of it start at the same time.
                now += Duration::minutes(5);
                record.observed(&rules[rule], states[usize::from(state)], &BOTH, now)
            }
            Event::Read { rule, .. } => {
                detached[rule] = false;
                record
            }
            Event::Wait { minutes } => {
                now += Duration::minutes(minutes);
                record
            }
            Event::Detach { rule } => {
                detached[rule] = true;
                record.followed(|one| {
                    (!detached[rules.iter().position(|r| r == one).unwrap_or(0)])
                        .then(|| BOTH.to_vec())
                })
            }
            Event::Settle { outcome } => settle_oldest(record, outcome, now),
            Event::Answered => match record.requests.first().map(|one| one.id.clone()) {
                Some(id) => record.without_request(&id),
                None => record,
            },
            Event::CloseFailed => match record
                .requests
                .iter()
                .find(|one| one.to_close)
                .map(|one| one.id.clone())
            {
                Some(id) => record.close_failed(&id),
                None => record,
            },
        };
        record = serde_json::from_str(&serde_json::to_string(&record).expect("written"))
            .expect("read back");
        record = record.pruned(now);
        for one in due(&record, now, |_| true, SMALL) {
            let started = record
                .breaking(&one.rule)
                .map(|b| b.started.clone())
                .expect("open");
            claims.push(Claim {
                rule: one.rule.clone(),
                action: one.action,
                started,
                at: now,
                is_retry: one.is_retry,
            });
            let key = format!("w{}", claims.len());
            let call = (one.action == Action::Request).then(|| RequestCall {
                write_id: Some(key),
                words: words("First"),
            });
            record = record.claimed(&one.rule, one.action, call, now);
        }
        waiting.push(record.requests.clone());
    }
    (claims, waiting)
}

/// Settles the first claimed action of the record with the generated outcome.
fn settle_oldest(record: RuleBreakings, outcome: u8, now: OffsetDateTime) -> RuleBreakings {
    let claimed = record.open.iter().find_map(|one| {
        BOTH.into_iter()
            .find(|action| {
                matches!(
                    one.step(*action),
                    Some(Step::Claimed { retry_at: None, .. })
                )
            })
            .map(|action| (one.rule.clone(), action))
    });
    let Some((rule, action)) = claimed else {
        return record;
    };
    let outcome = match (action, outcome) {
        (_, 0) => Outcome::Retry,
        (_, 1) => Outcome::Ended,
        (Action::Request, 2) => Outcome::Refused429,
        (Action::Notify, _) => Outcome::Told,
        (Action::Request, _) => Outcome::Filed(format!("r{}", now.unix_timestamp())),
    };
    record.settled(&rule, action, outcome, now)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn each_action_is_taken_once_for_each_breaking_and_once_in_24_hours_for_each_rule(events in prop::collection::vec(event(), 1..80)) {
        let (claims, _) = run(&events);
        let first: Vec<&Claim> = claims.iter().filter(|one| !one.is_retry).collect();
        for (k, one) in first.iter().enumerate() {
            for other in &first[k + 1..] {
                if one.rule == other.rule && one.action == other.action {
                    prop_assert_ne!(&one.started, &other.started, "twice in one breaking");
                    prop_assert!(other.at - one.at >= PER_RULE, "twice in 24 hours");
                }
            }
        }
    }

    #[test]
    fn the_node_never_has_more_requests_waiting_or_notices_told_than_its_bounds(events in prop::collection::vec(event(), 1..80)) {
        let (claims, waiting) = run(&events);
        for requests in &waiting {
            prop_assert!(requests.len() <= SMALL.per_node);
            for one in requests {
                let in_team = requests.iter().filter(|other| other.rule.unit == one.rule.unit).count();
                prop_assert!(in_team <= SMALL.per_team);
            }
        }
        let notices: Vec<&Claim> = claims.iter().filter(|one| one.action == Action::Notify && !one.is_retry).collect();
        for one in &notices {
            let within = notices.iter().filter(|other| other.at >= one.at && other.at - one.at < PER_RULE).count();
            prop_assert!(within <= SMALL.notices);
        }
    }
}
