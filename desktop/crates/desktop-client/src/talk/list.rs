use super::lenient::or_nothing;
use super::{AgentState, TalkWith};
use crate::{Error, Result, transport::path_id};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// The key custodies a device may have (protocol, "Keys and devices"): the order is their rank.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Custody {
    Hardware,
    Browser,
    File,
}

/// What the last entry of a conversation is.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LastKind {
    /// The account's message.
    Message,
    /// The agent's reply.
    Reply,
    /// A reply held back: its words were never kept.
    Held,
    /// A kind of a later release: the row still says when, never that nothing was written.
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastEntry {
    pub at: String,
    pub kind: LastKind,
    /// The node's one-line last line. Left out for a reply held back and for a kind this app does not know, and by a
    /// node that gives none: never stood in for.
    #[serde(default)]
    pub text: Option<String>,
}

/// An agent of a team that the account may talk to.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    pub org: String,
    pub team: String,
    pub team_label: String,
    pub talk_with: TalkWith,
    pub label: String,
    /// What the team's runtime says the agent is doing; left out when it says nothing, never drawn as idle.
    #[serde(default, deserialize_with = "or_nothing")]
    pub state: Option<AgentState>,
    #[serde(default)]
    pub org_agent: Option<String>,
    #[serde(default)]
    pub last: Option<LastEntry>,
    pub is_awaiting_reply: bool,
    /// How many of the agent's replies the account has not read, as the node counts them. Left out when the node
    /// keeps no read marks: never 0 in its place, and never counted here.
    #[serde(default, deserialize_with = "or_nothing")]
    pub unread: Option<u32>,
    /// The custodies a device must have for the team's node to take its messages. Empty while the team takes none:
    /// its messages are off.
    #[serde(default, deserialize_with = "custodies")]
    pub takes_custody: Vec<Custody>,
}

/// A team whose agents the node could not read now.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
pub struct UnreadTeam {
    pub org: String,
    pub team: String,
}

/// The agents the account may talk to, newest conversation first, and the teams the node could not read: a list with
/// no agent says that no agent takes messages only when `unavailable` is empty.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConversationList {
    pub agents: Vec<Agent>,
    pub unavailable: Vec<UnreadTeam>,
}

#[derive(Deserialize)]
struct Raw {
    agents: Vec<Value>,
    unavailable: Vec<UnreadTeam>,
}

impl ConversationList {
    pub(crate) fn read(answer: Value) -> Result<Self> {
        let raw: Raw = serde_json::from_value(answer).map_err(|_| Error::InvalidResponse)?;
        let agents = raw
            .agents
            .into_iter()
            .filter(is_openable)
            .map(|agent| serde_json::from_value::<Agent>(agent).map_err(|_| Error::InvalidResponse))
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            agents: agents.into_iter().map(without_unused_text).collect(),
            unavailable: raw.unavailable,
        })
    }
}

/// An agent whose team, org or target could not be put in a route that is safe to build is left out, not shown: it
/// could not be opened.
fn is_openable(agent: &Value) -> bool {
    let part = |key: &str| agent.get(key).and_then(Value::as_str);
    part("org").is_some_and(|org| path_id(org).is_ok())
        && part("team").is_some_and(|team| path_id(team).is_ok())
        && part("talkWith").is_some_and(|target| TalkWith::new(target).is_ok())
}

/// The words of an entry of a kind this app does not know are not drawn.
fn without_unused_text(agent: Agent) -> Agent {
    Agent {
        last: agent.last.map(|last| LastEntry {
            text: last.text.filter(|_| last.kind != LastKind::Unknown),
            ..last
        }),
        ..agent
    }
}

/// The custodies named, in the order of their rank; one this app does not know is left out, and a field left out is
/// none.
fn custodies<'de, D: Deserializer<'de>>(from: D) -> std::result::Result<Vec<Custody>, D::Error> {
    let named = Option::<Vec<Value>>::deserialize(from)?.unwrap_or_default();
    let mut known: Vec<Custody> = named
        .into_iter()
        .filter_map(|value| serde_json::from_value(value).ok())
        .collect();
    known.sort();
    known.dedup();
    Ok(known)
}
