//! What the app reads of its account's conversations with agents (protocol, "Messages to agents"): the agents it may
//! talk to, and one conversation. The home node works out what is last, what is unread and where a message is; the
//! app draws what it is given and works nothing out. A value the node does not give is not stood in for: a count not
//! kept is no count, a conversation not read yet has no `readAt`, a state not said is no state.
mod conversation;
mod lenient;
mod list;
mod target;
mod write;

pub use conversation::{Conversation, Entry, MessageState};
pub use list::{Agent, ConversationList, Custody, LastEntry, LastKind, UnreadTeam};
pub use target::TalkWith;
pub use write::{MessageAnswer, MessageTaken, ReadMarkAnswer};
pub(crate) use write::{message_answer, read_mark_answer, read_mark_body};

use serde::Deserialize;

/// What the team's runtime says an agent is doing.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentState {
    Working,
    Idle,
    Away,
    Unknown,
}
