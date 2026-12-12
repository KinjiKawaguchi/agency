//! How far each project moved in the last 24 hours, in five windows from the most recent to the oldest
//! (docs/protocol.md, "Progress by project"). It is worked out by the owner's node from the activity of every team
//! of the org, as `GET /api/orgs/<org>/teams/<team>/activity` gives it, and is the owner's alone. A project is an
//! epic of a team's board, named by its item reference; its title and its tasks are in the org's tickets. An optional
//! field is left out, never null.
use crate::evaluation::TeamUnavailable;
use crate::ids::Id;
use crate::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where each window ends, in hours before `generatedAt`: the first is the last hour, the last ends 24 hours ago.
/// A window starts where the one before it ends.
pub const WINDOW_HOURS: [u32; 5] = [1, 3, 5, 12, 24];

/// `GET /api/orgs/<org>/progress/projects`: the projects that moved in the last 24 hours, team by team in the order
/// of the org's definition, each team's projects in the order of their last move, the most recent first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct ProjectsProgress {
    pub org: Id,
    pub generated_at: Timestamp,
    /// `WINDOW_HOURS`, so that a reader does not keep its own copy.
    pub window_hours: Vec<u32>,
    pub projects: Vec<ProjectProgress>,
    /// The teams whose activity could not be read: their projects are missing, not still.
    pub unavailable: Vec<TeamUnavailable>,
    /// The teams that did more in the 24 hours than one answer reads: their oldest windows count less than happened.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Id>>", optional)]
    pub cut: Vec<Id>,
}

/// One project that moved: how many progress items fell in each window, when the last one did, and how many of its
/// tasks became done, in all and in each window.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectProgress {
    pub team: Id,
    /// The item reference of the epic.
    pub project: String,
    /// One count for each of `windowHours`, the most recent first.
    pub counts: Vec<u32>,
    /// When its last progress item happened.
    pub last_at: Timestamp,
    /// How many tasks of the project became done in the 24 hours and are done at `generatedAt`: a task counts once,
    /// and not when it was moved on from done again. It is not the project's done tasks in all (the org's tickets
    /// have those), and a reader that joins the two takes the smaller of the two as the part done in the 24 hours.
    pub done_in_24_hours: u32,
    /// The same tasks by the window each became done in, one count for each of `windowHours`, the most recent first:
    /// they add up to `doneIn24Hours`. A task counts once, in the window of its last move to done. Given only
    /// by a node that lists the capability `projectDoneWindows`; left out, never null, by one that does not, which a
    /// reader takes as "not given", never as zeros.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub done_counts: Option<Vec<u32>>,
}

/// The window an event `age_seconds` old falls in, or none when it is 24 hours old or older. An event the clock puts
/// ahead of now is in the most recent window.
pub fn window_of(age_seconds: i64) -> Option<usize> {
    WINDOW_HOURS
        .iter()
        .position(|hours| age_seconds < i64::from(*hours) * 3600)
}

#[cfg(test)]
mod tests {
    use super::window_of;

    #[test]
    fn each_window_ends_where_the_next_starts_and_nothing_is_kept_from_24_hours_ago() {
        assert_eq!(window_of(-60), Some(0));
        assert_eq!(window_of(0), Some(0));
        assert_eq!(window_of(3599), Some(0));
        assert_eq!(window_of(3600), Some(1));
        assert_eq!(window_of(3 * 3600 - 1), Some(1));
        assert_eq!(window_of(3 * 3600), Some(2));
        assert_eq!(window_of(5 * 3600), Some(3));
        assert_eq!(window_of(12 * 3600), Some(4));
        assert_eq!(window_of(24 * 3600 - 1), Some(4));
        assert_eq!(window_of(24 * 3600), None);
    }
}
