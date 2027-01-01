//! Which part of the way to an agent has not answered (docs/protocol.md, "Which part of the way is silent"), worked out
//! from what this node saw itself: whether the team's node answers its calls, and which node took the message. Where that
//! does not settle it, no part is named.
mod heard;
mod heard_peers;
pub(crate) use heard::Heard;
pub(crate) use heard_peers::HeardPeers;

use crate::conversations::ConversationRecord;
use crate::guests::Caller;
use crate::node::Node;
use crate::outbox::Parcel;
use crate::team_moves::is_same_origin;
use agency_proto::clock::{self, OffsetDateTime};
use agency_proto::waits_on::{SilentPart, WaitsOn};
use agency_proto::{Id, Timestamp};

/// What this node knows of the node where a team is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TeamNode {
    /// The node at this origin answers: it is this node, or this node's last read of the team was answered.
    Answers(String),
    /// It gives no answer to anything, since this time.
    Silent(String),
    /// Anything else, such as an error for the last answer.
    Unknown,
}

pub(crate) fn team_node(node: &Node, org: &Id, team: &Id) -> TeamNode {
    if node.runs_here(org, team) {
        return TeamNode::Answers(node.url());
    }
    let Ok(Some(doc)) = node.store().load_org_shared(org) else {
        return TeamNode::Unknown;
    };
    let Some(place) = doc.body.team(team) else {
        return TeamNode::Unknown;
    };
    if let Some(since) = node.heard().silent_since(&place.node) {
        return TeamNode::Silent(clock::format(since));
    }
    match node.store().load_replica(org, team) {
        Ok(Some(replica)) if replica.failures == 0 => TeamNode::Answers(place.node.clone()),
        _ => TeamNode::Unknown,
    }
}

/// What a message that is `queued` in this node's conversations waits for. It waits for the agent only once the node
/// where the team is now took it: one without that is still on its way, was taken by the node where the team was before,
/// or was kept by a release that did not write it down.
pub(crate) fn of_message(
    team_node: &TeamNode,
    record: &ConversationRecord,
    now: OffsetDateTime,
) -> Option<WaitsOn> {
    match team_node {
        TeamNode::Silent(since) => waits(SilentPart::TeamNode, since, now),
        TeamNode::Answers(origin) => {
            let handed = record.handed.as_ref()?;
            is_same_origin(&handed.node, origin)
                .then(|| waits(SilentPart::Agent, &handed.at, now))
                .flatten()
        }
        TeamNode::Unknown => None,
    }
}

/// What a decision whose parcel is in the outbox waits for. Of one for a team on this node nothing is told: its parcel
/// does not say whether the runtime or this node itself failed.
///
/// The owner is told since when the node is silent. A guest is told of the silence only once this node tried to send
/// their decision, and then only since when the decision waits: when a node fell silent is the owner's to know.
pub(crate) fn of_decision(
    team_node: &TeamNode,
    parcel: &Parcel,
    caller: &Caller,
    now: OffsetDateTime,
) -> Option<WaitsOn> {
    let TeamNode::Silent(silent_since) = team_node else {
        return None;
    };
    let since = match caller {
        Caller::Owner => silent_since,
        Caller::Guest(_) if parcel.attempts > 0 => &parcel.queued_at,
        Caller::Guest(_) => return None,
    };
    waits(SilentPart::TeamNode, since, now)
}

/// Nothing for a time that cannot be read, or that is still to come: the clock went back since it was written.
fn waits(part: SilentPart, since: &str, now: OffsetDateTime) -> Option<WaitsOn> {
    let is_past = clock::parse(since)? <= now;
    let since = Timestamp::parse(since).ok()?;
    is_past.then_some(WaitsOn { part, since })
}

#[cfg(test)]
mod tests;
