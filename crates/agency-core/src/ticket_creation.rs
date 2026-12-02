//! Creating a ticket (docs/protocol.md, "Creating a ticket"): a `createTicket` envelope the team's node has
//! verified is applied only for the team's owner, by the team runtime's `createTicket` op. The node keeps no record of
//! its own beyond the replay check every envelope has: what makes a ticket once for an envelope id is the runtime,
//! which marks the ticket with the id and looks for the mark before it makes one.
use crate::config::HostedTeam;
use crate::decisions::runtime_refusal;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::views;
use agency_proto::create_ticket::NewTicket;
use agency_proto::{Envelope, Id};

/// Applies a verified `createTicket` envelope to the team's runtime, as `person`. The caller holds the write lock
/// and has already refused a copy of an envelope that was applied.
pub(crate) async fn apply(
    node: &Node,
    hosted: &HostedTeam,
    envelope: &Envelope,
    person: &Id,
) -> Result<()> {
    check_owner(hosted, person)?;
    let ticket = NewTicket {
        id: envelope.id.clone(),
        target: envelope.target.clone(),
        title: envelope.payload.text.trim().to_owned(),
        priority: envelope.ticket_priority(),
        by: person.clone(),
        by_participant: views::viewer_name(hosted, person),
    };
    node.runtime()
        .create_ticket(hosted, ticket)
        .await
        .map_err(runtime_refusal)?;
    Ok(())
}

/// Only the team's owner creates a ticket: not another member, not a guest, and not the org's root. Whoever is
/// refused is told the same words, which say nothing of the board.
fn check_owner(hosted: &HostedTeam, person: &Id) -> Result<()> {
    if &hosted.owner == person {
        return Ok(());
    }
    Err(Error::new(
        ErrorKind::Forbidden,
        "only the owner of this team creates a ticket",
    ))
}
