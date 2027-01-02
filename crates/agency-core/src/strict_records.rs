//! The records a decision or a message is checked against before it is taken, and then added to: the two that stop a
//! copy from being taken twice (`applied.json`, `messages-taken.json`), the last priority applied to each ticket
//! (`prioritized.json`), the last status and assignee decisions applied to each task (`task-changes.json`), and a
//! team's conversation. A record that is there and cannot be read says nothing about
//! what it held: the node refuses (503, send it again) and writes nothing over it, never taking it for an empty one.
use crate::conversations::ConversationRecord;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::ports::{TakenEnvelope, TakenMessage};
use agency_proto::{EnvelopeId, Id};

fn unreadable() -> Error {
    Error::new(
        ErrorKind::Unavailable,
        "this node could not check whether this was taken before; send it again",
    )
}

/// How far the decision's envelope is, none when its id is not recorded.
pub(crate) fn envelope_taken(node: &Node, id: &EnvelopeId) -> Result<Option<TakenEnvelope>> {
    node.store().envelope_taken(id).map_err(|_| unreadable())
}

/// Whether the message was taken here already.
pub(crate) fn is_message_taken(node: &Node, id: &EnvelopeId) -> Result<bool> {
    node.store().is_message_taken(id).map_err(|_| unreadable())
}

/// How far the message with this id is, none when the id is not taken.
pub(crate) fn message_taken(node: &Node, id: &EnvelopeId) -> Result<Option<TakenMessage>> {
    node.store().message_taken(id).map_err(|_| unreadable())
}

/// That the decision log can be read, before an effect that is to be logged: a decision that was sent or applied and
/// then could not be logged would be in no record of what this node did.
pub(crate) fn decision_log_is_readable(node: &Node) -> Result<()> {
    node.store().recent_decisions(1).map(|_| ()).map_err(|_| {
        Error::new(
            ErrorKind::Unavailable,
            "this node could not read the decision log now; send it again",
        )
    })
}

/// The `at` of the last priority decision applied to the ticket, if its record is still kept.
pub(crate) fn last_prioritized(
    node: &Node,
    org: &Id,
    team: &Id,
    target: &str,
) -> Result<Option<String>> {
    node.store()
        .last_prioritized(org, team, target)
        .map_err(|_| unreadable())
}

/// The `at` of the last decision of `op` applied to the task, if its record is still kept.
pub(crate) fn last_task_change(
    node: &Node,
    org: &Id,
    team: &Id,
    op: &str,
    target: &str,
) -> Result<Option<String>> {
    node.store()
        .last_task_change(org, team, op, target)
        .map_err(|_| unreadable())
}

/// The team's conversation, read to be added to and written back: a file that cannot be read is an error, so that
/// what it holds is not written over with the one record added.
pub(crate) fn conversation_to_keep(
    node: &Node,
    org: &Id,
    team: &Id,
) -> Result<Vec<ConversationRecord>> {
    node.store().conversation(org, team).map_err(|_| {
        Error::new(
            ErrorKind::Unavailable,
            "this node could not read the conversation now; send it again",
        )
    })
}
