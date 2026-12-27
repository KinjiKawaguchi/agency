use super::*;
use agency_proto::client::SnapshotSource;
use proptest::prelude::*;

const NOON: &str = "2026-11-24T12:00:00Z";

fn now() -> OffsetDateTime {
    clock::parse(NOON).unwrap()
}

fn time(raw: &str) -> Timestamp {
    Timestamp::parse(raw).unwrap()
}

fn kept(until: Option<&str>) -> KeptHold {
    KeptHold {
        hold: RequestHold {
            at: time(NOON),
            until: until.map(time),
            claimed_client: None,
        },
        answer_with: AnswerWith {
            kind: EnvelopeKind::Answer,
            target: "r-1".into(),
        },
    }
}

fn snapshot(mine: &[String]) -> TeamSnapshot {
    let mut snapshot: TeamSnapshot = serde_json::from_value(serde_json::json!({
        "view": {
            "org": "acme", "team": "app", "label": "app", "generatedAt": NOON, "people": [],
            "requests": [], "work": [], "epics": []
        },
        "viewer": "alice",
        "mine": [],
        "waitingOnViewer": [],
        "source": { "kind": "local" }
    }))
    .unwrap();
    assert_eq!(snapshot.source, SnapshotSource::Local);
    snapshot.mine = mine.to_vec();
    snapshot
}

#[test]
fn a_hold_without_a_time_lasts_and_one_with_a_time_ends_at_it() {
    assert!(is_holding(&kept(None).hold, now()));
    let later = kept(Some("2026-11-24T12:00:01Z"));
    assert!(is_holding(&later.hold, now()));
    assert!(!is_holding(&kept(Some(NOON)).hold, now()), "at its time");
    let past = kept(Some("2026-11-24T11:59:59Z"));
    assert!(!is_holding(&past.hold, now()));
}

#[test]
fn a_time_to_hold_until_is_to_come_and_at_most_a_year_and_a_day_ahead() {
    let check = |until: &str| check_until(&time(until), now()).is_ok();
    assert!(check("2026-11-24T12:00:01Z"));
    assert!(check("2027-11-25T12:00:00Z"), "366 days");
    assert!(!check("2027-11-25T12:00:01Z"));
    assert!(!check(NOON));
    assert!(!check("2026-11-24T11:59:59Z"));
}

#[test]
fn a_hold_of_one_member_is_not_one_of_another_member_or_team() {
    let id = |raw: &str| Id::parse(raw).unwrap();
    let of = |member: &str, org: &str, team: &str| scope(&id(member), &id(org), &id(team));
    assert_eq!(of("alice", "acme", "app"), "alice/acme/app");
    assert_ne!(of("alice", "acme", "app"), of("bob", "acme", "app"));
    assert_ne!(of("alice", "acme", "app"), of("alice", "acme", "web"));
}

#[test]
fn only_the_decision_that_answers_a_request_is_an_answer_to_it() {
    let held = kept(None);
    assert!(is_answer(&held, EnvelopeKind::Answer, "r-1"));
    assert!(!is_answer(&held, EnvelopeKind::Answer, "r-2"));
    assert!(!is_answer(&held, EnvelopeKind::SetStatus, "r-1"));
}

#[test]
fn an_answer_counts_against_a_hold_only_while_one_is_being_set() {
    let mut order = HoldOrder::default();
    order.note("alice/acme/app", EnvelopeKind::Answer, "r-1");
    assert!(order.answered.is_empty(), "no hold is being set");

    let first = order.start();
    order.note("alice/acme/app", EnvelopeKind::Answer, "r-1");
    let second = order.start();
    let held = kept(None);
    assert!(order.is_answered_since(first, "alice/acme/app", &held));
    assert!(!order.is_answered_since(first, "bob/acme/app", &held));
    assert!(
        !order.is_answered_since(second, "alice/acme/app", &held),
        "answered before this one began"
    );

    order.finish();
    assert_eq!(order.answered.len(), 1, "another is still being set");
    order.finish();
    assert!(order.answered.is_empty());
}

proptest! {
    /// Listing apart moves requests and loses none: every request that was `mine` is in `mine` or in `held`, never
    /// both, in `held` exactly when its hold still holds, and `mine` keeps its order.
    #[test]
    fn listing_apart_loses_no_request_and_adds_none(
        mine in proptest::collection::btree_set(0..30u8, 0..20),
        holds in proptest::collection::btree_map(0..30u8, -2i64..3, 0..20),
    ) {
        let name = |one: u8| format!("r-{one}");
        let mine: Vec<String> = mine.into_iter().map(name).collect();
        let holds: BTreeMap<String, KeptHold> = holds
            .into_iter()
            .map(|(one, hours)| {
                let until = (hours != 0).then(|| clock::format(now() + Duration::hours(hours)));
                (name(one), kept(until.as_deref()))
            })
            .collect();

        let apart = set_apart(snapshot(&mine), &holds, now());

        let expected: Vec<String> = mine
            .iter()
            .filter(|id| !holds.get(*id).is_some_and(|one| is_holding(&one.hold, now())))
            .cloned()
            .collect();
        prop_assert_eq!(&apart.mine, &expected);
        prop_assert_eq!(apart.mine.len() + apart.held.len(), mine.len());
        for (id, hold) in &apart.held {
            prop_assert!(mine.contains(id));
            prop_assert_eq!(hold, &holds[id].hold);
        }
    }
}
