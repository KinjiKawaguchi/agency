//! The federation routes (`/fed/v1`). Read signatures cover the path, so both sides build it here.
//! Where a route takes a query, the signed path includes it.
use agency_proto::{EnvelopeId, Id, Timestamp};

pub fn definition(org: &Id) -> String {
    format!("/fed/v1/orgs/{org}/definition")
}

/// Where the node of a delegation's account sends a version its unit's key signed, for the root's node to mark.
pub fn unit_versions(org: &Id) -> String {
    format!("/fed/v1/orgs/{org}/unit-versions")
}

/// The versions of an org's definition after `after`. The query is part of the signed path.
pub fn versions(org: &Id, after: u64) -> String {
    format!("/fed/v1/orgs/{org}/versions?after={after}")
}

/// What a node says about itself, for a member's signed read of an org.
pub fn about(org: &Id) -> String {
    format!("/fed/v1/orgs/{org}/about")
}

/// Which version of `org`'s definition the node holds, and its teams' state, for a member's signed read.
pub fn convergence(org: &Id) -> String {
    format!("/fed/v1/orgs/{org}/convergence")
}

/// The node's funding, for a member of `org` its owner lets read it.
pub fn funding(org: &Id) -> String {
    format!("/fed/v1/orgs/{org}/funding")
}

pub fn devices(org: &Id) -> String {
    format!("/fed/v1/orgs/{org}/devices")
}

pub fn join(org: &Id) -> String {
    format!("/fed/v1/orgs/{org}/join")
}

/// A join the root's node holds for its owner, by its handle.
pub fn held_join(org: &Id, pending: &str) -> String {
    format!("/fed/v1/orgs/{org}/joins/{pending}")
}

pub fn view(org: &Id, team: &Id) -> String {
    format!("/fed/v1/teams/{org}/{team}/view")
}

/// The requests on a team's turn that the reader is in talk about.
pub fn requests_in_talk(org: &Id, team: &Id) -> String {
    format!("/fed/v1/teams/{org}/{team}/requests-in-talk")
}

pub fn envelopes(org: &Id, team: &Id) -> String {
    format!("/fed/v1/teams/{org}/{team}/envelopes")
}

/// A member's own conversation entries of a team, after a number of the team node's order: the signature covers the
/// path with its query, `after` first when there is one.
pub fn conversations(org: &Id, team: &Id, after: Option<u64>, limit: u32) -> String {
    match after {
        Some(after) => {
            format!("/fed/v1/teams/{org}/{team}/conversations?after={after}&limit={limit}")
        }
        None => format!("/fed/v1/teams/{org}/{team}/conversations?limit={limit}"),
    }
}

/// Where a member's message to an agent goes on the team's node.
pub fn messages(org: &Id, team: &Id) -> String {
    format!("/fed/v1/teams/{org}/{team}/messages")
}

/// Where the sender's team's node tells the addressee's team's node of an agent message (agency#1373): a POST signed
/// as a read is, whose path names the addressee's team, the sender's team and the id, so the signature covers all three.
pub fn agent_notice(org: &Id, team: &Id, from_team: &Id, id: &EnvelopeId) -> String {
    format!(
        "/fed/v1/teams/{org}/{team}/agent-notices/{from_team}/{}",
        id.as_str()
    )
}

/// Where the addressee's team's node reads an agent message back, on the node of the sender's team `from_team`.
pub fn agent_message(org: &Id, from_team: &Id, id: &EnvelopeId) -> String {
    format!(
        "/fed/v1/teams/{org}/{from_team}/agent-messages/{}",
        id.as_str()
    )
}

/// Where the org's root reads the copy of a team's agent messages, on the team's node.
pub fn agent_message_copies(org: &Id, team: &Id) -> String {
    format!("/fed/v1/teams/{org}/{team}/agent-message-copies")
}

/// The query is part of the signed path, so a signature for one range cannot read another.
pub fn evaluation(org: &Id, team: &Id, days: u32) -> String {
    format!("/fed/v1/teams/{org}/{team}/evaluation?days={days}")
}

/// The query is part of the signed path, so a signature for one range cannot read another.
pub fn effort(org: &Id, team: &Id, days: u32) -> String {
    format!("/fed/v1/teams/{org}/{team}/effort?days={days}")
}

/// The query is part of the signed path, so a signature for one range cannot read another.
pub fn activity(org: &Id, team: &Id, since: &Timestamp, limit: u32) -> String {
    format!("/fed/v1/teams/{org}/{team}/activity?since={since}&limit={limit}")
}

/// The timelines of a team's agents: no query, so the signature covers the whole path.
pub fn timelines(org: &Id, team: &Id) -> String {
    format!("/fed/v1/teams/{org}/{team}/timelines")
}

/// A team's tickets: no query, so the signature covers the whole path.
pub fn tickets(org: &Id, team: &Id) -> String {
    format!("/fed/v1/teams/{org}/{team}/tickets")
}

/// The query is part of the signed path, so a signature for one range cannot read another.
pub fn usage(org: &Id, team: &Id, days: u32) -> String {
    format!("/fed/v1/teams/{org}/{team}/usage?days={days}")
}
