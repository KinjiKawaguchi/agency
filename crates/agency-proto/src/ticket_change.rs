//! Changing a task's status and assignee (docs/ticket-changes.md; docs/protocol.md, "Changing a task's status
//! and assignee"): what a `setStatus` or an `assign` decision says, and what each asks of the team's runtime.
//! A decision travels as an envelope's `payload` (the new value as `choice`, the task as the signer saw it as
//! `seen`) and `target`, and to the runtime as the op of its kind.
use crate::ids::{EnvelopeId, Id};
use crate::org::is_hidden_char;
use crate::view::{limits, WorkStatus};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The optional operation name for `RuntimeCall::SetStatus` in `Describe::ops`.
pub const SET_STATUS_OP: &str = "setStatus";
/// The optional operation name for `RuntimeCall::Assign` in `Describe::ops`.
pub const ASSIGN_OP: &str = "assign";

/// The task as the signer saw it. A runtime applies a change only while its board still says this, so that no
/// task is taken from its holder unseen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct Seen {
    pub status: WorkStatus,
    /// Who held it, left out when no one did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assignee: Option<String>,
}

/// Whether `raw` can name who holds a task: 1 to 200 characters, none of which hides or reorders text.
pub fn is_assignee(raw: &str) -> bool {
    !raw.is_empty() && raw.chars().count() <= limits::NAME && !raw.chars().any(is_hidden_char)
}

/// The status a `setStatus` envelope's `choice` says, or `None` for any other text.
pub fn parse_status(raw: &str) -> Option<WorkStatus> {
    serde_json::from_value(serde_json::Value::String(raw.to_owned())).ok()
}

/// A status to set on a task: which, to what, as seen, for whom, and under which envelope id. A runtime writes
/// nothing for an `id` it completed already.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct StatusChange {
    /// The envelope's id.
    pub id: EnvelopeId,
    /// A `statusWith` the runtime gave in `tickets`.
    pub target: String,
    pub status: WorkStatus,
    pub seen: Seen,
    /// The org member who decided: the team's owner.
    pub by: Id,
    #[serde(
        default,
        rename = "byParticipant",
        skip_serializing_if = "Option::is_none"
    )]
    pub by_participant: Option<String>,
}

/// Who is to hold a task, or no one: which task, as seen, for whom, and under which envelope id. A runtime
/// writes nothing for an `id` it completed already.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct AssigneeChange {
    /// The envelope's id.
    pub id: EnvelopeId,
    /// An `assignWith` the runtime gave in `tickets`.
    pub target: String,
    /// One of the `assignees` the runtime gave in `tickets`, left out for no one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assignee: Option<String>,
    pub seen: Seen,
    /// The org member who decided: the team's owner.
    pub by: Id,
    #[serde(
        default,
        rename = "byParticipant",
        skip_serializing_if = "Option::is_none"
    )]
    pub by_participant: Option<String>,
}

/// Either change, as a node hands it to its team's runtime.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskChange {
    Status(StatusChange),
    Assignee(AssigneeChange),
}

impl TaskChange {
    /// The operation name the runtime lists in `describe` for it.
    pub fn op(&self) -> &'static str {
        match self {
            Self::Status(_) => SET_STATUS_OP,
            Self::Assignee(_) => ASSIGN_OP,
        }
    }

    /// The envelope's id.
    pub fn id(&self) -> &EnvelopeId {
        match self {
            Self::Status(change) => &change.id,
            Self::Assignee(change) => &change.id,
        }
    }
}

impl From<TaskChange> for crate::runtime::RuntimeCall {
    fn from(change: TaskChange) -> Self {
        match change {
            TaskChange::Status(change) => Self::SetStatus(change),
            TaskChange::Assignee(change) => Self::Assign(change),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::RuntimeCall;

    fn seen(assignee: Option<&str>) -> Seen {
        Seen {
            status: WorkStatus::InProgress,
            assignee: assignee.map(str::to_owned),
        }
    }

    #[test]
    fn the_calls_are_written_as_the_protocol_says() {
        let status = RuntimeCall::SetStatus(StatusChange {
            id: EnvelopeId::from_bytes([1; 16]),
            target: "app#12".into(),
            status: WorkStatus::Next,
            seen: seen(Some("alice")),
            by: Id::parse("bob").unwrap(),
            by_participant: Some("owner".into()),
        });
        assert_eq!(
            serde_json::to_value(&status).unwrap(),
            serde_json::json!({
                "op": "setStatus", "id": "01010101010101010101010101010101", "target": "app#12", "status": "next",
                "seen": { "status": "inProgress", "assignee": "alice" }, "by": "bob", "byParticipant": "owner"
            })
        );
        let assign = RuntimeCall::Assign(AssigneeChange {
            id: EnvelopeId::from_bytes([2; 16]),
            target: "app#12".into(),
            assignee: None,
            seen: seen(None),
            by: Id::parse("bob").unwrap(),
            by_participant: None,
        });
        assert_eq!(
            serde_json::to_value(&assign).unwrap(),
            serde_json::json!({
                "op": "assign", "id": "02020202020202020202020202020202", "target": "app#12",
                "seen": { "status": "inProgress" }, "by": "bob"
            })
        );
    }

    #[test]
    fn the_five_words_are_the_statuses() {
        for word in ["backlog", "next", "inProgress", "release", "done"] {
            let status = parse_status(word).unwrap_or_else(|| panic!("{word}"));
            assert_eq!(
                serde_json::to_value(status).unwrap(),
                serde_json::json!(word)
            );
        }
        for raw in ["", "Next", "in_progress", "open", "next ", "null"] {
            assert_eq!(parse_status(raw), None, "{raw:?}");
        }
    }

    #[test]
    fn a_name_is_short_and_shows_as_it_is() {
        assert!(is_assignee("alice") && is_assignee(&"a".repeat(limits::NAME)));
        for raw in ["", "a\nb", "a\u{202e}b", &"a".repeat(limits::NAME + 1)] {
            assert!(!is_assignee(raw), "{raw:?}");
        }
    }
}
