//! The tickets of an org's teams for the owner's screen of all the work (docs/protocol.md, "Tickets"): each
//! team's runtime reads its board and answers; this module joins the answers of the org's teams and says
//! why a team has none. Nothing is stored here, and nothing here works out an order.
use crate::client::membership;
use crate::error::Result;
use crate::node::Node;
use agency_proto::evaluation::TeamUnavailable;
use agency_proto::tickets::{OrgTickets, Tickets};
use agency_proto::{Id, Timestamp};

/// Why a team on another node has no tickets here: this node reads only the teams it runs.
pub const ON_ANOTHER_NODE: &str =
    "the team runs on another node, whose tickets this node does not read";
/// Why a team whose runtime does not report tickets has none.
pub const NOT_REPORTED: &str = "the team's runtime does not report tickets";
/// Why a team whose runtime failed has none. The runtime's own words stay in the node's log: they can
/// name paths and commands of the machine.
pub const NOT_ANSWERED: &str = "the team's runtime did not answer";

/// The tickets of every team of `org` for the node's owner, in the definition's order: a team on this node
/// from its runtime, and every other team in `unavailable` with the reason. Not found when the node's
/// account is not a member of the org. Who may read it is the route's rule (the owner only).
pub async fn org_tickets(node: &Node, org: &Id) -> Result<OrgTickets> {
    let (doc, _) = membership(node, org)?;
    let mut teams = Vec::new();
    let mut unavailable = Vec::new();
    for place in doc.body.teams() {
        match team_tickets(node, org, &place.id).await {
            Ok(tickets) => teams.push(tickets),
            Err(reason) => unavailable.push(TeamUnavailable {
                team: place.id.clone(),
                reason: reason.to_owned(),
            }),
        }
    }
    Ok(OrgTickets {
        org: org.clone(),
        generated_at: Timestamp::parse(&node.now_text()).expect("the node's time is RFC 3339"),
        teams,
        unavailable,
    })
}

async fn team_tickets(
    node: &Node,
    org: &Id,
    team: &Id,
) -> std::result::Result<Tickets, &'static str> {
    let hosted = node.hosted(org, team).ok_or(ON_ANOTHER_NODE)?;
    node.runtime()
        .tickets(&hosted)
        .await
        .map_err(|error| match error.status {
            404 => NOT_REPORTED,
            _ => NOT_ANSWERED,
        })
}
