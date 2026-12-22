//! What the push kind `teamNode` tells of now, as a client that is not pushed to reads it in `/api/me`
//! (`teamNodeNotices`; docs/protocol.md, "Push notifications").
use crate::ids::Id;
use crate::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Whether a team's node is silent or answers again: the `state` of the push.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TeamNodeState {
    /// It has not answered this node for 24 hours.
    Gone,
    /// It answers again after it was told gone.
    Back,
}

/// One node that runs teams of an org and that was silent for 24 hours. `org`, `node` and `since` name the silence and
/// stay the same for as long as it is told of, in both states, so that a client tells each state of it once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TeamNodeNotice {
    pub org: Id,
    /// What tells this node from the org's others: 16 hex digits of the SHA-256 of its address, never the address.
    pub node: String,
    /// When the first read of the silence failed.
    pub since: Timestamp,
    pub state: TeamNodeState,
    /// The team the notice names: the least by id of those that wait on the node.
    pub team: Id,
    /// The label the org's signed definition gives that team, never the one the silent node says.
    pub label: String,
    /// How many teams wait on the node in all.
    pub teams: u32,
}
