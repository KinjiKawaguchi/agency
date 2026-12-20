//! Which teams are short of members (docs/protocol.md, "Teams that need members"). A team's runtime says in its `view`
//! that ready work has waited with nobody to hand it to (`NeedsMembers`); the node hands the runtime of the team above
//! what the views it holds of the teams below say (`NeedsBelow`), with the time of each view, so that the lead of the unit
//! above reads it and nothing is sent to anyone.
use crate::ids::Id;
use crate::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a runtime lists in `Describe::features` when its `view` may carry `needsMembers`.
pub const NEEDS_MEMBERS_FEATURE: &str = "needsMembers";

/// What a runtime lists in `Describe::features` when it takes `needsMembersBelow` with `view`. The node sends none to a
/// runtime that does not list it.
pub const NEEDS_BELOW_FEATURE: &str = "needsMembersBelow";

/// The most issues a `needsMembers` lists, and the most teams a `needsMembersBelow` lists.
pub const MOST_NEEDING: usize = 100;

/// Ready work of a team that has waited unassigned while no member of the team is free to take it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NeedsMembers {
    /// When the oldest of the issues was first seen ready.
    pub since: Timestamp,
    pub issues: Vec<NeedingIssue>,
}

/// One issue of `NeedsMembers`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct NeedingIssue {
    /// The issue's reference, as the team's work items name it.
    #[serde(rename = "ref")]
    #[ts(rename = "ref")]
    pub reference: String,
    /// The issue's priority, left out when it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    /// How many whole hours it has waited.
    pub waited_hours: u32,
}

impl NeedsMembers {
    /// How many issues wait, and how many whole hours the longest has waited.
    pub fn count_and_longest(&self) -> (u32, u32) {
        let count = u32::try_from(self.issues.len()).unwrap_or(u32::MAX);
        let longest = self
            .issues
            .iter()
            .map(|issue| issue.waited_hours)
            .max()
            .unwrap_or(0);
        (count, longest)
    }
}

/// What the node's view of a team below says, handed to the runtime of the team above. No issue is named: only how many
/// wait, since when and how long the longest has waited, and when the node got the view this is read from (a view of a team
/// on another node is the last copy that node kept, and it may be old).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct NeedsBelow {
    pub team: Id,
    pub label: String,
    pub since: Timestamp,
    pub count: u32,
    pub longest_waited_hours: u32,
    /// When the node received the view this is read from, to the second in UTC.
    pub as_of: String,
}

impl NeedsBelow {
    /// What a team's `view` says of it, as of `as_of`; none when the view says nothing is waiting.
    pub fn of(team: Id, label: String, needs: &NeedsMembers, as_of: String) -> Option<Self> {
        let (count, longest_waited_hours) = needs.count_and_longest();
        (count > 0).then(|| Self {
            team,
            label,
            since: needs.since.clone(),
            count,
            longest_waited_hours,
            as_of,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn needs() -> NeedsMembers {
        serde_json::from_value(json!({
            "since": "2026-12-19T08:00:00Z",
            "issues": [
                { "ref": "app#1", "priority": "high", "waitedHours": 30 },
                { "ref": "app#2", "waitedHours": 26 }
            ]
        }))
        .unwrap()
    }

    #[test]
    fn it_counts_the_issues_and_finds_the_longest_wait() {
        assert_eq!(needs().count_and_longest(), (2, 30));
    }

    #[test]
    fn a_priority_that_is_not_given_is_left_out_again() {
        let again = serde_json::to_value(needs()).unwrap();
        assert_eq!(
            again["issues"][1],
            json!({ "ref": "app#2", "waitedHours": 26 })
        );
    }

    #[test]
    fn what_is_handed_up_names_no_issue() {
        let below = NeedsBelow::of(
            Id::parse("app").unwrap(),
            "App".to_owned(),
            &needs(),
            "2026-12-20T09:00:00Z".to_owned(),
        )
        .unwrap();
        let text = serde_json::to_string(&below).unwrap();
        assert!(
            !text.contains("app#1") && !text.contains("priority"),
            "{text}"
        );
        assert_eq!(
            serde_json::to_value(&below).unwrap(),
            json!({
                "team": "app", "label": "App", "since": "2026-12-19T08:00:00Z",
                "count": 2, "longestWaitedHours": 30, "asOf": "2026-12-20T09:00:00Z"
            })
        );
    }

    #[test]
    fn a_view_with_nothing_waiting_hands_up_nothing() {
        let empty = NeedsMembers {
            since: needs().since,
            issues: vec![],
        };
        assert_eq!(
            NeedsBelow::of(
                Id::parse("app").unwrap(),
                "App".to_owned(),
                &empty,
                "x".to_owned()
            ),
            None
        );
    }

    #[test]
    fn a_member_it_does_not_know_is_refused_in_what_is_handed_up() {
        let mut body = json!({
            "team": "app", "label": "App", "since": "2026-12-19T08:00:00Z",
            "count": 1, "longestWaitedHours": 1, "asOf": "2026-12-20T09:00:00Z"
        });
        assert!(serde_json::from_value::<NeedsBelow>(body.clone()).is_ok());
        body["issue"] = json!("app#1");
        assert!(serde_json::from_value::<NeedsBelow>(body).is_err());
    }
}
