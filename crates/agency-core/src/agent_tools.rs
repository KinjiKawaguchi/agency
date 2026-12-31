//! What an agent of a team this node runs does through `agency mcp` (agency#1167): file a request, read its own
//! requests and the messages members wrote to it, reply in the thread of its own request, and answer such a message.
//! The node checks each before the team's runtime is run: the team runs here, the agent is a participant of its view
//! and no reserved name, and what it answers is its own, a request it filed or a message written to it. The writes go
//! to the runtime's optional ops (`ask`, `reply`, `talkReply`). No log line holds what an agent wrote.
//!
//! On the node's own machine every loopback client is the owner already, so the agent's name is what it says it is:
//! these checks keep agents apart from each other's work, and do not stand between a process and the owner's routes.
mod held_answers;
mod messages;
pub(crate) mod move_ticket;
mod org_version;
pub use held_answers::HeldAnswers;
pub use messages::{
    log_of as agent_message_log, write as write_agent_message, AgentMessageLog, SentEntry,
    TakenEntry, ToSend, Written,
};
pub use move_ticket::move_ticket;
pub use org_version::org_version;

use crate::agent_keys::{self, may_act_as};
use crate::config::HostedTeam;
use crate::conversations::{self, ConversationRecord, MessageState, RecordEntry};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use agency_proto::agent_tools::{
    check_name, limits, AgentClose, AgentInbox, AgentMessage, AgentReply, AgentTalkReply, Ask,
    Asked, TalkReplied,
};
use agency_proto::clock::OffsetDateTime;
use agency_proto::runtime::{RuntimeError, RESERVED_NAMES};
use agency_proto::view::PersonKind;
use agency_proto::{Id, TeamView};

/// Who calls an agent's tools: a process on the node's own machine (`agency mcp` over loopback, which is the owner
/// already), or the holder of an agent key (`agent_keys::admit`), which is held to an agent of the team and never to a
/// participant name that is a member's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum By {
    OwnersMachine,
    /// The fingerprint of the key the call was admitted with.
    AgentKey(String),
}

impl By {
    /// The fingerprint of the agent key that called, if one did.
    pub fn agent_key(&self) -> Option<&str> {
        match self {
            By::OwnersMachine => None,
            By::AgentKey(fingerprint) => Some(fingerprint),
        }
    }
}

/// The team `team` of `org` as this node runs it, when `name` can be the name of an agent of it for this caller.
/// The team's runtime is not asked whether it has one.
pub(crate) fn team_of_agent(
    node: &Node,
    org: &Id,
    team: &Id,
    name: &str,
    by: &By,
) -> Result<HostedTeam> {
    check_name("the agent's name", name).map_err(Error::bad_request)?;
    if RESERVED_NAMES.contains(&name) {
        return Err(Error::new(
            ErrorKind::Forbidden,
            format!("{name} is a name the team's runtime keeps for itself, not an agent"),
        ));
    }
    let hosted = node
        .hosted(org, team)
        .ok_or_else(|| Error::not_found(format!("this node runs no team {org}/{team}")))?;
    // A member's runtime name is a person's, whatever the runtime says of it: a key never acts as one. What the team's
    // `people` map a name to says which it is, as the org's definition has it (`may_act_as`).
    if by.agent_key().is_some() && hosted.people.contains_key(name) {
        let definition = node.store().load_org(org)?;
        if !may_act_as(
            definition.as_ref().map(|signed| &signed.body),
            &hosted,
            name,
        ) {
            return Err(no_agent(org, team, name));
        }
    }
    Ok(hosted)
}

fn no_agent(org: &Id, team: &Id, name: &str) -> Error {
    Error::not_found(format!("team {org}/{team} has no agent {name}"))
}

/// The team `team` of `org` as this node runs it, and its view, when `name` is one of the view's participants.
pub(crate) async fn agent_of(
    node: &Node,
    org: &Id,
    team: &Id,
    name: &str,
    by: &By,
) -> Result<(HostedTeam, TeamView)> {
    let hosted = team_of_agent(node, org, team, name, by)?;
    // Both turns: an agent reads and replies to its requests after they were answered, which no other reader sees.
    let began = node.now();
    let answer = node.runtime().view_with_team_turn(&hosted).await;
    node.last_views()
        .note(&hosted, began, &answer, || node.now());
    let view = answer.map_err(|error| {
            // Nothing was sent to the runtime yet, which the agent is told when it was the machine that stalled.
            let said = if error.is_stall() {
                format!(
                    "{}: the machine the team runs on is busy, and the request was not taken (nothing was sent); ask again in a minute",
                    error.message
                )
            } else {
                error.message
            };
            Error::new(ErrorKind::Unavailable, said)
        })?;
    check_participant(org, team, name, by, &view)?;
    Ok((hosted, view))
}

pub(crate) fn check_participant(
    org: &Id,
    team: &Id,
    name: &str,
    by: &By,
    view: &TeamView,
) -> Result<()> {
    if !view.people.iter().any(|person| person.id == name) {
        return Err(Error::not_found(format!(
            "team {org}/{team} has no participant {name}"
        )));
    }
    let is_agent = view
        .people
        .iter()
        .any(|person| person.id == name && person.kind == PersonKind::Agent);
    if by.agent_key().is_some() && !is_agent {
        return Err(no_agent(org, team, name));
    }
    Ok(())
}

/// Who in the org to ask about what (`agency directory --json`), for an agent of a team this node runs.
pub async fn directory(
    node: &Node,
    org: &Id,
    team: &Id,
    name: &str,
    by: &By,
) -> Result<agency_proto::directory::Directory> {
    agent_of(node, org, team, name, by).await?;
    crate::directory::directory(node, org)
}

/// A runtime's refusal as the agent reads it: 400, 403, 404, 409 and 429 with the runtime's one-line reason, a runtime that
/// was not answering in time (the machine it runs on is busy) with the node's own words, which say how long the node waited
/// and whether the write was taken, and anything else as "cannot take it now", with nothing of what the runtime said.
fn refused(error: RuntimeError) -> Error {
    if error.is_stall() {
        return Error::new(ErrorKind::Unavailable, error.message);
    }
    let kind = match error.status {
        400 => ErrorKind::BadRequest,
        403 => ErrorKind::Forbidden,
        404 => ErrorKind::NotFound,
        409 => ErrorKind::Conflict,
        429 => ErrorKind::TooMany,
        _ => {
            return Error::new(
                ErrorKind::Unavailable,
                "the team's runtime cannot take it now; try again later",
            )
        }
    };
    Error::new(kind, error.message)
}

/// Files `ask` as a request of `name` in `team`, to the team's owner or to the participant `to` names. An agent with
/// `limits::WAITING_REQUESTS` requests that wait for an answer is refused (429) before the runtime is run.
pub async fn ask(node: &Node, org: &Id, team: &Id, name: &str, by: &By, ask: Ask) -> Result<Asked> {
    let ask = ask.settled().map_err(Error::bad_request)?;
    let read_at = node.now();
    let (hosted, view) = agent_of(node, org, team, name, by).await?;
    check_waiting(&view, name)?;
    let asked = node
        .runtime()
        .ask(&hosted, name, ask)
        .await
        .map_err(refused)?;
    if let Some(fingerprint) = by.agent_key() {
        let open = Open {
            view: &view,
            read_at,
        };
        note_keyed_ask(node, org, team, name, fingerprint, &asked, open);
    }
    Ok(asked)
}

pub(crate) fn check_waiting(view: &TeamView, name: &str) -> Result<()> {
    let waiting = view
        .requests
        .iter()
        .filter(|request| request.from == name && request.waits_for_addressee())
        .count();
    if waiting >= limits::WAITING_REQUESTS {
        return Err(Error::new(
            ErrorKind::TooMany,
            format!(
                "{name} has {waiting} requests that wait for an answer; ask again once one is answered"
            ),
        ));
    }
    Ok(())
}

/// The view an ask was checked against, and when the node began to read it.
struct Open<'a> {
    view: &'a TeamView,
    read_at: OffsetDateTime,
}

/// Notes that `asked` was filed with the key `fingerprint`, so that the view says so. The request is filed whatever
/// happens here: a failure is logged, never answered, or the agent would file it again.
fn note_keyed_ask(
    node: &Node,
    org: &Id,
    team: &Id,
    name: &str,
    fingerprint: &str,
    asked: &Asked,
    open: Open,
) {
    let filed = agent_keys::Filed {
        org,
        team,
        participant: name,
        request: &asked.id,
        fingerprint,
        open: open.view,
        read_at: open.read_at,
    };
    if let Err(error) = agent_keys::note_ask(node.store(), &filed, node.now()) {
        node.journal().warn(
            "agent-keys",
            &format!(
                "agent-asks.json: request {} of {org}/{team}, filed with an agent key, was not noted ({error})",
                asked.id
            ),
        );
    }
}

/// The target the messages to `name` name (its `talkWith`, which a runtime may make differ from its name), or `None`
/// for a participant no message can be written to.
pub(crate) fn talk_target_of(view: &TeamView, name: &str) -> Option<String> {
    view.people
        .iter()
        .find(|person| person.id == name)
        .and_then(|person| person.talk_target())
        .map(str::to_owned)
}

/// `name`'s own requests, with their threads, and the messages members wrote to it that reached its session.
pub async fn inbox(node: &Node, org: &Id, team: &Id, name: &str, by: &By) -> Result<AgentInbox> {
    let (hosted, view) = agent_of(node, org, team, name, by).await?;
    let target = talk_target_of(&view, name);
    let requests: Vec<_> = view
        .requests
        .into_iter()
        .filter(|request| request.from == name)
        .collect();
    let records = node.store().conversation(org, team)?;
    let messages = match &target {
        Some(target) => messages_to(&records, target),
        None => Vec::new(),
    };
    let held_until = crate::holds::changed::for_author(node, &hosted, &requests);
    Ok(AgentInbox {
        requests,
        messages,
        held_until,
    })
}

/// The messages written to the target `name` that its session has, oldest first, each with whether it is answered (a
/// held reply is no answer: `conversations::is_answered`).
fn messages_to(records: &[ConversationRecord], name: &str) -> Vec<AgentMessage> {
    let theirs = || records.iter().filter(|record| record.participant == name);
    let is_answered = |id: &agency_proto::EnvelopeId| conversations::is_answered(theirs(), id);
    records
        .iter()
        .filter(|record| record.participant == name)
        .filter_map(|record| match &record.entry {
            RecordEntry::Message {
                id,
                text,
                state: MessageState::Delivered,
                ..
            } => Some(AgentMessage {
                id: id.clone(),
                member: record.member.clone(),
                at: record.at.clone(),
                text: text.clone(),
                is_answered: is_answered(id),
            }),
            RecordEntry::Message { .. } | RecordEntry::Reply { .. } | RecordEntry::Held { .. } => {
                None
            }
        })
        .collect()
}

/// A reply of `name` in the thread of its own request `reply.request`. A request of another participant is refused
/// before the runtime is run.
pub async fn reply(
    node: &Node,
    org: &Id,
    team: &Id,
    name: &str,
    by: &By,
    reply: AgentReply,
) -> Result<()> {
    reply.check().map_err(Error::bad_request)?;
    let (hosted, view) = agent_of(node, org, team, name, by).await?;
    let request = view
        .requests
        .iter()
        .find(|request| request.id == reply.request)
        .ok_or_else(|| {
            Error::not_found(format!(
                "team {org}/{team} has no open request {}",
                reply.request
            ))
        })?;
    if request.from != name {
        return Err(Error::new(
            ErrorKind::Forbidden,
            format!("request {} is not {name}'s", reply.request),
        ));
    }
    node.runtime()
        .reply(&hosted, name, reply)
        .await
        .map_err(refused)
}

/// `name` closes its own request `close.request`, once it has acted on the answer (agency#1186). A request of another
/// participant is refused (403) before the runtime is run; the runtime refuses one that still waits for its addressee
/// (409), since only an answered request closes.
pub async fn close(
    node: &Node,
    org: &Id,
    team: &Id,
    name: &str,
    by: &By,
    close: AgentClose,
) -> Result<()> {
    close.check().map_err(Error::bad_request)?;
    let (hosted, view) = agent_of(node, org, team, name, by).await?;
    let request = view
        .requests
        .iter()
        .find(|request| request.id == close.request)
        .ok_or_else(|| {
            Error::not_found(format!(
                "team {org}/{team} has no open request {}",
                close.request
            ))
        })?;
    if request.from != name {
        return Err(Error::new(
            ErrorKind::Forbidden,
            format!("request {} is not {name}'s", close.request),
        ));
    }
    node.runtime()
        .close(&hosted, name, close)
        .await
        .map_err(refused)
}

/// `name`'s answer to the message `reply.in_reply_to`, which the node handed to it. A message to another
/// participant, or one this node never took, is refused before the runtime is run, and so is one that is answered: a
/// reply names it, or it took `HELD_ANSWERS` held answers (409). A held answer is no answer, so the agent may answer
/// again without the secret.
pub async fn talk_reply(
    node: &Node,
    org: &Id,
    team: &Id,
    name: &str,
    by: &By,
    reply: AgentTalkReply,
) -> Result<TalkReplied> {
    reply.check().map_err(Error::bad_request)?;
    let (hosted, view) = agent_of(node, org, team, name, by).await?;
    let target = talk_target_of(&view, name);
    let records = node.store().conversation(org, team)?;
    let message = records
        .iter()
        .find(|record| {
            matches!(&record.entry, RecordEntry::Message { id, .. } if id == &reply.in_reply_to)
        })
        .ok_or_else(|| {
            Error::not_found(format!(
                "team {org}/{team} has no message {}",
                reply.in_reply_to.as_str()
            ))
        })?;
    if target.as_deref() != Some(message.participant.as_str()) {
        return Err(Error::new(
            ErrorKind::Forbidden,
            format!(
                "message {} was not written to {name}",
                reply.in_reply_to.as_str()
            ),
        ));
    }
    let slot = answer_place(node, org, team, &records, &reply.in_reply_to)?;
    let replied = node
        .runtime()
        .talk_reply(&hosted, name, reply)
        .await
        .map_err(refused)?;
    if replied.held {
        slot.held(node.now());
    }
    Ok(replied)
}

/// A place for one more answer to `message`, or 409 when it takes none.
fn answer_place<'a>(
    node: &'a Node,
    org: &Id,
    team: &Id,
    records: &[ConversationRecord],
    message: &agency_proto::EnvelopeId,
) -> Result<held_answers::Slot<'a>> {
    if conversations::has_reply(records, message) {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!("message {} is answered already", message.as_str()),
        ));
    }
    let kept = conversations::held_answers(records, message);
    node.held_answers()
        .reserve(org, team, message, kept, node.now())
        .ok_or_else(|| {
            Error::new(
                ErrorKind::Conflict,
                format!(
                    "message {} took {} held answers, the most a message takes; it takes no more",
                    message.as_str(),
                    limits::HELD_ANSWERS
                ),
            )
        })
}
