//! An agent's agent messages through its tools (agency#1373): it writes to an agent of another team of the org, and
//! reads what it wrote and what it took. It writes as the participant its team's runtime offers under its name, never
//! as a name it gives, so that the sender's rate and the addressee's frame name an agent of the team.
use super::{agent_of, talk_target_of, By};
use crate::agent_messages::{self, Outgoing, Sent, SentState};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use agency_proto::{EnvelopeId, Id};
use serde::{Deserialize, Serialize};

/// What an agent writes: to the agent `to` of `team`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ToSend {
    pub team: Id,
    pub to: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_reply_to: Option<EnvelopeId>,
}

/// The answer to it: its id, and whether the addressee's node took it or it waits to be told again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Written {
    pub id: EnvelopeId,
    pub state: SentState,
}

/// What an agent wrote, and what it took, in the last hour or so (what the node keeps).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentMessageLog {
    pub sent: Vec<SentEntry>,
    pub taken: Vec<TakenEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SentEntry {
    pub id: EnvelopeId,
    pub team: Id,
    pub to: String,
    pub at: String,
    pub state: SentState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// One the node took for the agent. Its text is in the agent's session, where the runtime put it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TakenEntry {
    pub id: EnvelopeId,
    pub from_team: Id,
    pub from: String,
    pub taken_at: String,
}

/// The participant `name` of `team` as an agent the runtime offers: its `talkWith`, or 403.
async fn sender(node: &Node, org: &Id, team: &Id, name: &str, by: &By) -> Result<String> {
    let (_, view) = agent_of(node, org, team, name, by).await?;
    talk_target_of(&view, name).ok_or_else(|| {
        Error::new(
            ErrorKind::Forbidden,
            format!(
                "{name} is not an agent that team {team}'s runtime offers, so it writes no agent message"
            ),
        )
    })
}

/// `name` of `team` writes `to_send`.
pub async fn write(
    node: &Node,
    org: &Id,
    team: &Id,
    name: &str,
    by: &By,
    to_send: ToSend,
) -> Result<Written> {
    let from = sender(node, org, team, name, by).await?;
    let outgoing = Outgoing {
        from_team: team.clone(),
        from,
        team: to_send.team,
        to: to_send.to,
        text: to_send.text,
        in_reply_to: to_send.in_reply_to,
    };
    Ok(
        match agent_messages::send_with_key(node, org, outgoing, by.agent_key()).await? {
            Sent::Taken(id) => Written {
                id,
                state: SentState::Taken,
            },
            Sent::Queued(id) => Written {
                id,
                state: SentState::Queued,
            },
        },
    )
}

/// What `name` of `team` wrote, and what this node took for it, oldest first.
pub async fn log_of(
    node: &Node,
    org: &Id,
    team: &Id,
    name: &str,
    by: &By,
) -> Result<AgentMessageLog> {
    let me = sender(node, org, team, name, by).await?;
    let sent = node
        .store()
        .agent_messages_sent(org)?
        .into_iter()
        .filter(|record| &record.message.from_team == team && record.message.from == me)
        .map(|record| SentEntry {
            id: record.message.id,
            team: record.message.team,
            to: record.message.to,
            at: record.message.at,
            state: record.state,
            reason: record.reason,
        })
        .collect();
    let taken = node
        .store()
        .agent_messages_taken(org, team)?
        .into_iter()
        .filter(|record| record.to == me && !record.is_refused)
        .map(|record| TakenEntry {
            id: record.id,
            from_team: record.from_team,
            from: record.from,
            taken_at: record.taken_at,
        })
        .collect();
    Ok(AgentMessageLog { sent, taken })
}
