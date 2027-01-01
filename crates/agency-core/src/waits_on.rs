//! Which part of the way to an agent has not answered (docs/protocol.md, "Which part of the way is silent"), worked out
//! from what this node saw itself: its own reads of the team's node, and when that node took the message.
use crate::conversations::ConversationRecord;
use crate::guests::Caller;
use crate::node::Node;
use crate::outbox::Parcel;
use crate::views::Replica;
use agency_proto::reason::ReasonCode;
use agency_proto::waits_on::{SilentPart, WaitsOn};
use agency_proto::{Id, Timestamp};

/// What this node knows of a team's node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TeamNode {
    /// It is this node.
    Here,
    /// It answered this node's last read.
    Answers,
    /// It gave no answer to this node's last read. The time is that of the first of the failed reads in a row.
    Silent(Timestamp),
    /// It answered with an error, was not read yet, or what this node keeps of it cannot be read.
    Unknown,
}

pub(crate) fn team_node(node: &Node, org: &Id, team: &Id) -> TeamNode {
    if node.runs_here(org, team) {
        return TeamNode::Here;
    }
    match node.store().load_replica(org, team) {
        Ok(Some(replica)) => of_replica(&replica),
        _ => TeamNode::Unknown,
    }
}

fn of_replica(replica: &Replica) -> TeamNode {
    if replica.failures == 0 && replica.fetched_at.is_some() {
        return TeamNode::Answers;
    }
    match (replica.error_code, &replica.failing_since) {
        (Some(ReasonCode::CouldNotReach), Some(since)) => {
            Timestamp::parse(since).map_or(TeamNode::Unknown, TeamNode::Silent)
        }
        _ => TeamNode::Unknown,
    }
}

/// What a message that is `queued` in this node's conversations waits for. For a team elsewhere the record holds when
/// that team's node took it; one without it is still on its way, or was kept by a release that did not write it down.
pub(crate) fn of_message(team_node: &TeamNode, record: &ConversationRecord) -> Option<WaitsOn> {
    let handed_at = match team_node {
        TeamNode::Silent(since) => return Some(waits(SilentPart::TeamNode, since.clone())),
        TeamNode::Here => Some(&record.taken_at),
        TeamNode::Answers => record.handed_at.as_ref(),
        TeamNode::Unknown => None,
    };
    let since = Timestamp::parse(handed_at?).ok()?;
    Some(waits(SilentPart::Agent, since))
}

/// What a decision whose parcel is in the outbox waits for. A guest is told nothing of the time before their own
/// decision, `decided_at`; the owner is told since when it truly is.
pub(crate) fn of_decision(
    team_node: &TeamNode,
    parcel: &Parcel,
    caller: &Caller,
    decided_at: &Timestamp,
) -> Option<WaitsOn> {
    let (part, since) = match team_node {
        TeamNode::Silent(since) => (SilentPart::TeamNode, since.clone()),
        TeamNode::Here if parcel.attempts > 0 => {
            (SilentPart::Agent, Timestamp::parse(&parcel.queued_at).ok()?)
        }
        TeamNode::Here | TeamNode::Answers | TeamNode::Unknown => return None,
    };
    let since = match caller {
        Caller::Guest(_) if is_before(&since, decided_at) => decided_at.clone(),
        Caller::Guest(_) | Caller::Owner => since,
    };
    Some(waits(part, since))
}

fn waits(part: SilentPart, since: Timestamp) -> WaitsOn {
    WaitsOn { part, since }
}

fn is_before(one: &Timestamp, other: &Timestamp) -> bool {
    use agency_proto::clock::parse;
    matches!((parse(one.as_str()), parse(other.as_str())), (Some(one), Some(other)) if one < other)
}

#[cfg(test)]
mod tests;
