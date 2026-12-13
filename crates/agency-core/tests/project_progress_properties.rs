//! The count of each project's progress (`project_progress::tally`) over generated activity: what it is proved to keep
//! for every list of events, and what is assumed (docs/protocol.md, "Progress by project").
//!
//! Proved, for any list of up to 40 events of one team, 3 projects, times from 10 minutes ahead to 30 hours ago, each
//! written with or without fractional seconds:
//! - The order of the events does not change the answer, in the reversed order and in any shuffled one, even when two
//!   events name one moment in two texts.
//! - An event that is not progress (an added item, an opened pull request, a message, a move back or to the same
//!   status, a merged revert, an event of no project, one 24 hours old or older) changes no count and no last move.
//! - A merged pull request of a project adds exactly 1 to that project's window for its age, and nothing elsewhere.
//! - A move to done of an issue whose merged pull request is in the read adds nothing: the merge is that progress.
//! - Every project listed moved: it has one count for each window, at least one item, and its last move is in its
//!   most recent window that holds one. The projects come most recent first.
//! - A task of a project that is moved to done in the 24 hours (not from done) adds exactly 1 to that project's
//!   `doneIn24Hours` and to no other project's; moved on from done again afterwards, it adds nothing; moved to done
//!   twice, it adds 1. A project that is not listed (no item) has no count; one that is, counts every such task the events name for it.
//! - The same tasks by window (`doneCounts`): every project listed has one count for each window and they add up to its
//!   `doneIn24Hours`; a task moved to done adds exactly 1 to the window of that move's age and to no other window or
//!   project; a task counts in the window of its last move to done, and one moved on from done again in none. For a task
//!   with any number of moves between any statuses, at distinct moments from 10 minutes ahead to 30 hours ago, it
//!   adds exactly 1, in the window of its latest move in the 24 hours, when that move is to done, and nothing when it is
//!   not or when no move is in the 24 hours.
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

/// The tasks that became done, by project.
fn done_of(projects: &[ProjectProgress]) -> BTreeMap<String, u32> {
    projects
        .iter()
        .map(|one| (one.project.clone(), one.done_in_24_hours))
        .collect()
}

/// The tasks that became done, by project and window; every project the node lists has them.
fn done_counts_of(projects: &[ProjectProgress]) -> BTreeMap<String, Vec<u32>> {
    projects
        .iter()
        .map(|one| {
            (
                one.project.clone(),
                one.done_counts.clone().expect("the node gives doneCounts"),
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
    fn the_order_of_the_events_does_not_change_the_answer_in_any_shuffle(
        (events, shuffled) in events().prop_flat_map(|events| (Just(events.clone()), Just(events).prop_shuffle()))
    ) {
        prop_assert_eq!(tally(&team(), &events, now()), tally(&team(), &shuffled, now()));
    }

    #[test]
    fn an_event_that_is_not_progress_changes_nothing(events in events(), (age, happened) in not_progress()) {
        let more = with(&events, event("extra".into(), age, happened));
        prop_assert_eq!(by_project(&tally(&team(), &events, now())), by_project(&tally(&team(), &more, now())));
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
        prop_assert_eq!(by_project(&tally(&team(), &base, now())), by_project(&tally(&team(), &done, now())));
    }

    #[test]
    fn every_project_listed_moved_and_the_most_recent_comes_first(events in events()) {
        let projects = tally(&team(), &events, now());
        for one in &projects {
            prop_assert_eq!(one.counts.len(), 5);
            let age = (now() - clock::parse(one.last_at.as_str()).unwrap()).whole_seconds();
            prop_assert!(one.counts.iter().sum::<u32>() >= 1);
            let first = one.counts.iter().position(|count| *count > 0);
            prop_assert_eq!(window_of(age), first, "{}", one.project);
        }
        let times: Vec<OffsetDateTime> = projects.iter().map(|one| clock::parse(one.last_at.as_str()).unwrap()).collect();
        prop_assert!(times.windows(2).all(|pair| pair[0] >= pair[1]));
    }

    #[test]
    fn a_task_moved_to_done_adds_one_to_its_project_and_no_other(
        events in events(),
        project in 0..PROJECTS.len(),
        age in -600i64..24 * 3600,
        from in 0..4usize,
    ) {
        let project = PROJECTS[project];
        // The project is listed in both reads (a merge of its own), so that only the task changes what it counts.
        let events = with(&events, event("listed".into(), 0, merged(Some(project), None)));
        let before = done_of(&tally(&team(), &events, now()));
        let done = event("task".into(), age, moved("app#99".into(), STATUSES[from], WorkStatus::Done, Some(project)));
        let after = tally(&team(), &with(&events, done), now());
        let after = done_of(&after);
        for name in PROJECTS {
            let was = before.get(name).copied().unwrap_or(0);
            let expected = was + u32::from(name == project);
            prop_assert_eq!(after.get(name).copied().unwrap_or(0), expected, "{}", name);
        }
    }

    #[test]
    fn every_project_has_a_done_count_for_each_window_and_they_add_up_to_its_done_in_24_hours(events in events()) {
        for one in tally(&team(), &events, now()) {
            let counts = one.done_counts.as_ref().expect("the node gives doneCounts");
            prop_assert_eq!(counts.len(), 5, "{}", one.project);
            prop_assert_eq!(counts.iter().sum::<u32>(), one.done_in_24_hours, "{}", one.project);
        }
    }

    #[test]
    fn a_task_moved_to_done_adds_one_to_the_window_of_its_age_and_to_no_other(
        events in events(),
        project in 0..PROJECTS.len(),
        age in -600i64..24 * 3600,
        from in 0..4usize,
    ) {
        let project = PROJECTS[project];
        let events = with(&events, event("listed".into(), 0, merged(Some(project), None)));
        let before = done_counts_of(&tally(&team(), &events, now()));
        let done = event("task".into(), age, moved("app#99".into(), STATUSES[from], WorkStatus::Done, Some(project)));
        let after = done_counts_of(&tally(&team(), &with(&events, done), now()));
        let window = window_of(age).unwrap();
        for name in PROJECTS {
            let mut expected = before.get(name).cloned().unwrap_or_else(|| vec![0; 5]);
            if name == project {
                expected[window] += 1;
            }
            prop_assert_eq!(after.get(name).cloned().unwrap_or_else(|| vec![0; 5]), expected, "{}", name);
        }
    }

    #[test]
    fn a_task_counts_in_the_window_of_its_latest_move_in_the_24_hours_when_that_move_is_to_done(
        events in events(),
        project in 0..PROJECTS.len(),
        ages in proptest::collection::btree_set(-600i64..30 * 3600, 0..7),
        statuses in proptest::collection::vec((a_status(), a_status()), 7),
    ) {
        let project = PROJECTS[project];
        let events = with(&events, event("listed".into(), 0, merged(Some(project), None)));
        let before = done_counts_of(&tally(&team(), &events, now()));
        let moves: Vec<(i64, WorkStatus, WorkStatus)> = ages.iter().copied().zip(statuses).map(|(age, (from, to))| (age, from, to)).collect();
        let mut after_events = events.clone();
        for (index, (age, from, to)) in moves.iter().enumerate() {
            after_events.push(event(format!("task-{index}"), *age, moved("app#99".into(), *from, *to, Some(project))));
        }
        let after = done_counts_of(&tally(&team(), &after_events, now()));
        // The latest move in the 24 hours that is a move at all (a move to the status the task has is none).
        let latest = moves.iter().filter(|(age, from, to)| from != to && window_of(*age).is_some()).min_by_key(|(age, _, _)| *age);
        for name in PROJECTS {
            let mut expected = before.get(name).cloned().unwrap_or_else(|| vec![0; 5]);
            if let (Some((age, _, WorkStatus::Done)), true) = (latest, name == project) {
                expected[window_of(*age).unwrap()] += 1;
            }
            prop_assert_eq!(after.get(name).cloned().unwrap_or_else(|| vec![0; 5]), expected, "{}", name);
        }
    }

    #[test]
    fn a_task_moved_on_from_done_again_adds_nothing_and_one_done_twice_adds_one(
        events in events(),
        project in 0..PROJECTS.len(),
        first in 2 * 3600i64..24 * 3600,
        gap in 1i64..3600,
    ) {
        let project = PROJECTS[project];
        let events = with(&events, event("listed".into(), 0, merged(Some(project), None)));
        let before = done_of(&tally(&team(), &events, now()));
        let done = |id: &str, age: i64, from: WorkStatus, to: WorkStatus| event(id.into(), age, moved("app#99".into(), from, to, Some(project)));
        let reopened = [
            done("done", first, WorkStatus::InProgress, WorkStatus::Done),
            done("back", first - gap, WorkStatus::Done, WorkStatus::InProgress),
        ];
        let twice = [reopened[0].clone(), reopened[1].clone(), done("again", first - 2 * gap, WorkStatus::InProgress, WorkStatus::Done)];
        let count_of = |extra: &[ActivityEvent]| {
            let all: Vec<ActivityEvent> = events.iter().cloned().chain(extra.iter().cloned()).collect();
            done_of(&tally(&team(), &all, now())).get(project).copied().unwrap_or(0)
        };
        let was = before.get(project).copied().unwrap_or(0);
        prop_assert_eq!(count_of(&reopened), was);
        prop_assert_eq!(count_of(&twice), was + 1);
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

#[test]
fn a_task_done_one_second_inside_the_24_hours_counts_and_one_at_24_hours_does_not() {
    let done = |id: &str, age: i64, task: &str, project: &str| {
        event(
            id.into(),
            age,
            moved(
                task.into(),
                WorkStatus::InProgress,
                WorkStatus::Done,
                Some(project),
            ),
        )
    };
    let events = [
        done("a", 24 * 3600 - 1, "app#20", "app#1"),
        done("b", 24 * 3600, "app#21", "app#2"),
    ];
    let projects = tally(&team(), &events, now());
    assert_eq!(
        done_of(&projects),
        BTreeMap::from([("app#1".to_owned(), 1)]),
        "the edge is the one of the windows"
    );
}

#[test]
fn a_task_whose_merge_was_counted_for_another_project_counts_for_no_project_when_its_epic_is_not_listed(
) {
    let events = [
        event(
            "m".into(),
            600,
            merged(Some("app#1"), Some("app#20".into())),
        ),
        event(
            "d".into(),
            600,
            moved(
                "app#20".into(),
                WorkStatus::InProgress,
                WorkStatus::Done,
                Some("app#2"),
            ),
        ),
    ];
    let projects = tally(&team(), &events, now());
    let listed: Vec<(&str, Vec<u32>, u32)> = projects
        .iter()
        .map(|one| {
            (
                one.project.as_str(),
                one.counts.clone(),
                one.done_in_24_hours,
            )
        })
        .collect();
    // `app#2` had no progress item (the merge is `app#1`'s), so it is not listed and has no count.
    assert_eq!(listed, vec![("app#1", vec![1, 0, 0, 0, 0], 0)]);
}

#[test]
fn a_move_to_the_status_a_task_has_makes_it_neither_done_nor_hides_that_it_became_so() {
    let done_in = |id: &str, age: i64, from: WorkStatus| {
        event(
            id.into(),
            age,
            moved("app#20".into(), from, WorkStatus::Done, Some("app#1")),
        )
    };
    let listed = event("m".into(), 0, merged(Some("app#1"), None));
    // A task that was done before the 24 hours and is reported done again counts nowhere.
    let only_again = [listed.clone(), done_in("again", 600, WorkStatus::Done)];
    assert_eq!(
        done_of(&tally(&team(), &only_again, now())),
        BTreeMap::from([("app#1".to_owned(), 0)])
    );
    // One that became done and is then reported done again still became done in the 24 hours.
    let both = [
        listed,
        done_in("done", 3600, WorkStatus::InProgress),
        done_in("again", 600, WorkStatus::Done),
    ];
    assert_eq!(
        done_of(&tally(&team(), &both, now())),
        BTreeMap::from([("app#1".to_owned(), 1)])
    );
}

/// A task whose move to done was not progress for its epic (the merge of its pull request was counted for another)
/// still counts for that epic when another item lists it, and for no project when nothing else does.
#[test]
fn a_task_whose_merge_was_counted_for_another_project_counts_for_its_epic_when_another_item_lists_it(
) {
    let events = [
        event(
            "m".into(),
            600,
            merged(Some("app#1"), Some("app#20".into())),
        ),
        event(
            "d".into(),
            600,
            moved(
                "app#20".into(),
                WorkStatus::InProgress,
                WorkStatus::Done,
                Some("app#2"),
            ),
        ),
        // app#2 is listed by a move of another of its tasks.
        event(
            "other".into(),
            300,
            moved(
                "app#21".into(),
                WorkStatus::Next,
                WorkStatus::InProgress,
                Some("app#2"),
            ),
        ),
    ];
    let done = done_of(&tally(&team(), &events, now()));
    assert_eq!(done.get("app#2").copied(), Some(1));
    assert_eq!(done.get("app#1").copied(), Some(0));
}

/// A task of a listed project that became done 24 hours ago or earlier, and did not move since, is not counted:
/// the window check of `done_tasks` is what keeps it out (deleting that `if` makes this fail).
#[test]
fn a_task_done_24_hours_ago_or_earlier_is_not_counted_for_a_listed_project() {
    let listed = event("m".into(), 0, merged(Some("app#1"), None));
    for age in [24 * 3600, 30 * 3600] {
        let events = [
            listed.clone(),
            event(
                "old".into(),
                age,
                moved(
                    "app#20".into(),
                    WorkStatus::InProgress,
                    WorkStatus::Done,
                    Some("app#1"),
                ),
            ),
        ];
        assert_eq!(
            done_of(&tally(&team(), &events, now())),
            BTreeMap::from([("app#1".to_owned(), 0)]),
            "done {age} s ago"
        );
    }
}

/// A task counts in the window of its last move to done: one done 4 hours ago and again 30 minutes ago is in the first
/// window only, one done and then moved on from done again is in none, and a window ends where the next starts.
#[test]
fn a_task_counts_in_the_window_of_its_last_move_to_done_and_a_window_ends_where_the_next_starts() {
    let listed = event("listed".into(), 0, merged(Some("app#1"), None));
    let step = |id: &str, age: i64, task: &str, from: WorkStatus, to: WorkStatus| {
        event(id.into(), age, moved(task.into(), from, to, Some("app#1")))
    };
    let done = |id: &str, age: i64, task: &str| {
        step(id, age, task, WorkStatus::InProgress, WorkStatus::Done)
    };
    let events = [
        listed,
        // Done in the 3 to 5 hours window, moved back, done again in the last hour: counts in the last hour.
        done("a1", 4 * 3600, "app#20"),
        step(
            "a2",
            2 * 3600,
            "app#20",
            WorkStatus::Done,
            WorkStatus::InProgress,
        ),
        done("a3", 1800, "app#20"),
        // Done 6 hours ago and moved on from done again an hour ago: counts nowhere.
        done("b1", 6 * 3600, "app#21"),
        step("b2", 3600, "app#21", WorkStatus::Done, WorkStatus::Release),
        // One at each edge: a window ends where the next starts, and the 24 hours end at the last window.
        done("c", 3600 - 1, "app#22"),
        done("d", 3600, "app#23"),
        done("e", 24 * 3600 - 1, "app#24"),
        done("f", 24 * 3600, "app#25"),
    ];
    // In the order of the feed and in the reverse: the last move is the latest in time, not the last one read.
    let reversed: Vec<ActivityEvent> = events.iter().rev().cloned().collect();
    for events in [events.to_vec(), reversed] {
        let projects = tally(&team(), &events, now());
        assert_eq!(
            done_counts_of(&projects),
            BTreeMap::from([("app#1".to_owned(), vec![2, 1, 0, 0, 1])])
        );
        assert_eq!(
            done_of(&projects),
            BTreeMap::from([("app#1".to_owned(), 4)])
        );
    }
}
