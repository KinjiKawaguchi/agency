//! What an agent of a team this node runs does through `agency mcp` (agency#1167): file a request, read its own
//! requests and the messages members wrote to it, reply in the thread of its own request, and answer such a message.
//! The node checks each before the team's runtime is run: the team runs here, the agent is a participant of its view
//! and no reserved name, and what it answers is its own, a request it filed or a message written to it. The writes go
//! to the runtime's optional ops (`ask`, `reply`, `talkReply`). No log line holds what an agent wrote.
//!
//! On the node's own machine every loopback client is the owner already, so the agent's name is what it says it is:
//! these checks keep agents apart from each other's work, and do not stand between a process and the owner's routes.
use crate::config::HostedTeam;
use crate::conversations::{ConversationRecord, MessageState, RecordEntry};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use agency_proto::agent_tools::{
    check_name, AgentInbox, AgentMessage, AgentReply, AgentTalkReply, Ask, Asked, TalkReplied,
};
use agency_proto::runtime::{RuntimeError, RESERVED_NAMES};
use agency_proto::{Id, TeamView};

/// The team `team` of `org` as this node runs it, and its view, when `name` is one of the view's participants.
async fn agent_of(node: &Node, org: &Id, team: &Id, name: &str) -> Result<(HostedTeam, TeamView)> {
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
    let view = crate::views::runtime_view(node, &hosted).await?;
    if !view.people.iter().any(|person| person.id == name) {
        return Err(Error::not_found(format!(
            "team {org}/{team} has no participant {name}"
        )));
    }
    Ok((hosted, view))
}

/// Who in the org to ask about what (`agency directory --json`), for an agent of a team this node runs.
pub async fn directory(
    node: &Node,
    org: &Id,
    team: &Id,
    name: &str,
) -> Result<agency_proto::directory::Directory> {
    agent_of(node, org, team, name).await?;
    crate::directory::directory(node, org)
}

/// A runtime's refusal as the agent reads it: 400, 403, 404 and 409 with the runtime's one-line reason, and anything
/// else as "cannot take it now", with nothing of what the runtime said.
fn refused(error: RuntimeError) -> Error {
    let kind = match error.status {
        400 => ErrorKind::BadRequest,
        403 => ErrorKind::Forbidden,
        404 => ErrorKind::NotFound,
        409 => ErrorKind::Conflict,
        _ => {
            return Error::new(
                ErrorKind::Unavailable,
                "the team's runtime cannot take it now; try again later",
            )
        }
    };
    Error::new(kind, error.message)
}

/// Files `ask` as a request of `name` in `team`, to the team's owner or to the participant `to` names.
pub async fn ask(node: &Node, org: &Id, team: &Id, name: &str, ask: Ask) -> Result<Asked> {
    ask.check().map_err(Error::bad_request)?;
    let (hosted, _) = agent_of(node, org, team, name).await?;
    node.runtime()
        .ask(&hosted, name, ask)
        .await
        .map_err(refused)
}

/// `name`'s own requests, with their threads, and the messages members wrote to it that reached its session.
pub async fn inbox(node: &Node, org: &Id, team: &Id, name: &str) -> Result<AgentInbox> {
    let (_, view) = agent_of(node, org, team, name).await?;
    let requests = view
        .requests
        .into_iter()
        .filter(|request| request.from == name)
        .collect();
    let records = node.store().conversation(org, team);
    Ok(AgentInbox {
        requests,
        messages: messages_to(&records, name),
    })
}

/// The messages written to `name` that its session has, oldest first, each with whether a reply answered it.
fn messages_to(records: &[ConversationRecord], name: &str) -> Vec<AgentMessage> {
    let is_answered = |id: &agency_proto::EnvelopeId| {
        records.iter().any(|record| match &record.entry {
            RecordEntry::Reply { in_reply_to, .. } | RecordEntry::Held { in_reply_to, .. } => {
                record.participant == name && in_reply_to.contains(id)
            }
            RecordEntry::Message { .. } => false,
        })
    };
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
pub async fn reply(node: &Node, org: &Id, team: &Id, name: &str, reply: AgentReply) -> Result<()> {
    reply.check().map_err(Error::bad_request)?;
    let (hosted, view) = agent_of(node, org, team, name).await?;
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

/// `name`'s answer to the message `reply.in_reply_to`, which the node handed to it. A message to another
/// participant, or one this node never took, is refused before the runtime is run.
pub async fn talk_reply(
    node: &Node,
    org: &Id,
    team: &Id,
    name: &str,
    reply: AgentTalkReply,
) -> Result<TalkReplied> {
    reply.check().map_err(Error::bad_request)?;
    let (hosted, _) = agent_of(node, org, team, name).await?;
    let records = node.store().conversation(org, team);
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
    if message.participant != name {
        return Err(Error::new(
            ErrorKind::Forbidden,
            format!(
                "message {} was not written to {name}",
                reply.in_reply_to.as_str()
            ),
        ));
    }
    node.runtime()
        .talk_reply(&hosted, name, reply)
        .await
        .map_err(refused)
}
