//! The member's home node takes a message from one of its clients, checks what needs no runtime and no peer, keeps it
//! in its outbox, and answers at once (docs/protocol.md, "Messages to agents"). A background task hands it to the team's
//! runtime (a team on this node) or to the team's node. For a team on another node, the home node keeps its own copy of
//! what its member signed, so that the member's record is never the team node's word (RED-73).
use super::{
    accept_message, ended_here, gone, is_answered, is_known, refusal, store, ConversationRecord,
    Handed, MessageState, RecordEntry,
};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::outbox::{Outcome, Parcel, ParcelBody};
use crate::ports::TakenMessage;
use agency_proto::conversation_answers::MessageOutcome;
use agency_proto::refusal::RefusalCode;
use agency_proto::Id;
use agency_proto::{Kind, Message, Signed};

/// What became of a message a client sent: kept and on its way, or already taken where it was going.
pub type Kept = MessageOutcome;

/// The most messages that wait in this node's outbox for one team: a team's node that does not answer holds back no more.
pub const MOST_WAITING_PER_TEAM: usize = 30;

/// Checks a signed message of this node's account and keeps it for its team. The same message again is answered as
/// where it is; another message under the same id is a conflict. For a team on another node the member's own copy is
/// written before the parcel, and taken back when the parcel cannot be, so that no parcel goes out without it.
pub fn keep_message(node: &Node, org: &Id, team: &Id, signed: Signed<Message>) -> Result<Kept> {
    let to = checked(node, org, team, &signed)?;
    let _intake = node.intake();
    let is_here = node.runs_here(org, team);
    let has_copy = match already_kept(node, org, team, is_here, &signed)? {
        Found::Answer(kept) => return Ok(kept),
        Found::CopyOnly => true,
        Found::Nothing => false,
    };
    check_waiting(node, org, team)?;
    let writes_copy = !is_here && !has_copy;
    if writes_copy {
        keep_own_copy(node, org, team, &signed.body)?;
    }
    let parcel = Parcel::new(
        to,
        ParcelBody::Message(Box::new(signed.clone())),
        &node.now_text(),
    );
    if node.store().put_parcel(&parcel).is_err() {
        if writes_copy {
            // Best effort: a conversation that cannot be read is left as it is.
            if let Ok(kept) = node.store().conversation(org, team) {
                let others = kept
                    .into_iter()
                    .filter(|record| !record.is_message(&signed.body.id));
                let _ = store(node, org, team, others.collect());
            }
        }
        return Err(could_not_keep());
    }
    node.ring_outbox_bell();
    Ok(MessageOutcome::Queued)
}

/// At most `MOST_WAITING_PER_TEAM` messages wait for one team; one more is answered as "cannot keep it now".
fn check_waiting(node: &Node, org: &Id, team: &Id) -> Result<()> {
    let waiting = node
        .store()
        .pending_parcels()
        .map_err(|_| could_not_keep())?
        .into_iter()
        .filter(|parcel| matches!(&parcel.body, ParcelBody::Message(kept) if &kept.body.org == org && &kept.body.team == team))
        .count();
    if waiting < MOST_WAITING_PER_TEAM {
        return Ok(());
    }
    Err(Error::new(
        ErrorKind::Unavailable,
        format!("{MOST_WAITING_PER_TEAM} messages already wait for this team; send it again later"),
    ))
}

/// What needs no runtime and no peer: the node's own account, where it was sent, its shape and freshness, and a device
/// signature of the account's member. Answers the origin of the team's node.
fn checked(node: &Node, org: &Id, team: &Id, signed: &Signed<Message>) -> Result<String> {
    let message = &signed.body;
    if message.account != node.account() {
        return Err(Error::new(
            ErrorKind::Forbidden,
            "this node sends only its own account's messages",
        )
        .with_code(RefusalCode::MessageNotAllowed));
    }
    if &message.org != org || &message.team != team {
        return Err(Error::bad_request(refusal::MISPLACED));
    }
    message.validate().map_err(Error::bad_request)?;
    if !message.is_fresh(node.now()) {
        return Err(Error::bad_request(refusal::NOT_FRESH));
    }
    let doc = gone::definition(node, org, "not found")?;
    let key = doc
        .body
        .device(&message.account, &signed.signer)
        .map(|(_, device)| device.public_key.clone())
        .ok_or_else(|| {
            Error::unauthorized(
                "not signed by one of the account's devices",
                RefusalCode::DeviceNotListed,
            )
        })?;
    if !signed.verify(Kind::Message, &key) {
        return Err(Error::unauthorized(
            "the signature of the message does not match",
            RefusalCode::SignatureDoesNotMatch,
        ));
    }
    Ok(gone::place(node, &doc.body, team, "not found")?.node)
}

/// What this node has of a message it is sent again.
enum Found {
    /// It was kept, and this is where it is.
    Answer(Kept),
    /// For a team on another node, the member's copy is kept and its parcel is not: it goes out again.
    CopyOnly,
    Nothing,
}

/// Where a message that was kept before is now. A refusal and an expiry are answered as a conflict with this node's
/// own words, and so is whatever else this node holds under the id (another message, or an envelope, a device change or an
/// org version in its outbox): only this message itself is answered as where it is.
fn already_kept(
    node: &Node,
    org: &Id,
    team: &Id,
    is_here: bool,
    signed: &Signed<Message>,
) -> Result<Found> {
    let message = &signed.body;
    let id = message.id.as_str();
    let is_other = |parcel: &Parcel| !matches!(&parcel.body, ParcelBody::Message(kept) if kept.body == *message);
    let conflict = || {
        Error::new(
            ErrorKind::Conflict,
            "something else was already kept under this id",
        )
    };
    let pending = node
        .store()
        .pending_parcels()
        .map_err(|_| could_not_keep())?
        .into_iter()
        .find(|parcel| parcel.id == id);
    if let Some(parcel) = pending {
        return if is_other(&parcel) {
            Err(conflict())
        } else {
            Ok(Found::Answer(MessageOutcome::Queued))
        };
    }
    let refused = node
        .store()
        .refused_parcels()
        .map_err(|_| could_not_keep())?
        .into_iter()
        .find(|parcel| parcel.id == id);
    if let Some(parcel) = refused {
        if is_other(&parcel) {
            return Err(conflict());
        }
        if has_arrived(node, message)? {
            return Ok(Found::Answer(MessageOutcome::Delivered));
        }
        let reason = parcel
            .last_error
            .unwrap_or_else(|| refusal::REFUSED_BY_TEAM_NODE.to_owned());
        return Err(Error::new(ErrorKind::Conflict, reason));
    }
    let kept = crate::strict_records::conversation_to_keep(node, org, team)?;
    let Some(record) = kept
        .into_iter()
        .find(|record| record.is_message(&message.id))
    else {
        return Ok(Found::Nothing);
    };
    let RecordEntry::Message {
        text,
        state,
        reason,
        ..
    } = record.entry
    else {
        return Ok(Found::Nothing);
    };
    if text != message.text || record.participant != message.to || record.at != message.at {
        return Err(conflict());
    }
    match state {
        MessageState::Queued if !is_here => Ok(Found::CopyOnly),
        MessageState::Queued | MessageState::Delivered => {
            Ok(Found::Answer(MessageOutcome::Delivered))
        }
        MessageState::Refused => Err(Error::new(
            ErrorKind::Conflict,
            reason.unwrap_or_else(|| refusal::REFUSED_BY_TEAM_NODE.to_owned()),
        )),
        MessageState::Expired => Err(Error::new(
            ErrorKind::Conflict,
            crate::outbox::EXPIRED_REASON,
        )),
    }
}

/// Whether the conversation says that a message arrived which the outbox gave up: it was delivered, or answered.
fn has_arrived(node: &Node, message: &Message) -> Result<bool> {
    let kept = crate::strict_records::conversation_to_keep(node, &message.org, &message.team)?;
    let is_delivered = |record: &ConversationRecord| matches!(&record.entry, RecordEntry::Message { id, state: MessageState::Delivered, .. } if id == &message.id);
    Ok(kept.iter().any(is_delivered) || is_answered(&kept, &message.id))
}

/// The member's record of a message they signed, in `state`.
fn record_of(
    node: &Node,
    org: &Id,
    message: &Message,
    state: MessageState,
    reason: Option<String>,
) -> Result<ConversationRecord> {
    let doc = crate::orgs::load(node, org)?;
    let member = doc
        .body
        .member(&message.account)
        .map(|person| person.id.clone())
        .ok_or_else(|| Error::internal("the account is no member of the org"))?;
    Ok(ConversationRecord {
        member,
        participant: message.to.clone(),
        at: message.at.clone(),
        taken_at: node.now_text(),
        entry: RecordEntry::Message {
            id: message.id.clone(),
            text: message.text.clone(),
            state,
            reason,
            is_unconfirmed: false,
        },
        seq: 0,
        handed: None,
    })
}

/// For a team on another node: the member's own copy of what they signed, `queued` until the team's node says more.
fn keep_own_copy(node: &Node, org: &Id, team: &Id, message: &Message) -> Result<()> {
    let record = record_of(node, org, message, MessageState::Queued, None)?;
    let kept = crate::strict_records::conversation_to_keep(node, org, team)?;
    store(node, org, team, [kept, vec![record]].concat()).map_err(|_| could_not_keep())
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
    match accept_message(
        node,
        &message.org,
        &message.team,
        signed.clone(),
        crate::unseen::Asker::Owner,
    )
    .await
    {
        Ok(_) => {
            // Also for a duplicate: this node may have stopped after the message was settled and before this was noted.
            let _guard = node.write_lock().lock().await;
            note_handed(node, message, &node.url());
            Outcome::Delivered
        }
        Err(error) if matches!(error.kind, ErrorKind::Unavailable | ErrorKind::Internal) => {
            Outcome::Unreachable(error.message)
        }
        Err(error) => Outcome::Refused(error.message.into()),
    }
}

/// The team's node at `origin` took the message, this node too once its runtime did. The message is where it was sent: a
/// copy that cannot be written only leaves out since when it waits there.
fn note_handed(node: &Node, message: &Message, origin: &str) {
    if let Err(error) = keep_handed(node, message, origin) {
        let line = format!(
            "when the node of {}/{} took a message could not be written down: {error}",
            message.org, message.team
        );
        node.journal().warn("conversations", &line);
    }
}

/// The member's copy says which node took the message, and when (`waits_on`). It is no change of the entry, which keeps
/// its place in the order. A message that is sent to the same node again keeps its first time.
fn keep_handed(node: &Node, message: &Message, origin: &str) -> Result<()> {
    let _intake = node.intake();
    let kept = crate::strict_records::conversation_to_keep(node, &message.org, &message.team)?;
    let handed = Handed {
        node: origin.to_owned(),
        at: node.now_text(),
    };
    let is_noted = |one: &Handed| crate::team_moves::is_same_origin(&one.node, origin);
    let records = kept
        .into_iter()
        .map(|record| match record.is_message(&message.id) {
            true => ConversationRecord {
                handed: record
                    .handed
                    .filter(is_noted)
                    .or_else(|| Some(handed.clone())),
                ..record
            },
            false => record,
        })
        .collect();
    store(node, &message.org, &message.team, records)
}

/// For a team on this node, when the outbox lets a message go that the team did not take: the conversation says `refused`
/// with the node's reason, or `expired`, so that the member sees what became of a message this node answered with 202. A
/// message that the conversation holds as `queued` was cut short, and is changed, until the runtime tells more of it; one
/// that it does not hold was never handed over, and its end is certain. One that is settled, or of which more
/// is known, is left as it is: the runtime took it, or its own refusal has its record. Written under the team's write
/// lock, as the team's other writes are, through `store`.
pub(crate) async fn refused_here(
    node: &Node,
    message: &Message,
    state: MessageState,
    reason: Option<String>,
) -> Result<()> {
    let _guard = node.write_lock().lock().await;
    let kept = crate::strict_records::conversation_to_keep(node, &message.org, &message.team)?;
    let taken = crate::strict_records::message_taken(node, &message.id)?;
    // The note of who has the message outlives its id, which is kept for the replay window only.
    let is_noted = |record: &ConversationRecord| record.handed.is_some();
    let own = kept.iter().find(|record| record.is_message(&message.id));
    let is_settled = taken == Some(TakenMessage::Settled) || own.is_some_and(is_noted);
    let records = match own {
        Some(_) if is_settled || is_known(&kept, &message.id) => return Ok(()),
        Some(_) => ended_here(kept, &message.id, state, reason),
        None => {
            let record = record_of(node, &message.org, message, state, reason)?;
            [kept, vec![record]].concat()
        }
    };
    store(node, &message.org, &message.team, records)
}

/// After the outbox settled a message for a team on another node: a refusal or an expiry is said on the member's own
/// copy, unless more is known of it by now: a try this node stopped waiting for may have reached the agent. It is this
/// node's own word, and what the team's node tells later holds instead. After a
/// delivery only which node took it is noted: that node says what became of it next. A team on this node is
/// `refused_here`'s, under the write lock.
pub(crate) fn settled(node: &Node, parcel: &Parcel, outcome: &Outcome) -> Result<()> {
    let ParcelBody::Message(signed) = &parcel.body else {
        return Ok(());
    };
    let message = &signed.body;
    if node.runs_here(&message.org, &message.team) {
        return Ok(());
    }
    let reason = match outcome {
        Outcome::Refused(refused) => &refused.message,
        Outcome::Delivered => {
            note_handed(node, message, &parcel.to);
            return Ok(());
        }
        Outcome::Unreachable(_) => return Ok(()),
    };
    let state = if message.is_expired(node.now()) {
        MessageState::Expired
    } else {
        MessageState::Refused
    };
    // The member's copy is also written by `keep_message`, under the same lock; the outbox holds no lock here.
    let _intake = node.intake();
    let kept = crate::strict_records::conversation_to_keep(node, &message.org, &message.team)?;
    if is_known(&kept, &message.id) {
        return Ok(());
    }
    let reason = (state == MessageState::Refused).then(|| reason.clone());
    store(
        node,
        &message.org,
        &message.team,
        ended_here(kept, &message.id, state, reason),
    )
}
