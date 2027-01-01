//! Which part of the way to an agent has not answered, for a message or a decision that waits (docs/protocol.md, "Which
//! part of the way is silent").
use crate::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A part of the way from the home node to an agent. The part before it, from a client to its home node, only the
/// client can know.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SilentPart {
    /// The team's node, on another machine than the home node, gives no answer.
    TeamNode,
    /// The team's node has it, and the agent does not have it yet.
    Agent,
    /// A part of a newer node that this reader does not know. Never written.
    #[serde(other)]
    Unknown,
}

/// What a message or a decision that is `queued` waits for. Left out while the node cannot say, which is never "every
/// part answered". It names no address and holds nothing another node wrote.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WaitsOn {
    pub part: SilentPart,
    /// Since when, by the clock of the node that says it. To a guest it is when that node queued their decision.
    pub since: Timestamp,
}
