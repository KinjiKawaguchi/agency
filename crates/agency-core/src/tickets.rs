//! The tickets of an org's teams for the owner's screen of all the work (docs/protocol.md, "Tickets"): each
//! team's runtime reads its board and answers; this module joins the answers of the org's teams, reads a
//! team on another node from its node, and says why a team has none. Nothing is stored here, and nothing
//! here works out an order.
use crate::client::membership;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::peer_about::note_not_found;
use crate::peer_features::coded_refusal_for_lacking;
use crate::ports::PeerError;
use crate::read_auth::{sign_team_read, verify_team_read_once, ReadAuth};
use crate::routes;
use crate::unreached::Unreached;
use crate::unseen;
use agency_proto::about::Capability;
use agency_proto::org::TeamPlace;
use agency_proto::reason::ReasonCode;
use agency_proto::tickets::{OrgTickets, Tickets};
use agency_proto::{Id, Role, Timestamp};

/// Why a team whose runtime does not report tickets has none.
pub const NOT_REPORTED: &str = "the team's runtime does not report tickets";
/// Why a team whose runtime failed has none. The runtime's own words stay in the node's log: they can
/// name paths and commands of the machine.
pub const NOT_ANSWERED: &str = "the team's runtime did not answer";
/// Why a team on another node has none when its node says it has no tickets to give.
pub const NODE_GIVES_NONE: &str = "the team's node does not give tickets";
/// Why a team on another node has none when its node does not give them to this account.
pub const NODE_REFUSES: &str = "the team's node does not give tickets to this account";
/// Why a team on another node has none when its node did not answer.
pub const NODE_SILENT: &str = "the team's node did not answer";
/// Why a team on another node has none when its node answered with what was not asked for.
pub const NODE_WRONG: &str = "the team's node sent an answer that is not what was asked for";

/// The tickets of every team of `org` for the node's owner, in the definition's order: a team on this node
/// from its runtime, a team on another node from that node, and every team that has none in `unavailable`
/// with the reason. Not found when the node's account is not a member of the org. Who may read it is the
/// route's rule (the owner only).
pub async fn org_tickets(node: &Node, org: &Id) -> Result<OrgTickets> {
    let (doc, _) = membership(node, org)?;
    let places: Vec<TeamPlace> = doc.body.teams().collect();
    // Together: a node that does not answer holds back only its own teams.
    let reads = places.iter().map(|place| team_tickets(node, org, place));
    let answers = futures_util::future::join_all(reads).await;
    let mut teams = Vec::new();
    let mut unavailable = Vec::new();
    let mut prioritize_unavailable = Vec::new();
    let mut create_unavailable = Vec::new();
    let mut status_unavailable = Vec::new();
    let mut assign_unavailable = Vec::new();
    for (place, answer) in places.iter().zip(answers) {
        match answer {
            Ok(tickets) => {
                let tickets = match priority_refusal(node, org, place) {
                    Some(refusal) => {
                        prioritize_unavailable.push(refusal.of_team(place.id.clone()));
                        tickets.without_priority_targets()
                    }
                    None => tickets,
                };
                let tickets = match create_refusal(node, org, place) {
                    Some(refusal) => {
                        create_unavailable.push(refusal.of_team(place.id.clone()));
                        tickets.without_create_targets()
                    }
                    None => tickets,
                };
                let tickets = match status_refusal(node, org, place) {
                    Some(refusal) => {
                        status_unavailable.push(refusal.of_team(place.id.clone()));
                        tickets.without_status_targets()
                    }
                    None => tickets,
                };
                teams.push(match assign_refusal(node, org, place) {
                    Some(refusal) => {
                        assign_unavailable.push(refusal.of_team(place.id.clone()));
                        tickets.without_assign_targets()
                    }
                    None => tickets,
                });
            }
            Err(unreached) => unavailable.push(unreached.of_team(place.id.clone())),
        }
    }
    Ok(OrgTickets {
        org: org.clone(),
        generated_at: generated_at(node),
        teams,
        unavailable,
        prioritize_unavailable,
        create_unavailable,
        status_unavailable,
        assign_unavailable,
    })
}

/// Why the tickets of a team on another node are given without the targets of a priority: its node was read
/// lately and lacks the capability `prioritize`, so a decision signed for it would be refused there. A team
/// on this node, and a node not read lately, say nothing: the ticket's runtime answers for what it can write.
fn priority_refusal(node: &Node, org: &Id, place: &TeamPlace) -> Option<Unreached> {
    lacking_refusal(
        node,
        org,
        place,
        Capability::Prioritize,
        "a ticket's priority being set",
    )
}

/// Why the tickets of a team on another node are given without the places for a new ticket (`createWith`): its
/// node was read lately and lacks the capability `createTicket`.
fn create_refusal(node: &Node, org: &Id, place: &TeamPlace) -> Option<Unreached> {
    lacking_refusal(
        node,
        org,
        place,
        Capability::CreateTicket,
        "a ticket being created",
    )
}

/// The same for `statusWith` and the capability `setStatus`.
fn status_refusal(node: &Node, org: &Id, place: &TeamPlace) -> Option<Unreached> {
    lacking_refusal(
        node,
        org,
        place,
        Capability::SetStatus,
        "a task's status being set",
    )
}

/// The same for `assignWith` and the capability `assign`.
fn assign_refusal(node: &Node, org: &Id, place: &TeamPlace) -> Option<Unreached> {
    lacking_refusal(
        node,
        org,
        place,
        Capability::Assign,
        "a task being given to someone",
    )
}

fn lacking_refusal(
    node: &Node,
    org: &Id,
    place: &TeamPlace,
    capability: Capability,
    what: &str,
) -> Option<Unreached> {
    if node.hosted(org, &place.id).is_some() {
        return None;
    }
    coded_refusal_for_lacking(node, org, &place.node, capability, what)
}

fn generated_at(node: &Node) -> Timestamp {
    Timestamp::parse(&node.now_text()).expect("the node's time is RFC 3339")
}

async fn team_tickets(
    node: &Node,
    org: &Id,
    place: &TeamPlace,
) -> std::result::Result<Tickets, Unreached> {
    match node.hosted(org, &place.id) {
        // A team's own runtime is not another node: its reasons have no code.
        Some(hosted) => node
            .runtime()
            .tickets(&hosted)
            .await
            .map_err(|error| match error.status {
                404 => Unreached::said(NOT_REPORTED),
                _ => Unreached::said(NOT_ANSWERED),
            }),
        None => remote_tickets(node, org, place).await,
    }
}

/// The tickets of a team on another node, read live from it. Whatever goes wrong becomes the reason the
/// team is unavailable: no address and nothing the other node said is passed on, except the release of a
/// node that has been read and does not list the `tickets` capability (the route is not called then).
async fn remote_tickets(
    node: &Node,
    org: &Id,
    place: &TeamPlace,
) -> std::result::Result<Tickets, Unreached> {
    if let Some(refusal) =
        coded_refusal_for_lacking(node, org, &place.node, Capability::Tickets, "tickets")
    {
        return Err(refusal);
    }
    let path = routes::tickets(org, &place.id);
    let auth =
        sign_team_read(node, org, place, &path).map_err(|error| Unreached::said(error.message))?;
    let answer = node
        .peers()
        .get_tickets(&place.node, &path, &auth)
        .await
        .map_err(|error| {
            let reason = match error {
                PeerError::Status { status: 404, .. } => {
                    let _ = note_not_found(node, org, &place.node);
                    NODE_GIVES_NONE
                }
                PeerError::Status { status: 403, .. } => NODE_REFUSES,
                _ => NODE_SILENT,
            };
            Unreached::coded(reason, error.code())
        })?;
    // What another node says is read as untrusted: it is the team's own answer within the limits, and what
    // people wrote in it is printable, however the other node served it.
    match answer.check(org, &place.id) {
        Ok(()) => Ok(answer.settled().printable()),
        Err(_) => Err(Unreached::coded(NODE_WRONG, ReasonCode::BadAnswer)),
    }
}

pub(crate) fn check_reader(role: Role) -> Result<()> {
    if role == Role::Answerer {
        return Err(Error::new(
            ErrorKind::Forbidden,
            "an answerer does not read the team's tickets",
        ));
    }
    Ok(())
}

/// The tickets of a team on this node, for a signed read by a member of its org. The signature covers the
/// path (`routes::tickets`, which has no query). An answerer does not read them.
pub async fn hosted_tickets(node: &Node, org: &Id, team: &Id, auth: &ReadAuth) -> Result<Tickets> {
    let hosted = node.hosted(org, team);
    let doc = crate::unseen::stored_definition(node, org);
    let reader = verify_team_read_once(
        node,
        doc.as_ref().map(|doc| &doc.body),
        hosted.is_some(),
        auth,
        "GET",
        &routes::tickets(org, team),
    )?;
    let hosted =
        hosted.ok_or_else(|| unseen::refused("a read of a team that does not run here"))?;
    check_reader(reader.role)?;
    node.runtime()
        .tickets(&hosted)
        .await
        .map_err(|error| match error.status {
            404 => Error::not_found(NOT_REPORTED),
            _ => Error::new(ErrorKind::Unavailable, NOT_ANSWERED),
        })
}
