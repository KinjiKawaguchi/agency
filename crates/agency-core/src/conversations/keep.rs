//! The member's home node takes a message from one of its clients, checks what needs no runtime and no peer, keeps it
//! in its outbox, and answers at once (docs/protocol.md, "Messages to agents"). A background task hands it to the team's
//! runtime (a team on this node) or to the team's node. For a team on another node, the home node keeps its own copy of
//! what its member signed, so that the member's record is never the team node's word (RED-73).
use super::{accept_message, pruned, ConversationRecord, MessageState, RecordEntry};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::outbox::{Outcome, Parcel, ParcelBody};
use agency_proto::conversation_answers::MessageOutcome;
use agency_proto::Id;
use agency_proto::{Kind, Message, Signed};

/// What became of a message a client sent: kept and on its way, or already taken where it was going.
pub type Kept = MessageOutcome;

/// Checks a signed message of this node's account and keeps it for its team. The same message again is answered as
/// where it is; another message under the same id is a conflict.
pub fn keep_message(node: &Node, org: &Id, team: &Id, signed: Signed<Message>) -> Result<Kept> {
    let to = checked(node, org, team, &signed)?;
    let _intake = node.intake();
    if let Some(kept) = already_kept(node, org, team, &signed)? {
        return Ok(kept);
    }
    let parcel = Parcel::new(
        to,
        ParcelBody::Message(Box::new(signed.clone())),
        &node.now_text(),
    );
    node.store()
        .put_parcel(&parcel)
        .map_err(|_| could_not_keep())?;
    if !node.runs_here(org, team) {
        keep_own_copy(node, org, team, &signed.body)?;
    }
    node.ring_outbox_bell();
    Ok(MessageOutcome::Queued)
}

/// What needs no runtime and no peer: the node's own account, where it was sent, its shape and freshness, and a device
/// signature of the account's member. Answers the origin of the team's node.
fn checked(node: &Node, org: &Id, team: &Id, signed: &Signed<Message>) -> Result<String> {
    let message = &signed.body;
    if message.account != node.account() {
        return Err(Error::new(
            ErrorKind::Forbidden,
            "this node sends only its own account's messages",
        ));
    }
    if &message.org != org || &message.team != team {
        return Err(Error::bad_request(
            "the message's org and team differ from where it was sent",
        ));
    }
    message.validate().map_err(Error::bad_request)?;
    if !message.is_fresh(node.now()) {
        return Err(Error::bad_request(
            "the message expired, or its time is too far ahead",
        ));
    }
    let doc = crate::orgs::load(node, org).map_err(|_| Error::not_found("not found"))?;
    let key = doc
        .body
        .device(&message.account, &signed.signer)
        .map(|(_, device)| device.public_key.clone())
        .ok_or_else(|| Error::unauthorized("not signed by one of the account's devices"))?;
    if !signed.verify(Kind::Message, &key) {
        return Err(Error::unauthorized(
            "the signature of the message does not match",
        ));
    }
    let place = doc
        .body
        .team(team)
        .ok_or_else(|| Error::not_found("not found"))?;
    Ok(place.node.clone())
}

/// Where a message that was kept before is now, or `None`.
fn already_kept(
    node: &Node,
    org: &Id,
    team: &Id,
    signed: &Signed<Message>,
) -> Result<Option<Kept>> {
    let id = signed.body.id.as_str();
    let is_other = |parcel: &Parcel| matches!(&parcel.body, ParcelBody::Message(kept) if kept.body != signed.body);
    let conflict = || {
        Error::new(
            ErrorKind::Conflict,
            "a different message was already kept under this id",
        )
    };
    if let Some(parcel) = node
        .store()
        .pending_parcels()
        .into_iter()
        .find(|parcel| parcel.id == id)
    {
        return if is_other(&parcel) {
            Err(conflict())
        } else {
            Ok(Some(MessageOutcome::Queued))
        };
    }
    if let Some(parcel) = node
        .store()
        .refused_parcels()
        .into_iter()
        .find(|parcel| parcel.id == id)
    {
        if is_other(&parcel) {
            return Err(conflict());
        }
        return Err(Error::new(
            ErrorKind::Conflict,
            parcel.last_error.unwrap_or_default(),
        ));
    }
    let record = node.store().conversation(org, team).into_iter().find(|record| {
        matches!(&record.entry, RecordEntry::Message { id: kept, .. } if kept == &signed.body.id)
    });
    match record.map(|record| record.entry) {
        Some(RecordEntry::Message { text, .. }) if text != signed.body.text => Err(conflict()),
        Some(_) => Ok(Some(MessageOutcome::Delivered)),
        None => Ok(None),
    }
}

/// For a team on another node: the member's own copy of what they signed, `queued` until the team's node says more.
fn keep_own_copy(node: &Node, org: &Id, team: &Id, message: &Message) -> Result<()> {
    let doc = crate::orgs::load(node, org)?;
    let member = doc
        .body
        .member(&message.account)
        .map(|person| person.id.clone())
        .ok_or_else(|| Error::internal("the account is no member of the org"))?;
    let record = ConversationRecord {
        member,
        participant: message.to.clone(),
        at: message.at.clone(),
        taken_at: node.now_text(),
        entry: RecordEntry::Message {
            id: message.id.clone(),
            text: message.text.clone(),
            state: MessageState::Queued,
            reason: None,
        },
    };
    let kept = node.store().conversation(org, team);
    let records = pruned([kept, vec![record]].concat(), node.now());
    node.store()
        .save_conversation(org, team, &records)
        .map_err(|_| could_not_keep())
}

fn could_not_keep() -> Error {
    Error::new(
        ErrorKind::Unavailable,
        "this node could not keep the message now; send it again",
    )
}

/// The background task's turn for a message for a team on this node: the team's node is this node.
pub(crate) async fn apply_here(node: &Node, signed: &Signed<Message>) -> Outcome {
    let message = &signed.body;
    match accept_message(node, &message.org, &message.team, signed.clone()).await {
        Ok(_) => Outcome::Delivered,
        Err(error) if matches!(error.kind, ErrorKind::Unavailable | ErrorKind::Internal) => {
            Outcome::Unreachable(error.message)
        }
        Err(error) => Outcome::Refused(error.message),
    }
}

/// After the outbox settled a message for a team on another node: a refusal or an expiry is said on the member's own
/// copy. A delivery changes nothing here: the team's node says what became of it next.
pub(crate) fn settled(node: &Node, parcel: &Parcel, outcome: &Outcome) -> Result<()> {
    let (ParcelBody::Message(signed), Outcome::Refused(reason)) = (&parcel.body, outcome) else {
        return Ok(());
    };
    let message = &signed.body;
    if node.runs_here(&message.org, &message.team) {
        return Ok(());
    }
    let state = if message.is_expired(node.now()) {
        MessageState::Expired
    } else {
        MessageState::Refused
    };
    let records: Vec<ConversationRecord> = node
        .store()
        .conversation(&message.org, &message.team)
        .into_iter()
        .map(|record| match record.entry {
            RecordEntry::Message { id, text, .. } if id == message.id => ConversationRecord {
                entry: RecordEntry::Message {
                    id,
                    text,
                    state,
                    reason: (state == MessageState::Refused).then(|| reason.clone()),
                },
                ..record
            },
            _ => record,
        })
        .collect();
    node.store()
        .save_conversation(&message.org, &message.team, &records)
}
