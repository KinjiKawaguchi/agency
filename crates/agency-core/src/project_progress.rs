//! The progress of each project over the last 24 hours (docs/protocol.md, "Progress by project"), counted from the
//! activity of every team of the org. Read live from each team's runtime or node, never stored.
use crate::activity::team_activity;
use crate::client::membership;
use crate::delivery::{classify, Kind};
use crate::error::{Error, Result};
use crate::node::Node;
use agency_proto::activity::{ActivityEvent, Happened, MAX_LIMIT};
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::evaluation::TeamUnavailable;
use agency_proto::org::TeamPlace;
use agency_proto::project_progress::{window_of, ProjectProgress, ProjectsProgress, WINDOW_HOURS};
use agency_proto::view::WorkStatus;
use agency_proto::{Id, Timestamp};
use std::cmp::max_by_key;
use std::collections::{BTreeMap, HashSet};

/// The most reads of one team's activity an answer makes. A team with more in its 24 hours is named `cut`.
const MAX_PAGES: usize = 10;

/// The projects of every team of `org` that moved in the last 24 hours. A team whose activity cannot be read is
/// `unavailable` with the reason its read gave, and its projects are missing.
pub async fn projects_progress(node: &Node, org: &Id) -> Result<ProjectsProgress> {
    let (doc, _) = membership(node, org)?;
    let now = node.now();
    let since = timestamp(now - Duration::hours(i64::from(WINDOW_HOURS[WINDOW_HOURS.len() - 1])))?;
    let places: Vec<TeamPlace> = doc.body.teams().collect();
    let reads = places
        .iter()
        .map(|place| day_of(node, org, &place.id, &since));
    let answers = futures_util::future::join_all(reads).await;
    let mut answer = ProjectsProgress {
        org: org.clone(),
        generated_at: timestamp(now)?,
        window_hours: WINDOW_HOURS.to_vec(),
        projects: vec![],
        unavailable: vec![],
        cut: vec![],
    };
    for (place, read) in places.iter().zip(answers) {
        match read {
            Ok(day) => {
                answer.projects.extend(tally(&place.id, &day.events, now));
                if day.is_cut {
                    answer.cut.push(place.id.clone());
                }
            }
            Err(error) => answer
                .unavailable
                .push(TeamUnavailable::new(place.id.clone(), error.message)),
        }
    }
    Ok(answer)
}

fn timestamp(at: OffsetDateTime) -> Result<Timestamp> {
    Timestamp::parse(&clock::format(at)).map_err(|error| Error::internal(error.to_string()))
}

/// A team's events since `since`, and whether there were more than `MAX_PAGES` reads hold.
struct Day {
    events: Vec<ActivityEvent>,
    is_cut: bool,
}

/// Every event of a team after `since`, read a page at a time. Each next page starts a second before the last event
/// of the one before, so that an event that shares its second with the cut is not lost, and an event read twice is
/// kept once (its id is unique in the feed).
async fn day_of(node: &Node, org: &Id, team: &Id, since: &Timestamp) -> Result<Day> {
    let mut events: Vec<ActivityEvent> = vec![];
    let mut seen: HashSet<String> = HashSet::new();
    let mut from = since.clone();
    for _ in 0..MAX_PAGES {
        let page = team_activity(node, org, team, Some(from), Some(MAX_LIMIT)).await?;
        let is_more = page.truncated;
        let next = page.events.last().map(|last| last.at.clone());
        let before = events.len();
        events.extend(
            page.events
                .into_iter()
                .filter(|event| seen.insert(event.id.clone())),
        );
        let (Some(next), true) = (next, is_more) else {
            return Ok(Day {
                events,
                is_cut: false,
            });
        };
        if events.len() == before {
            return Ok(Day {
                events,
                is_cut: true,
            });
        }
        from = a_second_before(&next)?;
    }
    Ok(Day {
        events,
        is_cut: true,
    })
}

fn a_second_before(at: &Timestamp) -> Result<Timestamp> {
    timestamp(moment(at) - Duration::seconds(1))
}

/// The moment a `Timestamp` names: one is only ever made from an RFC 3339 time that `clock` reads.
fn moment(at: &Timestamp) -> OffsetDateTime {
    clock::parse(at.as_str()).expect("a Timestamp is RFC 3339")
}

/// Where a status is on the board, from the start: a move to a higher one is progress.
fn step(status: WorkStatus) -> u8 {
    match status {
        WorkStatus::Backlog => 0,
        WorkStatus::Next => 1,
        WorkStatus::InProgress => 2,
        WorkStatus::Release => 3,
        WorkStatus::Done => 4,
    }
}

/// The project an event is progress of, if it is progress: a merged pull request that does not revert another (by its
/// title, as `Evaluation` tells), or a move to a later status except a move to done of an issue whose merged pull
/// request is in `merged` (the merge is that progress already).
fn progress_of<'a>(happened: &'a Happened, merged: &HashSet<&str>) -> Option<&'a str> {
    match happened {
        Happened::PrMerged { title, epic, .. } if classify(title, "") != Kind::Revert => {
            epic.as_deref()
        }
        Happened::StatusChanged {
            reference,
            from,
            to,
            epic,
            ..
        } => {
            let is_forward = step(*to) > step(*from);
            let is_the_merge = *to == WorkStatus::Done && merged.contains(reference.as_str());
            if is_forward && !is_the_merge {
                epic.as_deref()
            } else {
                None
            }
        }
        _ => None,
    }
}

/// What one project has so far: the progress items in each window, its last move, and the tasks that became done.
struct Tallied<'a> {
    counts: Vec<u32>,
    last: (OffsetDateTime, &'a Timestamp),
    /// The tasks that became done, by the window of the move to done.
    done_counts: Vec<u32>,
}

impl<'a> Tallied<'a> {
    fn first(at: OffsetDateTime, text: &'a Timestamp) -> Self {
        Self {
            counts: vec![0; WINDOW_HOURS.len()],
            last: (at, text),
            done_counts: vec![0; WINDOW_HOURS.len()],
        }
    }
}

/// The tasks that became done in the 24 hours before `now`, as the project each belongs to (the epic its event names)
/// and the moment each became done. A task counts through its last move in the 24 hours (a move to the status it has is
/// none), and only when that move is to done, so a task done twice counts once and one moved on from done again not at all. The
/// last move is the latest (moment, text, id), so that the answer is the same in any order of the events. An event
/// with no project, one that is not a move, and one 24 hours old or older count nowhere.
fn done_tasks(
    events: &[ActivityEvent],
    now: OffsetDateTime,
) -> Vec<(&str, OffsetDateTime, &Timestamp)> {
    let mut last: BTreeMap<&str, (OffsetDateTime, &Timestamp, &str, &Happened)> = BTreeMap::new();
    for event in events {
        let Happened::StatusChanged {
            reference,
            from,
            to,
            ..
        } = &event.happened
        else {
            continue;
        };
        // A move to the status the task has is no move: it neither makes the task done nor hides how it became so.
        if from == to {
            continue;
        }
        let at = moment(&event.at);
        if window_of((now - at).whole_seconds()).is_none() {
            continue;
        }
        let key = (at, event.at.as_str(), event.id.as_str());
        let is_later = last
            .get(reference.as_str())
            .is_none_or(|(was, text, id, _)| key > (*was, text.as_str(), *id));
        if is_later {
            last.insert(reference, (at, &event.at, &event.id, &event.happened));
        }
    }
    last.into_values()
        .filter_map(|(at, text, _, happened)| match happened {
            Happened::StatusChanged {
                to: WorkStatus::Done,
                epic: Some(epic),
                ..
            } => Some((epic.as_str(), at, text)),
            _ => None,
        })
        .collect()
}

/// The projects of one team that moved in the 24 hours before `now`, from its events in any order: the count of
/// progress items in each window and the time of the last one, and the tasks that became done, the most recent
/// project first (then by reference). An event with no project, one that is not progress, and one 24 hours old or
/// older count nowhere.
pub fn tally(team: &Id, events: &[ActivityEvent], now: OffsetDateTime) -> Vec<ProjectProgress> {
    let merged: HashSet<&str> = events
        .iter()
        .filter_map(|event| match &event.happened {
            Happened::PrMerged { issue, .. } => issue.as_deref(),
            _ => None,
        })
        .collect();
    // The last move of each project is the latest (moment, text): two texts of one moment (`12:00:00Z` and
    // `12:00:00.000Z`) are told apart by their text, so the answer is the same in any order of the events.
    let mut by_project: BTreeMap<&str, Tallied> = BTreeMap::new();
    for event in events {
        let Some(project) = progress_of(&event.happened, &merged) else {
            continue;
        };
        let at = moment(&event.at);
        let Some(window) = window_of((now - at).whole_seconds()) else {
            continue;
        };
        let entry = by_project
            .entry(project)
            .or_insert_with(|| Tallied::first(at, &event.at));
        entry.counts[window] += 1;
        entry.last = max_by_key(entry.last, (at, &event.at), |(at, text)| {
            (*at, text.as_str())
        });
    }
    // Only a project that is listed has a count of done tasks: a task counts for the epic its move names when another
    // item lists that epic, also when its own done move was not progress for it (the merge of its pull request was
    // counted for another), and for no project when nothing else lists the epic.
    for (project, at, _) in done_tasks(events, now) {
        let (Some(entry), Some(window)) = (
            by_project.get_mut(project),
            window_of((now - at).whole_seconds()),
        ) else {
            continue;
        };
        entry.done_counts[window] += 1;
    }
    let mut projects: Vec<(OffsetDateTime, ProjectProgress)> = by_project
        .into_iter()
        .map(|(project, tallied)| {
            let one = ProjectProgress {
                team: team.clone(),
                project: project.to_owned(),
                counts: tallied.counts,
                last_at: tallied.last.1.clone(),
                done_in_24_hours: tallied.done_counts.iter().sum(),
                done_counts: tallied.done_counts,
            };
            (tallied.last.0, one)
        })
        .collect();
    projects.sort_by(|(a, one), (b, other)| b.cmp(a).then_with(|| one.project.cmp(&other.project)));
    projects.into_iter().map(|(_, one)| one).collect()
}
