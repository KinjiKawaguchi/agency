//! What a `createTicket` decision asks of the team's runtime (docs/protocol.md, "Creating a ticket"): one new
//! ticket on the team's board, made at most once for each envelope id. It travels as an envelope's `payload` (the
//! title as `text`, the priority as `choice`) and `target`, and to the runtime as the `createTicket` op.
use crate::ids::{EnvelopeId, Id};
use crate::tickets::Priority;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The optional operation name for `RuntimeCall::CreateTicket` in `Describe::ops`.
pub const CREATE_TICKET_OP: &str = "createTicket";

/// A ticket to make: where, with what title and priority, for whom, and under which envelope id. The runtime
/// makes at most one ticket for an `id`, marks it with that id, looks for the mark before it makes one, and
/// serializes the calls for one `id`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct NewTicket {
    /// The envelope's id.
    pub id: EnvelopeId,
    /// A `createWith` the runtime gave in `tickets`.
    pub target: String,
    /// The title, trimmed: 1 to 200 characters, no line break and no character that hides or reorders text.
    pub title: String,
    /// The ticket's own priority, when it is to have one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<Priority>,
    /// The org member who decided: the team's owner.
    pub by: Id,
    #[serde(
        default,
        rename = "byParticipant",
        skip_serializing_if = "Option::is_none"
    )]
    pub by_participant: Option<String>,
}

/// The result of `createTicket`: the item reference of the ticket that was made, or, for an `id` it made one
/// for already, of that ticket.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TicketCreated {
    #[serde(rename = "ref")]
    #[ts(rename = "ref")]
    pub reference: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_call_is_written_as_the_protocol_says() {
        let call = crate::runtime::RuntimeCall::CreateTicket(NewTicket {
            id: EnvelopeId::from_bytes([1; 16]),
            target: "app#10".into(),
            title: "Fix the sign-in link".into(),
            priority: Some(Priority::High),
            by: Id::parse("alice").unwrap(),
            by_participant: Some("owner".into()),
        });
        assert_eq!(
            serde_json::to_value(&call).unwrap(),
            serde_json::json!({
                "op": "createTicket", "id": "01010101010101010101010101010101", "target": "app#10",
                "title": "Fix the sign-in link", "priority": "high", "by": "alice", "byParticipant": "owner"
            })
        );
        let bare = r#"{"op":"createTicket","id":"01010101010101010101010101010101","target":"app","title":"t","by":"alice"}"#;
        let read: crate::runtime::RuntimeCall = serde_json::from_str(bare).unwrap();
        assert!(matches!(
            read,
            crate::runtime::RuntimeCall::CreateTicket(NewTicket {
                priority: None,
                by_participant: None,
                ..
            })
        ));
    }

    #[test]
    fn the_result_names_the_ref() {
        let created: TicketCreated = serde_json::from_str(r#"{"ref":"app#31"}"#).unwrap();
        assert_eq!(created.reference, "app#31");
    }
}
