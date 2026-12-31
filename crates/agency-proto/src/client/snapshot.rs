use crate::timestamp::Timestamp;
use crate::view::TeamView;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

/// A team's view as the client needs it: the view, who the viewer is in it, and how fresh it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct TeamSnapshot {
    pub view: TeamView,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewer: Option<String>,
    /// The ids of the requests that are the viewer's to decide, by the rule in "Requests"
    /// (docs/protocol.md). Clients use this instead of working it out from `to`.
    pub mine: Vec<String>,
    /// The `id`s of the team's people whose `waitingOn` is the viewer (see "People" in docs/protocol.md).
    pub waiting_on_viewer: Vec<String>,
    /// For each of the viewer's `mine` requests that is addressed to a seat or an external party the viewer
    /// answers for: the request id and the label of whom it is for, exactly as the org
    /// definition has it, so that a client can say "Answer for <label>". Left out when there is none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(as = "Option<std::collections::BTreeMap<String, String>>", optional)]
    pub relayed_for: BTreeMap<String, String>,
    /// Which of the view's `people` are agents of the org: each one's runtime name and the org agent's id, ordered by
    /// name (see `agentParties` in "TeamView", docs/protocol.md). For a team on another node only the parties that this
    /// node's own definition places in the team's unit. An org agent that more than one participant names is left out with
    /// all of them. Left out when there is none, and for a guest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<crate::view::AgentParty>>", optional)]
    pub agent_parties: Vec<crate::view::AgentParty>,
    /// Which of the view's `people` are people of the org: each one's runtime name and the org person's id, ordered by
    /// name (see `personParties` in "TeamView", docs/protocol.md). For a team on another node only the parties that this
    /// node's own definition puts in the team (`ChartMember.team`). A person that more than one participant names is
    /// left out with all of them. Left out when there is none, for a guest, and for a team whose node does not say it:
    /// a client draws no state for a person who is not named here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<crate::view::PersonParty>>", optional)]
    pub person_parties: Vec<crate::view::PersonParty>,
    /// The ids of the requests this node filed for broken rules in the team, by its record (see "When a rule breaks" in
    /// docs/protocol.md): a client shows a request as the node's rule request only when its id is here, never by its
    /// `from`. Only for a team on the reader's own node; it never crosses nodes. Left out when there is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub rule_requests: Vec<String>,
    /// The requests the viewer has put off, by id, which are then left out of `mine` (see "Holding a request" in
    /// docs/protocol.md). Only when the client asks for them apart; left out when there is none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(
        as = "Option<std::collections::BTreeMap<String, crate::holds::RequestHold>>",
        optional
    )]
    pub held: BTreeMap<String, crate::holds::RequestHold>,
    /// The requests the viewer is in talk about, by id, which are then left out of `mine`; those on the team's turn are
    /// in the view's requests too (see "Requests in talk" in docs/protocol.md). Only when the client asks for them
    /// apart; left out when there is none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(
        as = "Option<std::collections::BTreeMap<String, crate::request_talk::RequestInTalk>>",
        optional
    )]
    pub in_talk: BTreeMap<String, crate::request_talk::RequestInTalk>,
    /// Requests returned to the inbox after a change to the proposal or options, by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub changed: Vec<String>,
    pub source: SnapshotSource,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum SnapshotSource {
    /// Read from the team runtime just now.
    Local,
    /// The last replica this node read from the team's node. `error` is the last failed read, if the
    /// most recent read failed; the view is then older than `triedAt`.
    #[serde(rename_all = "camelCase")]
    Replica {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        fetched_at: Option<Timestamp>,
        tried_at: Timestamp,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        error: Option<String>,
        /// Why that read failed, as a code (docs/protocol.md, "Reason codes"): a client says it in its viewer's
        /// language and draws no `error` when it has one. Left out with no `error`, and by a node that gives none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        error_code: Option<crate::reason::ReasonCode>,
    },
}
