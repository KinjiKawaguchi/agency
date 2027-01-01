//! Which part of the way to an agent has not answered (docs/protocol.md, "Which part of the way is silent"), worked out
//! from what this node saw itself: its own reads of the team's node, and when that node took the message. Where that
//! does not settle it, no part is named.
mod heard;
pub(crate) use heard::Heard;

use crate::conversations::ConversationRecord;
use crate::guests::Caller;
use crate::node::Node;
use crate::outbox::Parcel;
use crate::team_moves::is_same_origin;
use crate::views::Replica;
use agency_proto::clock::{self, OffsetDateTime};
use agency_proto::waits_on::{SilentPart, WaitsOn};
use agency_proto::{Id, Timestamp};

/// What this node knows of a team's node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TeamNode {
    /// It is this node.
    Here,
    /// The node at this origin, where the team is now, answered this node's last read.
    Answers(String),
    /// It gave no answer to this node's last read, and none to anything else since. The time is that of the first of
    /// the reads in a row that got none.
    Silent(String),
    /// Anything else: an error for an answer, no read of the node where the team is now, or nothing that can be read.
    Unknown,
}

pub(crate) fn team_node(node: &Node, org: &Id, team: &Id) -> TeamNode {
    if node.runs_here(org, team) {
        return TeamNode::Here;
    }
    let Ok(Some(doc)) = node.store().load_org_shared(org) else {
        return TeamNode::Unknown;
    };
    let Some(place) = doc.body.team(team) else {
        return TeamNode::Unknown;
    };
    match node.store().load_replica(org, team) {
        Ok(Some(replica)) => of_replica(&replica, &place.node, node.heard().last(&place.node)),
        _ => TeamNode::Unknown,
    }
}

/// What `replica` says of the node at `origin`, which may have answered this node otherwise at `heard_at`.
fn of_replica(replica: &Replica, origin: &str, heard_at: OffsetDateTime) -> TeamNode {
    let Some(last) = replica
        .last_read
        .as_ref()
        .filter(|last| is_same_origin(&last.node, origin))
    else {
        return TeamNode::Unknown;
    };
    if replica.failures == 0 {
        return TeamNode::Answers(origin.to_owned());
    }
    let is_silent_since_the_read =
        clock::parse(&replica.tried_at).is_some_and(|tried_at| heard_at < tried_at);
    match &last.silent_since {
        Some(since) if is_silent_since_the_read => TeamNode::Silent(since.clone()),
        _ => TeamNode::Unknown,
    }
}

/// What a message that is `queued` in this node's conversations waits for. For a team elsewhere the record holds which
/// node took it, and when; one without it is still on its way, or was kept by a release that did not write it down.
pub(crate) fn of_message(
    team_node: &TeamNode,
    record: &ConversationRecord,
    now: OffsetDateTime,
) -> Option<WaitsOn> {
    match team_node {
        TeamNode::Silent(since) => waits(SilentPart::TeamNode, since, now),
        TeamNode::Here => waits(SilentPart::Agent, &record.taken_at, now),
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
