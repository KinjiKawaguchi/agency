//! The team's node takes a member's message for one of its agents only after it has checked it, in this order: its
//! shape and where it was sent; that a device listed under the member whose account the message names signed it (an
//! unknown org, a non-member, an unknown or removed device and a wrong signature are all refused like an unknown team);
//! that the team runs here; its freshness; that the member is the team's owner; that its id was not taken before; the
//! rate; and that the team's runtime offers that agent now. Only then is the runtime given its words.
use super::{pruned, ConversationRecord, MessageState, RecordEntry};
use crate::config::HostedTeam;
use crate::decisions::{runtime_refusal, Accepted};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::unseen;
use crate::views;
use agency_proto::clock::Duration;
use agency_proto::conversation::RuntimeMessage;
use agency_proto::org::{printable, Person, SignedOrg};
use agency_proto::view::PersonKind;
use agency_proto::{Id, Kind, Message, Signed, Timestamp};

/// The most messages the team's node takes from one member for one team in an hour: it bounds what a runaway or a
/// stolen client can make an agent spend. One beyond is answered as "cannot act now", and the outbox tries it again
/// until the message expires.
pub const MESSAGES_PER_HOUR: usize = 30;

/// Checks a member's message for an agent of a team on this node and hands it to the team's runtime.
pub async fn accept_message(
    node: &Node,
    org: &Id,
    team: &Id,
    signed: Signed<Message>,
) -> Result<Accepted> {
    let message = &signed.body;
    message.validate().map_err(Error::bad_request)?;
    if &message.org != org || &message.team != team {
        return Err(Error::bad_request(
            "the message's org and team differ from where it was sent",
        ));
    }
    let doc = node.store().load_org(org);
    let person = signer(doc.as_ref(), &signed)?.clone();
    let doc = doc.ok_or_else(|| Error::internal("the org's definition is gone"))?;
    let Some(hosted) = node.hosted(org, team) else {
        return Err(unseen::refused_member(format!(
            "a message from {} for {org}/{team}, which does not run on this node",
            message.account
        )));
    };
    if !message.is_fresh(node.now()) {
        return Err(Error::bad_request(
            "the message expired, or its time is too far ahead",
        ));
    }
    check_owner(&hosted, &person.id)?;
    let _guard = node.write_lock().lock().await;
    if node.store().is_message_taken(&message.id) {
        return Ok(Accepted::Duplicate);
    }
    let kept = node.store().conversation(org, team);
    check_rate(node, &kept, &person.id)?;
    check_agent(node, &hosted, &message.to).await?;
    let handed = handed(&hosted, &doc, &person, signed.clone())?;
    node.runtime()
        .message(&hosted, handed)
        .await
        .map_err(runtime_refusal)?;
    node.store()
        .record_message_taken(&message.id, &node.now_text())?;
    keep(node, org, team, kept, &person.id, message)?;
    Ok(Accepted::Applied)
}

/// The member who wrote it: a device listed under the member whose account the message names, whose key the signature
/// matches. A removed device is no longer listed, and its key is revoked so it can never be listed again. Every failure is refused alike, after one signature check, as for an envelope.
fn signer<'a>(doc: Option<&'a SignedOrg>, signed: &Signed<Message>) -> Result<&'a Person> {
    let message = &signed.body;
    let definition = doc.map(|doc| &doc.body);
    let found = definition
        .and_then(|definition| definition.device(&message.account, &signed.signer))
        .map(|(person, device)| (person, &device.public_key));
    let is_valid = unseen::check(signed, Kind::Message, found.map(|(_, key)| key));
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
        (Some(_), Some((person, _))) => Ok(person),
    }
}

/// Only the team's owner writes to its agents: not another member, not a guest, not the org's root as such, and not
/// the head of any unit. Whoever is refused is told the same words, which say nothing of the team or its agents.
fn check_owner(hosted: &HostedTeam, person: &Id) -> Result<()> {
    if &hosted.owner == person {
        return Ok(());
    }
    Err(Error::new(
        ErrorKind::Forbidden,
        "only the owner of this team writes to its agents",
    ))
}

/// At most `MESSAGES_PER_HOUR` messages from one member to one team in the last hour.
fn check_rate(node: &Node, kept: &[ConversationRecord], member: &Id) -> Result<()> {
    let since = node.now() - Duration::hours(1);
    let recent = kept
        .iter()
        .filter(|record| &record.member == member)
        .filter(|record| matches!(record.entry, RecordEntry::Message { .. }))
        .filter(|record| agency_proto::clock::parse(&record.at).is_some_and(|at| at > since))
        .count();
    if recent < MESSAGES_PER_HOUR {
        return Ok(());
    }
    Err(Error::new(
        ErrorKind::Unavailable,
        format!("{MESSAGES_PER_HOUR} messages to this team in the last hour; it is tried again"),
    ))
}

/// The team's runtime offers that agent now: a participant of kind `agent` whose `talkWith` is the message's `to`.
async fn check_agent(node: &Node, hosted: &HostedTeam, to: &str) -> Result<()> {
    let view = views::runtime_view(node, hosted).await?;
    let is_offered = view
        .people
        .iter()
        .any(|person| person.kind == PersonKind::Agent && person.talk_target() == Some(to));
    if is_offered {
        return Ok(());
    }
    Err(Error::not_found(
        "no agent of this team takes messages at that target",
    ))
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
fn keep(
    node: &Node,
    org: &Id,
    team: &Id,
    kept: Vec<ConversationRecord>,
    member: &Id,
    message: &Message,
) -> Result<()> {
    let record = ConversationRecord {
        member: member.clone(),
        participant: message.to.clone(),
        at: message.at.clone(),
        entry: RecordEntry::Message {
            id: message.id.clone(),
            text: message.text.clone(),
            state: MessageState::Queued,
            reason: None,
        },
    };
    let records = pruned([kept, vec![record]].concat(), node.now());
    node.store().save_conversation(org, team, &records)
}
