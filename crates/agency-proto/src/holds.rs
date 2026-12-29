//! A request the person it waits for has put off (docs/protocol.md, "Holding a request"). The hold is that person's own:
//! their home node keeps it, and nothing of it is signed or sent to another node.
use crate::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The body of `POST .../requests/<id>/hold`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct HoldInput {
    /// When the request comes back by itself; without it, the hold has no time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<Timestamp>,
}

/// A hold, as the home node keeps and lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct RequestHold {
    /// When the request was put off, by the node's clock.
    pub at: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<Timestamp>,
    /// The app the call that set the hold said it came from: the platform and version of its `x-agency-client`
    /// header. The node does not check it. Left out when the call named none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claimed_client: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hold_is_written_in_camel_case_and_leaves_out_what_it_has_not() {
        let at = Timestamp::parse("2026-11-24T12:00:00Z").unwrap();
        let bare = RequestHold {
            at: at.clone(),
            until: None,
            claimed_client: None,
        };
        assert_eq!(
            serde_json::to_value(&bare).unwrap(),
            serde_json::json!({ "at": "2026-11-24T12:00:00Z" })
        );
        let full = RequestHold {
            until: Some(at.clone()),
            claimed_client: Some("ios 0.9.0".into()),
            at,
        };
        assert_eq!(
            serde_json::to_value(&full).unwrap(),
            serde_json::json!({
                "at": "2026-11-24T12:00:00Z",
                "until": "2026-11-24T12:00:00Z",
                "claimedClient": "ios 0.9.0"
            })
        );
    }

    #[test]
    fn the_body_refuses_a_member_it_does_not_know() {
        assert_eq!(
            serde_json::from_str::<HoldInput>("{}").unwrap(),
            HoldInput::default()
        );
        assert!(serde_json::from_str::<HoldInput>(r#"{"untill":"2026-11-24T12:00:00Z"}"#).is_err());
    }
}
