//! The funding of every node the owner's account works on, as the home node gives it to its owner
//! (`GET /api/funding`, docs/protocol.md, "Funding read by another node"): the home node's own sources, and what each
//! other node of the account's orgs answered to its signed read, or why there is no answer.
use crate::client::{FundingKind, UsageWindow};
use crate::ids::Id;
use crate::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The answer to `GET /api/funding`: the home node first, then the other nodes by origin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FundingOverview {
    pub nodes: Vec<NodeFundingEntry>,
}

/// One node and what is shown of its funding.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NodeFundingEntry {
    pub node: FundingNode,
    pub is_home: bool,
    #[serde(flatten)]
    #[ts(flatten)]
    pub state: NodeFundingState,
}

/// A node as the home node knows it: its origin, from the org definitions, and a label from the home node's own
/// records (the owner's `homeNodes`, or else the origin's host), never from the node itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FundingNode {
    pub origin: String,
    pub label: String,
}

/// What is shown of one node's funding.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "state", rename_all = "camelCase")]
#[ts(export)]
pub enum NodeFundingState {
    /// The node answered: its sources, possibly none.
    Read { sources: Vec<FundingCard> },
    /// No answer that could be shown. `reason` is the home node's own words, never the other node's. `code` says it
    /// as a code (docs/protocol.md, "Reason codes"), left out by a node that gives none.
    Unreachable {
        reason: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        code: Option<crate::reason::ReasonCode>,
    },
    /// The node runs `release`, which does not offer its funding to other nodes, so it was not asked.
    NotOffered { release: String },
    /// The node does not show its funding to this account: it answered as it answers a stranger.
    NotShown,
}

/// One funding source of a node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct FundingCard {
    pub id: Id,
    pub label: String,
    pub kind: FundingKind,
    /// Usage windows that could be read. Empty when the usage is unknown.
    pub windows: Vec<UsageWindow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_at: Option<Timestamp>,
    /// The other sources that report the same account as this one. It is the nodes' word, which no one can check, and
    /// the home node never acts on it.
    pub same_as: Vec<SameSource>,
}

/// A source on a node, named by the node's origin and the source's id.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SameSource {
    pub origin: String,
    pub source: Id,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node(state: NodeFundingState) -> NodeFundingEntry {
        NodeFundingEntry {
            node: FundingNode {
                origin: "https://lab.example".into(),
                label: "lab".into(),
            },
            is_home: false,
            state,
        }
    }

    #[test]
    fn a_node_carries_its_state_beside_its_name() {
        let shown = serde_json::to_value(node(NodeFundingState::NotShown)).unwrap();
        assert_eq!(
            shown,
            json!({"node": {"origin": "https://lab.example", "label": "lab"}, "isHome": false, "state": "notShown"})
        );
        let offered = serde_json::to_value(node(NodeFundingState::NotOffered {
            release: "0.6.0".into(),
        }))
        .unwrap();
        assert_eq!(offered["state"], "notOffered");
        assert_eq!(offered["release"], "0.6.0");
        let read = serde_json::to_value(node(NodeFundingState::Read { sources: vec![] })).unwrap();
        assert_eq!(read["state"], "read");
        assert_eq!(read["sources"], json!([]));
    }
}
