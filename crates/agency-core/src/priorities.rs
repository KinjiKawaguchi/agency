//! Setting a ticket's priority (docs/protocol.md, "Setting a ticket's priority"): a `prioritize` envelope the
//! team's node has verified is applied only for the team's owner, and only when it is newer than the last one
//! applied to the ticket, by the team runtime's `prioritize` op.
use crate::config::HostedTeam;
use crate::decisions::runtime_refusal;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::views;
use agency_proto::clock;
use agency_proto::prioritize::PriorityChoice;
use agency_proto::refusal::RefusalCode;
use agency_proto::{Envelope, Id};

/// Applies a verified `prioritize` envelope to the team's runtime, as `person`. The caller holds the write lock
/// and has already refused a copy of an envelope that was applied.
pub(crate) async fn apply(
    node: &Node,
    hosted: &HostedTeam,
    envelope: &Envelope,
    person: &Id,
) -> Result<()> {
    check_owner(hosted, person)?;
    check_order(node, envelope)?;
    let choice = envelope
        .payload
        .choice
        .as_deref()
        .and_then(PriorityChoice::parse)
        .ok_or_else(|| Error::bad_request("malformed priority"))?;
    let by_participant = views::viewer_name(hosted, person);
    node.runtime()
        .prioritize(
            hosted,
            &envelope.target,
            choice,
            person,
            by_participant.as_deref(),
        )
        .await
        .map_err(runtime_refusal)?;
    node.store().record_prioritized(
        &envelope.org,
        &envelope.team,
        &envelope.target,
        &envelope.at,
        &node.now_text(),
    )
}

/// Only the team's owner sets a priority: not another member, not a guest, and not the org's root. Whoever is
/// refused is told the same words, which say nothing of the ticket.
pub(crate) fn check_owner(hosted: &HostedTeam, person: &Id) -> Result<()> {
    if &hosted.owner == person {
        return Ok(());
    }
    Err(Error::new(
        ErrorKind::Forbidden,
        "only the owner of this team sets a priority",
    ))
}

/// A decision is refused when a later one was already applied to the ticket: the outbox can deliver two in
/// the wrong order, and the older would overwrite the newer. A record that was dropped is older than any
/// envelope that can still be accepted, so a missing record never lets an older decision through.
fn check_order(node: &Node, envelope: &Envelope) -> Result<()> {
    let last = crate::strict_records::last_prioritized(
        node,
        &envelope.org,
        &envelope.team,
        &envelope.target,
    )?
    .and_then(|at| clock::parse(&at));
    let made = clock::parse(&envelope.at);
    match (last, made) {
        (Some(last), Some(made)) if made <= last => Err(Error::bad_request(
            "a newer decision for this item was already applied",
        )
        .with_code(RefusalCode::NewerDecisionApplied)),
        _ => Ok(()),
    }
}
