//! The reasons a node gives about another node as a code: a client says each in its viewer's language, and a client
//! that gets a text with no code draws the text. The text stays beside the code for old clients and the logs.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Why a node could not give what another node holds (docs/protocol.md, "Reason codes"). The list is closed and only
/// grows at its end; a reader that does not know a code reads `unknown` and draws the text beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReasonCode {
    /// The node gave no answer: it could not be reached, or what it answered did not parse at all.
    CouldNotReach,
    /// The node answered with an error.
    Refused,
    /// The node does not serve what was asked: no such route, or it does not list the capability.
    NotServed,
    /// The node answered, and the answer parsed, but it is beyond the limits or not what was asked for.
    BadAnswer,
    /// This node did not ask: it had made all the reads one pass makes, or it has not read what the node offers.
    NotAsked,
    /// A code of a newer node that this node does not know. Never written.
    #[serde(other)]
    Unknown,
}

impl ReasonCode {
    /// The codes this node writes, in the order docs/protocol.md lists them and `testdata/vectors.json` pins them.
    pub const ALL: [Self; 5] = [
        Self::CouldNotReach,
        Self::Refused,
        Self::NotServed,
        Self::BadAnswer,
        Self::NotAsked,
    ];
}
