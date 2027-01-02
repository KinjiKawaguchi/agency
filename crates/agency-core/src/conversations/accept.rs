//! The team's node takes a member's message for one of its agents only after it has checked it, in this order: its
//! shape and where it was sent; that a device listed under the member whose account the message names signed it (an
//! unknown org, a non-member, an unknown or removed device and a wrong signature are all refused like an unknown team);
//! that the team runs here; its freshness; that the member is the team's owner; that its id was not taken before; the
//! rate; and that the team's runtime offers that agent now. Only then is the runtime given its words.
use super::{is_known, refusal, store, with_state, ConversationRecord, MessageState, RecordEntry};
use crate::agent_keys::mapping_here;
use crate::config::HostedTeam;
use crate::decisions::Accepted;
use crate::error::{Error, ErrorKind, Result};
use crate::in_hand::Held;
use crate::node::Node;
use crate::ports::TakenMessage;
use crate::unseen;
use crate::views;
use agency_proto::clock::Duration;
use agency_proto::conversation::RuntimeMessage;
use agency_proto::org::{printable, OrgDefinition, Person, SignedOrg};
use agency_proto::runtime::RuntimeError;
use agency_proto::view::PersonKind;
use agency_proto::{Custody, Id, Kind, Message, Signed, Timestamp};

/// The most messages the team's node takes from one member for one team in an hour: it bounds what a runaway or a
/// stolen client can make an agent spend. One beyond is answered as "cannot act now", and the outbox tries it again
/// until the message expires.
pub const MESSAGES_PER_HOUR: usize = 30;

/// Checks a member's message for an agent of a team on this node and hands it to the team's runtime. The runtime calls
/// (up to 20 seconds each) are made without the node's write lock, so the message's slot is reserved under the lock first:
/// its id is taken with a mark that it is in hand and its entry kept as `queued`, which the rate counts, so that messages
/// sent at once still stop at the limit. A copy is a duplicate once the runtime took the message or refused it for good,
/// and is told to come again while the message is in hand (`copy_of`). `settle_refusal` says what a failure leaves.
///
/// The caller runs this to its end: one that drops it leaves the mark, and the next copy is handed over again.
pub async fn accept_message(
    node: &Node,
    org: &Id,
    team: &Id,
    signed: Signed<Message>,
    asker: crate::unseen::Asker,
) -> Result<Accepted> {
    let (hosted, doc, person) = checked(node, org, team, &signed, asker)?;
    let message = &signed.body;
    if let Some(copy) = copy_of(node, message)? {
        return Ok(copy);
    }
    check_agent(node, &hosted, &message.to).await?;
    let handed = handed(&hosted, &doc, &person, signed.clone())?;
    let (_held, is_repeat) = {
        let _guard = node.write_lock().lock().await;
        match reserve(node, message, &person.id)? {
            Reserved::Held { held, is_repeat } => (held, is_repeat),
            Reserved::Copy(copy) => return Ok(copy),
        }
    };
    let answer = node.runtime().message(&hosted, handed).await;
    let _guard = node.write_lock().lock().await;
    let Err(refusal) = answer else {
        note_settled(node, message);
        return Ok(Accepted::Applied);
    };
    settle_refusal(node, message, &refusal, is_repeat)
}

/// What a copy of a taken id is told: `duplicate` once the message is settled, and "send it again later" while this node
/// has it in hand, since the runtime may yet fail and the sender lets a duplicate go. None while nothing is known of it,
/// for an id that is not taken and for one whose hand-over was cut short: a runtime stores nothing twice for the same id,
/// so it is handed over again. An id that is not taken is known when this node told its writer how it ended, and stopped
/// before its outbox let it go. What the store says is read once: a hand-over may end between two reads.
fn copy_of(node: &Node, message: &Message) -> Result<Option<Accepted>> {
    match crate::strict_records::message_taken(node, &message.id)? {
        Some(TakenMessage::Settled) => Ok(Some(Accepted::Duplicate)),
        Some(TakenMessage::InHand) if node.in_hand().holds(&message.id) => Err(in_hand()),
        None | Some(TakenMessage::InHand) => {
            let kept =
                crate::strict_records::conversation_to_keep(node, &message.org, &message.team)?;
            Ok(is_known(&kept, &message.id).then_some(Accepted::Duplicate))
        }
    }
}

fn in_hand() -> Error {
    Error::new(
        ErrorKind::Unavailable,
        "the message is being handed to the team's runtime; send it again later",
    )
}

/// What a message finds when its slot is asked for.
enum Reserved<'a> {
    Held {
        held: Held<'a>,
        /// It was handed over before, and how that ended is not known.
        is_repeat: bool,
    },
    Copy(Accepted),
}

/// Takes the message in hand and keeps its id and its entry, within the member's rate. The caller holds the write lock.
fn reserve<'a>(node: &'a Node, message: &Message, member: &Id) -> Result<Reserved<'a>> {
    if let Some(copy) = copy_of(node, message)? {
        return Ok(Reserved::Copy(copy));
    }
    let held = node.in_hand().take(&message.id).ok_or_else(in_hand)?;
    let kept = crate::strict_records::conversation_to_keep(node, &message.org, &message.team)?;
    let (own, others): (Vec<_>, Vec<_>) = kept
        .into_iter()
        .partition(|record| record.is_message(&message.id));
    // A message whose hand-over was cut short has its entry, and does not count against itself.
    check_rate(node, &others, member)?;
    node.store()
        .record_message_in_hand(&message.id, &node.now_text())?;
    let is_repeat = !own.is_empty();
    if !is_repeat {
        keep(node, message, member, others)?;
    }
    Ok(Reserved::Held { held, is_repeat })
}

/// The message is settled: the runtime took it. A mark that cannot be taken away leaves it as one that was cut short: a
/// copy is handed over again, which the runtime stores nothing for.
fn note_settled(node: &Node, message: &Message) {
    if let Err(error) = node.store().settle_message_in_hand(&message.id) {
        let line = format!(
            "that the runtime of {}/{} took a message could not be written down: {error}",
            message.org, message.team
        );
        node.journal().warn("conversations", &line);
    }
}

/// What a runtime's failure leaves. It never undoes what is known by now: a message that the runtime's own conversation
/// told of meanwhile is settled, as if the runtime had answered. The entry and the mark of a message that the runtime may
/// have stored stay as they are, and the next copy is handed over again: one that was handed over before, and one whose
/// runtime ran and gave no answer that can be read. Else a 400 or a 404 is final, and the entry says `refused` with the
/// node's own words, and any other failure frees the slot (the id and the entry), since the outbox tries the same message
/// again.
fn settle_refusal(
    node: &Node,
    message: &Message,
    failure: &RuntimeError,
    is_repeat: bool,
) -> Result<Accepted> {
    let (org, team) = (&message.org, &message.team);
    let kept = crate::strict_records::conversation_to_keep(node, org, team)?;
    if is_known(&kept, &message.id) {
        note_settled(node, message);
        return Ok(Accepted::Applied);
    }
    let error = message_refusal(failure);
    if is_repeat || failure.may_have_acted() {
        return Err(error);
    }
    if failure.is_refusal() {
        let reason = Some(error.message.clone());
        let refused = with_state(kept, &message.id, MessageState::Refused, reason);
        store(node, org, team, refused)?;
        node.store().settle_message_in_hand(&message.id)?;
        return Err(error);
    }
    node.store().forget_message_taken(&message.id)?;
    let others = kept
        .into_iter()
        .filter(|record| !record.is_message(&message.id))
        .collect();
    store(node, org, team, others)?;
    Err(error)
}

/// Everything that needs no runtime and no lock: shape, where it was sent, who signed it, that the team runs here, its
/// freshness (before its id is asked), that the writer owns the team, and the custody of the key that signed it.
fn checked(
    node: &Node,
    org: &Id,
    team: &Id,
    signed: &Signed<Message>,
    asker: crate::unseen::Asker,
) -> Result<(HostedTeam, SignedOrg, Person)> {
    let message = &signed.body;
    message.validate().map_err(Error::bad_request)?;
    if &message.org != org || &message.team != team {
        return Err(Error::bad_request(refusal::MISPLACED));
    }
    let doc = crate::unseen::definition_for(node, org, asker)?.map(|doc| (*doc).clone());
    let (person, custody) = signer(doc.as_ref(), signed)?;
    let person = person.clone();
    let doc = doc.ok_or_else(|| Error::internal("the org's definition is gone"))?;
    // A team that moved away is not served here any more: its refusal names where it went.
    crate::team_moves::refuse_if_moved_away(node, org, team)?;
    let Some(hosted) = node.hosted(org, team) else {
        return Err(unseen::refused_member(format!(
            "a message from {} for {org}/{team}, which does not run on this node",
            message.account
        )));
    };
    if !message.is_fresh(node.now()) {
        return Err(Error::bad_request(refusal::NOT_FRESH));
    }
    check_owner(&hosted, &person.id)?;
    check_custody(&hosted, &doc.body, custody)?;
    Ok((hosted, doc, person))
}

/// The member who wrote it, and where the signing device keeps its key: a device listed under the member whose account
/// the message names, whose key the signature matches. A removed device is no longer listed, and its key is revoked so
/// it can never be listed again. Every failure is refused alike, after one signature check, as for an envelope.
fn signer<'a>(
    doc: Option<&'a SignedOrg>,
    signed: &Signed<Message>,
) -> Result<(&'a Person, Custody)> {
    let message = &signed.body;
    let definition = doc.map(|doc| &doc.body);
    let found =
        definition.and_then(|definition| definition.device(&message.account, &signed.signer));
    let is_valid = unseen::check(
        signed,
        Kind::Message,
        found.map(|(_, device)| &device.public_key),
    );
    let (account, device) = (&message.account, &signed.signer);
    match (definition, found) {
        (None, _) => Err(unseen::refused(format!(
            "a message from {account} for {}, an org this node does not have",
            message.org
        ))),
        (Some(_), None) => Err(unseen::refused(format!(
            "a message from {account} signed as {device}, which is not one of their devices"
        ))),
        (Some(_), Some(_)) if !is_valid => Err(unseen::refused(format!(
            "a message from {account} whose signature does not match device {device}"
        ))),
        (Some(_), Some((person, listed))) => Ok((person, listed.custody())),
    }
}

/// Only a device whose key is kept as the team takes (`talk.custody`, the org's definition's when it sets it, the
/// hardware only by default) writes to its agents: no key a file holds, whoever's it is. The owner is told why, so they
/// write from a device that may. The definition is read at each message, so a change of it needs no restart.
pub(crate) fn check_custody(
    hosted: &HostedTeam,
    definition: &OrgDefinition,
    custody: Custody,
) -> Result<()> {
    let taken = hosted.talk_custody(Some(definition)).map_err(|why| {
        Error::new(
            ErrorKind::Forbidden,
            format!("{}: {why}", refusal::TAKES_NONE),
        )
    })?;
    if taken.contains(&custody) {
        return Ok(());
    }
    Err(Error::new(ErrorKind::Forbidden, refusal::CUSTODY))
}

/// What the writer is told of a runtime's refusal: the node's own words, and the runtime's one reason word when it is one
/// of the protocol's (docs/protocol.md, "agency-runtime/1"); never the runtime's own text.
fn message_refusal(error: &RuntimeError) -> Error {
    match error.status {
        400 => {
            let reason = refusal::RUNTIME_REASONS
                .into_iter()
                .find(|word| *word == error.message);
            Error::bad_request(match reason {
                Some(word) => format!("{}: {word}", refusal::RUNTIME_REFUSED),
                None => refusal::RUNTIME_REFUSED.to_owned(),
            })
        }
        404 => Error::not_found(refusal::NO_AGENT),
        _ => Error::new(
            ErrorKind::Unavailable,
            "the team's runtime cannot take the message now",
        ),
    }
}

/// Only the team's owner writes to its agents: not another member, not a guest, and not the org's root as such. No
/// place on the org chart gives a say here. Whoever is refused is told the same words, which say nothing of the team
/// or its agents.
pub(crate) fn check_owner(hosted: &HostedTeam, person: &Id) -> Result<()> {
    if &hosted.owner == person {
        return Ok(());
    }
    Err(Error::new(ErrorKind::Forbidden, refusal::OWNER_ONLY))
}

/// At most `MESSAGES_PER_HOUR` messages from one member to one team in the last hour.
pub(crate) fn check_rate(node: &Node, kept: &[ConversationRecord], member: &Id) -> Result<()> {
    let since = node.now() - Duration::hours(1);
    let recent = kept
        .iter()
        .filter(|record| &record.member == member)
        .filter(|record| matches!(record.entry, RecordEntry::Message { .. }))
        // When this node took it, never the message's own `at`, which the writing device chooses.
        .filter(|record| agency_proto::clock::parse(&record.taken_at).is_some_and(|at| at > since))
        .count();
    if recent < MESSAGES_PER_HOUR {
        return Ok(());
    }
    Err(Error::new(
        ErrorKind::Unavailable,
        format!("{MESSAGES_PER_HOUR} messages to this team in the last hour; it is tried again"),
    ))
}

pub(crate) fn is_offered(view: &agency_proto::TeamView, to: &str) -> bool {
    view.people
        .iter()
        .any(|person| person.kind == PersonKind::Agent && person.talk_target() == Some(to))
}

/// The team's runtime offers that agent now: a participant of kind `agent` whose `talkWith` is the message's `to`.
pub(crate) async fn check_agent(node: &Node, hosted: &HostedTeam, to: &str) -> Result<()> {
    if mapping_here(node, &hosted.org, &hosted.team, to)?.is_removed() {
        return Err(Error::not_found(refusal::NO_AGENT));
    }
    let view = views::runtime_view(node, hosted).await?;
    if is_offered(&view, to) {
        return Ok(());
    }
    Err(Error::not_found(refusal::NO_AGENT))
}

/// What the runtime is given: the message as the device signed it, the org's definition as this node holds it (the
/// root's latest version), and the node's names for the writer.
fn handed(
    hosted: &HostedTeam,
    doc: &SignedOrg,
    person: &Person,
    signed: Signed<Message>,
) -> Result<RuntimeMessage> {
    let expires = signed
        .body
        .expires_at()
        .ok_or_else(|| Error::bad_request("malformed time"))?;
    let expires_at = Timestamp::parse(&agency_proto::clock::format(expires))
        .map_err(|_| Error::internal("an expiry that is no timestamp"))?;
    Ok(RuntimeMessage {
        signed,
        definition: doc.clone(),
        by: person.id.clone(),
        by_participant: views::viewer_name(hosted, &person.id).unwrap_or_else(|| "owner".into()),
        by_label: printable(&person.label),
        expires_at,
    })
}

/// Keeps the message as `queued` in its conversation, and drops what is past the limits.
fn keep(node: &Node, message: &Message, member: &Id, kept: Vec<ConversationRecord>) -> Result<()> {
    let record = ConversationRecord {
        member: member.clone(),
        participant: message.to.clone(),
        at: message.at.clone(),
        taken_at: node.now_text(),
        entry: RecordEntry::Message {
            id: message.id.clone(),
            text: message.text.clone(),
            state: MessageState::Queued,
            reason: None,
            is_unconfirmed: false,
        },
        seq: 0,
        handed: None,
    };
    store(
        node,
        &message.org,
        &message.team,
        [kept, vec![record]].concat(),
    )
}
