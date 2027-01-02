//! Keeping a client's decision. The node checks the envelope, puts it in its outbox and the decision log,
//! and answers at once; a background task then applies it to the team's runtime (a team on this node) or
//! posts it to the team's node, with retries (see `outbox`). The answer never waits for a runtime or a
//! peer, which can take 20 seconds or more. Sending the same envelope again is safe: it is kept once, and
//! the answer says where it is.
use crate::decisions::{accept_envelope_for, Answered, DecisionNote, DecisionRecord};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::outbox::{numbered, Outcome, Parcel, ParcelBody, Refused};
use crate::signed_decisions::{check_signed, remote_answered};
use agency_proto::refusal::RefusalCode;
use agency_proto::{Envelope, EnvelopeId, Id, Signed};

/// Where a decision is when the node answers the client.
#[derive(Debug, PartialEq, Eq)]
pub enum Kept {
    /// In the outbox, not yet taken by the team's runtime or node. `Some` says why the last try failed.
    Queued(Option<String>),
    /// Applied to a team on this node.
    Applied,
    /// Delivered to the team's node.
    Delivered,
    /// The team's runtime or node refused it; it is not retried.
    Refused(Refused),
}

fn could_not_keep() -> Error {
    Error::new(
        ErrorKind::Unavailable,
        "this node could not keep the decision now; send it again",
    )
}

/// Keeps a decision signed by one of the devices of the account the caller acts as, after the checks that need no runtime
/// and no peer: the account, the org and team, the shape, the freshness, and the device's signature. That
/// the decider is the request's addressee needs the team's runtime, so the background task checks it and a
/// refusal shows in the decision log.
pub fn keep_signed(
    node: &Node,
    account: &Id,
    org: &Id,
    team: &Id,
    signed: Signed<Envelope>,
    note: DecisionNote,
) -> Result<Kept> {
    let (doc, place) = check_signed(node, account, org, team, &signed)?;
    let envelope = &signed.body;
    let is_local = node.runs_here(org, team);
    // The replica is read as the node's own account's: for anyone else it says nothing of them. A team on this node
    // tells it when it applies the decision.
    let answered = if !is_local && account == &node.account() {
        remote_answered(node, &doc.body, org, team, envelope)?
    } else {
        Answered::default()
    };
    let record = DecisionRecord::of(&signed, note, is_local).with_answered(answered);
    let _intake = node.intake();
    if let Some(kept) = already_kept(node, &record, envelope)? {
        return Ok(kept);
    }
    let parcel = Parcel::new(
        place.node,
        ParcelBody::Envelope(Box::new(signed)),
        &node.now_text(),
    );
    let parcel = numbered(node, parcel).map_err(|_| could_not_keep())?;
    node.store()
        .put_parcel(&parcel)
        .map_err(|_| could_not_keep())?;
    node.store()
        .append_decision(&record)
        .map_err(|_| could_not_keep())?;
    node.ring_outbox_bell();
    Ok(Kept::Queued(None))
}

/// Where an envelope that was kept before is now; none when the node has not kept it. A different
/// envelope under the same id is a conflict, since a client that resends sends the same one.
fn already_kept(node: &Node, record: &DecisionRecord, envelope: &Envelope) -> Result<Option<Kept>> {
    let id = envelope.id.as_str();
    let conflict = || {
        Error::new(
            ErrorKind::Conflict,
            "a different decision was already kept under this envelope id",
        )
    };
    let is_other = |parcel: &Parcel| matches!(&parcel.body, ParcelBody::Envelope(kept) if kept.body != *envelope);
    let logged = node
        .store()
        .recent_decisions(usize::MAX)
        .map_err(|_| could_not_keep())?
        .into_iter()
        .find(|one| one.id == envelope.id);
    if logged
        .as_ref()
        .is_some_and(|one| !one.is_of(envelope, &node.account()))
    {
        return Err(conflict());
    }
    if let Some(parcel) = node
        .store()
        .pending_parcels()
        .map_err(|_| could_not_keep())?
        .into_iter()
        .find(|parcel| parcel.id == id)
    {
        if is_other(&parcel) {
            return Err(conflict());
        }
        if logged.is_none() {
            node.store()
                .append_decision(record)
                .map_err(|_| could_not_keep())?;
        }
        return Ok(Some(Kept::Queued(parcel.last_error)));
    }
    if let Some(parcel) = node
        .store()
        .refused_parcels()
        .map_err(|_| could_not_keep())?
        .into_iter()
        .find(|parcel| parcel.id == id)
    {
        if is_other(&parcel) {
            return Err(conflict());
        }
        let code = parcel.last_code.as_deref().and_then(RefusalCode::parse);
        let message = parcel.last_error.unwrap_or_default();
        return Ok(Some(Kept::Refused(Refused::new(message, code))));
    }
    Ok(logged.map(|one| {
        if one.is_local {
            Kept::Applied
        } else {
            Kept::Delivered
        }
    }))
}

/// The background task's turn for a decision for a team on this node: applies it to the team's runtime.
/// A runtime or store that cannot act now is tried again; everything else is a refusal, which the decision
/// log shows with its reason.
pub(crate) async fn apply_here(node: &Node, signed: &Signed<Envelope>) -> Outcome {
    let envelope = &signed.body;
    match accept_envelope_for(
        node,
        &envelope.org,
        &envelope.team,
        signed.clone(),
        crate::unseen::Asker::Owner,
    )
    .await
    {
        Ok((_, answered)) => {
            note_answered(node, &envelope.id, answered);
            Outcome::Delivered
        }
        Err(error) if matches!(error.kind, ErrorKind::Unavailable | ErrorKind::Internal) => {
            Outcome::Unreachable(error.message)
        }
        Err(error) => {
            let message = error.reason.map_or(error.message, |reason| reason.text);
            Outcome::Refused(Refused::new(message, error.code))
        }
    }
}

/// Adds what the node learned of the request the decision answered (whom it answered for, and the request) to its
/// record, which was written before the node could know.
fn note_answered(node: &Node, id: &EnvelopeId, answered: Answered) {
    if answered == Answered::default() {
        return;
    }
    let _intake = node.intake();
    // The decision was applied already. A log that cannot be read is left as it is, and the note is lost, as it is
    // when the record cannot be replaced.
    let Ok(records) = node.store().recent_decisions(usize::MAX) else {
        return;
    };
    let logged = records.into_iter().find(|one| &one.id == id);
    if let Some(record) = logged {
        let _ = node
            .store()
            .replace_decision(&record.with_answered(answered));
    }
}
