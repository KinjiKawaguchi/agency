//! The count of each project's progress (`project_progress::tally`) over generated activity: what it is proved to keep
//! for every list of events, and what is assumed (docs/protocol.md, "Progress by project").
//!
//! Proved, for any list of up to 40 events of one team, 3 projects, times from 10 minutes ahead to 30 hours ago, each
//! written with or without fractional seconds:
//! - The order of the events does not change the answer, even when two events name one moment in two texts.
//! - An event that is not progress (an added item, an opened pull request, a message, a move back or to the same
//!   status, a merged revert, an event of no project, one 24 hours old or older) changes nothing.
//! - A merged pull request of a project adds exactly 1 to that project's window for its age, and nothing elsewhere.
//! - A move to done of an issue whose merged pull request is in the read adds nothing: the merge is that progress.
//! - Every project listed moved: it has one count for each window, at least one item, and its last move is in its
//!   most recent window that holds one. The projects come most recent first.
//!
//! Assumed: the feed gives each event a unique id (pages are joined by it in `project_progress`). An event's time is
//! RFC 3339 by its type.
use agency_core::project_progress::tally;
use agency_proto::activity::{ActivityEvent, Happened};
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::project_progress::{window_of, ProjectProgress};
use agency_proto::view::WorkStatus;
use agency_proto::{Id, Timestamp};
use proptest::prelude::*;
use std::collections::BTreeMap;

const PROJECTS: [&str; 3] = ["app#1", "app#2", "app#3"];
const STATUSES: [WorkStatus; 5] = [
    WorkStatus::Backlog,
    WorkStatus::Next,
    WorkStatus::InProgress,
    WorkStatus::Release,
    WorkStatus::Done,
];

fn now() -> OffsetDateTime {
    clock::parse("2026-11-24T12:00:00Z").unwrap()
}

fn team() -> Id {
    Id::parse("app").unwrap()
}

fn at(age_seconds: i64) -> Timestamp {
    Timestamp::parse(&clock::format(now() - Duration::seconds(age_seconds))).unwrap()
}

/// The same moment as `at`, written with fractional seconds, as another node's clock may write it.
fn at_in_millis(age_seconds: i64) -> Timestamp {
    let text = at(age_seconds).as_str().replace('Z', ".000Z");
    Timestamp::parse(&text).unwrap()
}

fn event(id: String, age_seconds: i64, happened: Happened) -> ActivityEvent {
    ActivityEvent {
        id,
        at: at(age_seconds),
        happened,
    }
}

fn merged(epic: Option<&str>, issue: Option<String>) -> Happened {
    Happened::PrMerged {
        reference: "acme/app#90".into(),
        title: "feat".into(),
        by: None,
        issue,
        epic: epic.map(str::to_owned),
        lead_seconds: None,
    }
}

fn moved(reference: String, from: WorkStatus, to: WorkStatus, epic: Option<&str>) -> Happened {
    Happened::StatusChanged {
        reference,
        title: "task".into(),
        from,
        to,
        epic: epic.map(str::to_owned),
    }
}

fn a_project() -> impl Strategy<Value = Option<&'static str>> {
    prop_oneof![3 => (0..PROJECTS.len()).prop_map(|index| Some(PROJECTS[index])), 1 => Just(None)]
}

fn a_status() -> impl Strategy<Value = WorkStatus> {
    (0..STATUSES.len()).prop_map(|index| STATUSES[index])
}

/// One event of any kind, about one of five issues, from 10 minutes ahead to 30 hours ago.
fn a_happening() -> impl Strategy<Value = (i64, Happened)> {
    let issue = (0..5u8).prop_map(|number| format!("app#{}", 10 + number));
    let kind = prop_oneof![
        (a_project(), proptest::option::of(issue.clone()))
            .prop_map(|(epic, issue)| merged(epic, issue)),
        (issue.clone(), a_status(), a_status(), a_project())
            .prop_map(|(reference, from, to, epic)| moved(reference, from, to, epic)),
        (issue, a_project()).prop_map(|(reference, epic)| Happened::ItemAdded {
            reference,
            title: "task".into(),
            assignee: None,
            epic: epic.map(str::to_owned)
        }),
        Just(Happened::Message {
            from: "dev".into(),
            to: "lead".into(),
            summary: String::new()
        }),
    ];
    (-600i64..30 * 3600, kind)
}

fn events() -> impl Strategy<Value = Vec<ActivityEvent>> {
    proptest::collection::vec((a_happening(), any::<bool>()), 0..40).prop_map(|happenings| {
        happenings
            .into_iter()
            .enumerate()
            .map(|(index, ((age, happened), is_in_millis))| {
                let one = event(format!("e-{index}"), age, happened);
                if is_in_millis {
                    ActivityEvent {
                        at: at_in_millis(age),
                        ..one
                    }
                } else {
                    one
                }
            })
            .collect()
    })
}

fn by_project(projects: &[ProjectProgress]) -> BTreeMap<String, (Vec<u32>, String)> {
    projects
        .iter()
        .map(|one| {
            (
                one.project.clone(),
                (one.counts.clone(), one.last_at.as_str().to_owned()),
            )
        })
        .collect()
}

fn with(events: &[ActivityEvent], one: ActivityEvent) -> Vec<ActivityEvent> {
    events.iter().cloned().chain([one]).collect()
}

/// An event that is never progress, whatever else the read holds.
fn not_progress() -> impl Strategy<Value = (i64, Happened)> {
    let back = (0..STATUSES.len(), 0..STATUSES.len()).prop_filter_map(
        "a move back or nowhere",
        |(from, to)| {
            (to <= from).then(|| {
                moved(
                    "app#11".into(),
                    STATUSES[from],
                    STATUSES[to],
                    Some(PROJECTS[0]),
                )
            })
        },
    );
    prop_oneof![
        (-600i64..24 * 3600, back),
        (-600i64..24 * 3600, Just(merged(None, None))),
        (
            -600i64..24 * 3600,
            Just(Happened::PrMerged {
                reference: "acme/app#92".into(),
                title: "Revert \"feat: a screen\"".into(),
                by: None,
                issue: None,
                epic: Some(PROJECTS[0].into()),
                lead_seconds: None
            })
        ),
        (
            -600i64..24 * 3600,
            Just(moved(
                "app#12".into(),
                WorkStatus::Next,
                WorkStatus::Done,
                None
            ))
        ),
        (
            24 * 3600i64..30 * 3600,
            Just(merged(Some(PROJECTS[1]), None))
        ),
        (
            -600i64..24 * 3600,
            Just(Happened::PrOpened {
                reference: "acme/app#91".into(),
                title: "feat".into(),
                by: None,
                issue: None,
                epic: Some(PROJECTS[2].into())
            })
        ),
    ]
}

proptest! {
    #[test]
    fn the_order_of_the_events_does_not_change_the_answer(events in events()) {
        let reversed: Vec<ActivityEvent> = events.iter().rev().cloned().collect();
        prop_assert_eq!(tally(&team(), &events, now()), tally(&team(), &reversed, now()));
    }

    #[test]
    fn an_event_that_is_not_progress_changes_nothing(events in events(), (age, happened) in not_progress()) {
        let more = with(&events, event("extra".into(), age, happened));
        prop_assert_eq!(tally(&team(), &events, now()), tally(&team(), &more, now()));
    }

    #[test]
    fn a_merge_adds_one_to_its_project_in_the_window_of_its_age_and_nothing_else(
        events in events(),
        project in 0..PROJECTS.len(),
        age in -600i64..24 * 3600,
    ) {
        let project = PROJECTS[project];
        let before = by_project(&tally(&team(), &events, now()));
        let after = by_project(&tally(&team(), &with(&events, event("extra".into(), age, merged(Some(project), None))), now()));
        let window = window_of(age).unwrap();
        for name in PROJECTS {
            let counts = |side: &BTreeMap<String, (Vec<u32>, String)>| side.get(name).map_or(vec![0; 5], |(counts, _)| counts.clone());
            let mut expected = counts(&before);
            if name == project {
                expected[window] += 1;
            }
            prop_assert_eq!(counts(&after), expected, "{}", name);
        }
    }

    #[test]
    fn a_move_to_done_of_a_merged_issue_adds_nothing(events in events(), age in -600i64..24 * 3600, from in 0..4usize) {
        let issue = "app#14".to_owned();
        let base = with(&events, event("merge".into(), age, merged(Some(PROJECTS[0]), Some(issue.clone()))));
        let done = with(&base, event("done".into(), age, moved(issue, STATUSES[from], WorkStatus::Done, Some(PROJECTS[0]))));
        prop_assert_eq!(tally(&team(), &base, now()), tally(&team(), &done, now()));
    }

    #[test]
    fn every_project_listed_moved_and_the_most_recent_comes_first(events in events()) {
        let projects = tally(&team(), &events, now());
        for one in &projects {
            prop_assert_eq!(one.counts.len(), 5);
            prop_assert!(one.counts.iter().sum::<u32>() >= 1);
            let age = (now() - clock::parse(one.last_at.as_str()).unwrap()).whole_seconds();
            let first = one.counts.iter().position(|count| *count > 0);
            prop_assert_eq!(window_of(age), first, "{}", one.project);
        }
        let times: Vec<OffsetDateTime> = projects.iter().map(|one| clock::parse(one.last_at.as_str()).unwrap()).collect();
        prop_assert!(times.windows(2).all(|pair| pair[0] >= pair[1]));
    }
}

#[test]
fn a_move_forward_counts_and_a_merge_of_its_issue_takes_its_place() {
    let events = [
        event(
            "a".into(),
            30,
            moved(
                "app#10".into(),
                WorkStatus::Next,
                WorkStatus::InProgress,
                Some("app#1"),
            ),
        ),
        event(
            "b".into(),
            2 * 3600,
            merged(Some("app#1"), Some("app#11".into())),
        ),
        event(
            "c".into(),
            2 * 3600,
            moved(
                "app#11".into(),
                WorkStatus::InProgress,
                WorkStatus::Done,
                Some("app#1"),
            ),
        ),
        event(
            "d".into(),
            4 * 3600,
            moved(
                "app#12".into(),
                WorkStatus::Release,
                WorkStatus::Done,
                Some("app#2"),
            ),
        ),
        event("e".into(), 25 * 3600, merged(Some("app#3"), None)),
    ];
    let projects = tally(&team(), &events, now());
    assert_eq!(
        by_project(&projects),
        BTreeMap::from([
            (
                "app#1".to_owned(),
                (vec![1, 1, 0, 0, 0], at(30).as_str().to_owned())
            ),
            (
                "app#2".to_owned(),
                (vec![0, 0, 1, 0, 0], at(4 * 3600).as_str().to_owned())
            ),
        ])
    );
    assert_eq!(projects[0].project, "app#1");
    assert_eq!(projects[0].team, team());
}

#[test]
fn two_texts_of_one_moment_give_the_same_last_move_in_either_order() {
    let short = event("a".into(), 600, merged(Some("app#1"), None));
    let long = ActivityEvent {
        id: "b".into(),
        ..event("b".into(), 600, merged(Some("app#1"), None))
    };
    let long = ActivityEvent {
        at: at_in_millis(600),
        ..long
    };
    let one_way = tally(&team(), &[short.clone(), long.clone()], now());
    let other_way = tally(&team(), &[long, short], now());
    assert_eq!(one_way, other_way);
    assert_eq!(one_way[0].counts, vec![2, 0, 0, 0, 0]);
}
