//! A request the person is in talk about (docs/protocol.md, "Requests in talk"): their home node reads it from the
//! request's thread, and keeps how far the person has seen the team's replies.
use crate::view::Request;
use crate::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A request in talk, as the home node lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct RequestInTalk {
    /// When the team last replied after the person's newest comment. Left out when it has not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replied_at: Option<Timestamp>,
    /// Whether the person has not seen that reply; false when there is none.
    pub is_unread: bool,
}

/// The body of `POST .../requests/<id>/seen`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct SeenInput {
    /// The `at` of the newest message of the thread the person was shown.
    pub up_to: Timestamp,
}

/// What a team's node answers `GET /fed/v1/teams/<org>/<team>/requests-in-talk` with: requests on the team's turn,
/// as a view gives them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RequestsInTalk {
    pub requests: Vec<Request>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_in_talk_is_written_in_camel_case_and_leaves_out_a_reply_that_is_not_there() {
        let waiting = RequestInTalk {
            replied_at: None,
            is_unread: false,
        };
        assert_eq!(
            serde_json::to_value(&waiting).unwrap(),
            serde_json::json!({ "isUnread": false })
        );
        let replied = RequestInTalk {
            replied_at: Some(Timestamp::parse("2026-11-24T12:00:00Z").unwrap()),
            is_unread: true,
        };
        assert_eq!(
            serde_json::to_value(&replied).unwrap(),
            serde_json::json!({ "repliedAt": "2026-11-24T12:00:00Z", "isUnread": true })
        );
    }

    #[test]
    fn a_seen_body_with_another_field_is_refused() {
        let body = r#"{ "upTo": "2026-11-24T12:00:00Z", "up_to": "x" }"#;
        assert!(serde_json::from_str::<SeenInput>(body).is_err());
    }
}
