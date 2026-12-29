//! Changing a task's status and assignee (docs/protocol.md, "Changing a task's status and assignee"): a
//! `setStatus` or an `assign` envelope the team's node has verified is applied only for the team's owner, and
//! only when it is newer than the last one of its kind applied to the task, by the team runtime's op of that
//! name. Whether the board still says what the signer saw is the runtime's to tell: it reads the board.
use crate::config::HostedTeam;
use crate::decisions::runtime_refusal;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::views;
use agency_proto::clock;
use agency_proto::refusal::RefusalCode;
use agency_proto::ticket_change::{parse_status, AssigneeChange, Seen, StatusChange, TaskChange};
use agency_proto::{Envelope, EnvelopeKind, Id};

/// Applies a verified `setStatus` or `assign` envelope to the team's runtime, as `person`. The caller holds the
/// write lock and has already refused a copy of an envelope that was applied.
pub(crate) async fn apply(
    node: &Node,
    hosted: &HostedTeam,
    envelope: &Envelope,
    person: &Id,
) -> Result<()> {
    check_owner(hosted, person)?;
    let change = change_of(envelope, person, views::viewer_name(hosted, person))?;
    let op = change.op();
    check_order(node, envelope, op)?;
    node.runtime()
        .change_task(hosted, change)
        .await
        .map_err(runtime_refusal)?;
    node.store().record_task_change(
        &envelope.org,
        &envelope.team,
        op,
        &envelope.target,
        &envelope.at,
        &node.now_text(),
    )
}

/// What the envelope asks of the runtime. A validated envelope always gives one.
fn change_of(
    envelope: &Envelope,
    person: &Id,
    by_participant: Option<String>,
) -> Result<TaskChange> {
    let malformed = || Error::bad_request("malformed task change");
    let seen: Seen = envelope.payload.seen.clone().ok_or_else(malformed)?;
    let choice = envelope.payload.choice.as_deref();
    match envelope.kind {
        EnvelopeKind::SetStatus => Ok(TaskChange::Status(StatusChange {
            id: envelope.id.clone(),
            target: envelope.target.clone(),
            status: choice.and_then(parse_status).ok_or_else(malformed)?,
            seen,
            by: person.clone(),
            by_participant,
        })),
        EnvelopeKind::Assign => Ok(TaskChange::Assignee(AssigneeChange {
            id: envelope.id.clone(),
            target: envelope.target.clone(),
            assignee: choice.map(str::to_owned),
            seen,
            by: person.clone(),
            by_participant,
        })),
        EnvelopeKind::Answer
        | EnvelopeKind::Judge
        | EnvelopeKind::Prioritize
        | EnvelopeKind::CreateTicket => Err(malformed()),
    }
}

/// Only the team's owner changes a task from the app: not another member, not a guest, and not the org's root.
/// Whoever is refused is told the same words, which say nothing of the task.
pub(crate) fn check_owner(hosted: &HostedTeam, person: &Id) -> Result<()> {
    if &hosted.owner == person {
        return Ok(());
    }
    Err(Error::new(
        ErrorKind::Forbidden,
        "only the owner of this team changes a task",
    ))
}

/// A decision is refused when a later one of its kind was already applied to the task: the outbox can deliver
/// two in the wrong order, and `seen` alone would let the older through after the task went from one state to
/// another and back.
fn check_order(node: &Node, envelope: &Envelope, op: &str) -> Result<()> {
    let last = crate::strict_records::last_task_change(
        node,
        &envelope.org,
        &envelope.team,
        op,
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
