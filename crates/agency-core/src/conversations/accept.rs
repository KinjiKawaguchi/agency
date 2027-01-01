//! The team's node takes a member's message for one of its agents only after it has checked it, in this order: its
//! shape and where it was sent; that a device listed under the member whose account the message names signed it (an
//! unknown org, a non-member, an unknown or removed device and a wrong signature are all refused like an unknown team);
//! that the team runs here; its freshness; that the member is the team's owner; that its id was not taken before; the
//! rate; and that the team's runtime offers that agent now. Only then is the runtime given its words.
use super::{refusal, store, with_state, ConversationRecord, MessageState, RecordEntry};
use crate::agent_keys::mapping_here;
use crate::config::HostedTeam;
use crate::decisions::Accepted;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::unseen;
use crate::views;
use agency_proto::clock::Duration;
use agency_proto::conversation::RuntimeMessage;
use agency_proto::org::{printable, OrgDefinition, Person, SignedOrg};
use agency_proto::view::PersonKind;
use agency_proto::{Custody, Id, Kind, Message, Signed, Timestamp};

/// The most messages the team's node takes from one member for one team in an hour: it bounds what a runaway or a
/// stolen client can make an agent spend. One beyond is answered as "cannot act now", and the outbox tries it again
/// until the message expires.
pub const MESSAGES_PER_HOUR: usize = 30;

/// Checks a member's message for an agent of a team on this node and hands it to the team's runtime. The runtime calls
/// (up to 20 seconds each) are made without the node's write lock, so the message's slot is reserved under the lock first:
/// its id is taken and its entry kept as `queued`, which the rate counts, so that messages sent at once still stop at the
/// limit and a copy is a duplicate at once. A refusal keeps the entry as `refused`; a runtime that cannot act now frees
/// the slot, so that the outbox's next try is taken anew.
pub async fn accept_message(
    node: &Node,
    org: &Id,
    team: &Id,
    signed: Signed<Message>,
    asker: crate::unseen::Asker,
) -> Result<Accepted> {
    let (hosted, doc, person) = checked(node, org, team, &signed, asker)?;
    let message = &signed.body;
    if crate::strict_records::is_message_taken(node, &message.id)? {
        return Ok(Accepted::Duplicate);
    }
    check_agent(node, &hosted, &message.to).await?;
    {
        let _guard = node.write_lock().lock().await;
        if crate::strict_records::is_message_taken(node, &message.id)? {
            return Ok(Accepted::Duplicate);
        }
        let kept = crate::strict_records::conversation_to_keep(node, org, team)?;
        check_rate(node, &kept, &person.id)?;
        node.store()
            .record_message_taken(&message.id, &node.now_text())?;
        keep(node, org, team, &person.id, message)?;
    }
    let handed = handed(&hosted, &doc, &person, signed.clone())?;
    let answer = node.runtime().message(&hosted, handed).await;
    let Err(refusal) = answer else {
        return Ok(Accepted::Applied);
    };
    let error = message_refusal(refusal);
    let _guard = node.write_lock().lock().await;
    settle_refusal(node, org, team, message, &error)?;
    Err(error)
}

/// What a runtime's refusal leaves: a 400 or a 404 is final, and the entry says `refused` with the node's own words; any
/// other failure frees the slot (the id and the entry), since the outbox tries the same message again.
fn settle_refusal(
    node: &Node,
    org: &Id,
    team: &Id,
    message: &Message,
    error: &Error,
) -> Result<()> {
    let is_final = matches!(error.kind, ErrorKind::BadRequest | ErrorKind::NotFound);
    let kept = crate::strict_records::conversation_to_keep(node, org, team)?;
    let records = if is_final {
        with_state(
            kept,
            &message.id,
            MessageState::Refused,
            Some(error.message.clone()),
        )
    } else {
        node.store().forget_message_taken(&message.id)?;
        kept.into_iter()
            .filter(|record| !record.is_message(&message.id))
            .collect()
    };
    store(node, org, team, records)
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
fn message_refusal(error: agency_proto::runtime::RuntimeError) -> Error {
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
fn keep(node: &Node, org: &Id, team: &Id, member: &Id, message: &Message) -> Result<()> {
    let kept = crate::strict_records::conversation_to_keep(node, org, team)?;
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
        },
        seq: 0,
        handed_at: None,
    };
    store(node, org, team, [kept, vec![record]].concat())
}
