//! Which version of an org's definition each node holds, and what each team's runtime made of it (docs/protocol.md,
//! "Convergence"): what a node says of itself to the org's members (`GET /fed/v1/orgs/<org>/convergence`), and what the
//! home node gives a client of every node of the org (`GET /api/orgs/<org>/convergence`).
use crate::ids::Id;
use crate::reason::ReasonCode;
use crate::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How long a node may hold an older version than the newest before it is late: ten minutes after the first node of the
/// org took the newest.
pub const LATE_AFTER_SECONDS: i64 = 600;

/// What a node says of itself to a member of the org: the newest version of the definition it holds, when it took it,
/// and each team of the org that runs on it, or that the definition places on it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct NodeConvergence {
    #[ts(type = "number")]
    pub version: u64,
    /// When this node took `version`, by its own clock. Left out when it kept no note of it (it took the version before
    /// it kept such notes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub took_at: Option<Timestamp>,
    pub teams: Vec<TeamConvergence>,
}

/// One team on a node, and how far its runtime is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TeamConvergence {
    pub team: Id,
    #[serde(flatten)]
    #[ts(flatten)]
    pub state: TeamConvergenceState,
}

/// Whether the node serves a team, and what its runtime applied. A state the reader does not know (a newer node's)
/// reads as `unknown`, which is never written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "state", rename_all = "camelCase")]
#[ts(export)]
pub enum TeamConvergenceState {
    /// The node serves the team and its runtime answers. `applied` is the version of the definition the runtime said it
    /// applied (agency#4218), left out while it has said none.
    Running {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional, type = "number")]
        applied: Option<u64>,
    },
    /// The node serves the team, and its runtime does not start or does not answer.
    NotStarted,
    /// The definition places the team on this node, and the node is not set up to run it.
    NotConfigured,
    /// A state of a newer node. Never written.
    #[serde(other)]
    Unknown,
}

/// The answer to `GET /api/orgs/<org>/convergence`: the newest version any node of the org holds, and each node, the
/// home node first, then the others by origin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OrgConvergence {
    pub org: Id,
    pub newest: NewestVersion,
    pub nodes: Vec<NodeConvergenceEntry>,
}

/// The newest version of the definition that the home node holds or that a node read said it took at a time not ahead
/// of the home node's clock, and since when the first of them holds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct NewestVersion {
    #[ts(type = "number")]
    pub version: u64,
    /// The earliest `tookAt`, not ahead of the home node's clock, among the nodes that hold `version`. Left out when none
    /// of them said one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<Timestamp>,
}

/// One node of the org and what is shown of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NodeConvergenceEntry {
    pub node: ConvergenceNode,
    pub is_home: bool,
    #[serde(flatten)]
    #[ts(flatten)]
    pub state: NodeConvergenceState,
}

/// A node as the home node knows it: its origin, from the org's definition, and a label from the home node's own
/// records, never from the node itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConvergenceNode {
    pub origin: String,
    pub label: String,
}

/// What is shown of one node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum NodeConvergenceState {
    /// The node answered. `isLate` is true when it holds an older version than one a node said it took more than
    /// `LATE_AFTER_SECONDS` ago.
    Read {
        #[ts(type = "number")]
        version: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        took_at: Option<Timestamp>,
        is_late: bool,
        /// Since when it is behind, late or not: the earliest time, not ahead of the home node's clock, that a version
        /// newer than `version` is known to have been held, by the home node's own notes and by the `tookAt` of the
        /// others. Left out for a node that is not behind, and when no such time is known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        behind_since: Option<Timestamp>,
        teams: Vec<TeamConvergence>,
    },
    /// No answer that could be shown. `reason` is the home node's own words, never the other node's; `code` says it as
    /// a code (docs/protocol.md, "Reason codes").
    Unreachable { reason: String, code: ReasonCode },
    /// The node runs `release`, which does not say which version it holds, so it was not asked.
    NotOffered { release: String },
}

/// Whether a node that holds `version` is late, at `now`, when the newest version is `newest`: it holds an older one,
/// and the first node took the newest more than `LATE_AFTER_SECONDS` before `now`. Without a time for the newest, no
/// node is late: nothing says how long it has been.
pub fn is_late(version: u64, newest: &NewestVersion, now: time::OffsetDateTime) -> bool {
    let Some(since) = newest
        .since
        .as_ref()
        .and_then(|at| crate::clock::parse(at.as_str()))
    else {
        return false;
    };
    version < newest.version && now - since > time::Duration::seconds(LATE_AFTER_SECONDS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at(raw: &str) -> time::OffsetDateTime {
        crate::clock::parse(raw).unwrap()
    }

    fn newest(version: u64, since: Option<&str>) -> NewestVersion {
        NewestVersion {
            version,
            since: since.map(|raw| Timestamp::parse(raw).unwrap()),
        }
    }

    #[test]
    fn a_node_is_late_only_past_ten_minutes_behind_the_newest() {
        let newest = newest(5, Some("2026-12-11T10:00:00Z"));
        assert!(!is_late(4, &newest, at("2026-12-11T10:10:00Z")));
        assert!(is_late(4, &newest, at("2026-12-11T10:10:01Z")));
        assert!(!is_late(5, &newest, at("2026-12-11T11:00:00Z")));
        assert!(!is_late(6, &newest, at("2026-12-11T11:00:00Z")));
    }

    #[test]
    fn no_node_is_late_without_a_time_for_the_newest() {
        assert!(!is_late(1, &newest(5, None), at("2027-01-01T00:00:00Z")));
    }

    #[test]
    fn a_team_carries_its_state_beside_its_id() {
        let running = TeamConvergence {
            team: Id::parse("app").unwrap(),
            state: TeamConvergenceState::Running { applied: Some(4) },
        };
        assert_eq!(
            serde_json::to_value(&running).unwrap(),
            json!({"team": "app", "state": "running", "applied": 4})
        );
        let bare = TeamConvergence {
            team: Id::parse("app").unwrap(),
            state: TeamConvergenceState::Running { applied: None },
        };
        assert_eq!(
            serde_json::to_value(&bare).unwrap(),
            json!({"team": "app", "state": "running"})
        );
    }

    #[test]
    fn a_state_of_a_newer_node_reads_as_unknown() {
        let read: TeamConvergence =
            serde_json::from_value(json!({"team": "app", "state": "refused", "applied": 3}))
                .unwrap();
        assert_eq!(read.state, TeamConvergenceState::Unknown);
    }

    #[test]
    fn a_node_entry_carries_its_state_beside_its_name() {
        let entry = NodeConvergenceEntry {
            node: ConvergenceNode {
                origin: "https://lab.example".into(),
                label: "lab".into(),
            },
            is_home: false,
            state: NodeConvergenceState::Read {
                version: 3,
                took_at: None,
                is_late: true,
                behind_since: None,
                teams: vec![],
            },
        };
        assert_eq!(
            serde_json::to_value(&entry).unwrap(),
            json!({"node": {"origin": "https://lab.example", "label": "lab"}, "isHome": false,
                   "state": "read", "version": 3, "isLate": true, "teams": []})
        );
    }

    #[test]
    fn an_answer_of_an_earlier_node_says_no_time_since_when_a_node_is_behind() {
        let read = |raw: serde_json::Value| -> NodeConvergenceState {
            serde_json::from_value(raw).unwrap()
        };
        let earlier = json!({"state": "read", "version": 3, "isLate": true, "teams": []});
        let since = json!({"state": "read", "version": 3, "isLate": true,
                           "behindSince": "2026-12-11T10:00:00Z", "teams": []});
        for raw in [earlier, since] {
            assert_eq!(serde_json::to_value(read(raw.clone())).unwrap(), raw);
        }
    }
}
