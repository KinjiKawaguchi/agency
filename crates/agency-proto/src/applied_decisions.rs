//! The lasting record of the decisions a team's node applied (docs/protocol.md, "The decision record"): one line
//! for each decision, kept by the node that runs the team. `agency decisions --json` prints one `AppliedDecision`
//! per line and `GET /api/orgs/<org>/teams/<team>/applied-decisions` answers them as `AppliedDecisions`; both are
//! worked out by the same function of the node, so the two never disagree.
use crate::{EnvelopeId, EnvelopeKind, Id};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One decision the node applied to a team it runs. A line is read with the fields it has, so that a record written by
/// a later release, which may add one, stays readable by this one. The member and the device are the ones the node verified
/// (the member the signing device belongs to, and the device whose signature matched), never what the envelope says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct AppliedDecision {
    /// The envelope's id.
    pub id: EnvelopeId,
    /// When this node applied it (RFC 3339, by the node's clock).
    pub applied_at: String,
    /// On a decision that ends a request's wait, when that wait began: when the request was raised, or, after an
    /// earlier decision, when the team's reply brought it back (RFC 3339). Left out on a comment, which ends no
    /// wait, when the decision answers no request (`prioritize`, `createTicket`), when the time cannot be told,
    /// and on a line written without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_at: Option<String>,
    pub kind: EnvelopeKind,
    /// The request or ticket the decision is about.
    pub target: String,
    /// The member who decided.
    pub member: Id,
    /// The device that signed the envelope.
    pub device: Id,
    /// The seat or external party the decision answered for, when the member answered for one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answered_for: Option<Id>,
    /// The decision's text. Kept only when the node's `audit.keepText` is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The decision's choice. Kept only when the node's `audit.keepText` is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<String>,
}

/// The lines a read of the record returns when it names no `limit`.
pub const DEFAULT_LIMIT: usize = 200;
/// The most lines a read of the record may ask for.
pub const MOST_LIMIT: usize = 1000;

/// `GET /api/orgs/<org>/teams/<team>/applied-decisions`: the lines `agency decisions --json` prints, oldest first,
/// at most `limit` of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct AppliedDecisions {
    pub entries: Vec<AppliedDecision>,
    /// Lines after the last one were left out because of `limit`: ask again with `after` set to its `id`. Left
    /// out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, type = "boolean")]
    pub more: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const SAMPLE: &str = include_str!("../../../testdata/applied-decisions.sample.json");

    #[test]
    fn the_sample_survives_a_round_trip_and_leaves_out_what_has_no_value() {
        let record: AppliedDecisions = serde_json::from_str(SAMPLE).unwrap();
        let again = serde_json::to_value(&record).unwrap();
        assert_eq!(again, serde_json::from_str::<Value>(SAMPLE).unwrap());
        assert!(
            !SAMPLE.contains("null"),
            "an optional field is left out, never null"
        );
    }

    #[test]
    fn the_sample_has_a_line_with_the_text_and_one_for_a_seat_without() {
        let record: AppliedDecisions = serde_json::from_str(SAMPLE).unwrap();
        assert!(record.more);
        assert_eq!(record.entries[0].text.as_deref(), Some("Ship it."));
        assert!(record.entries[0].answered_for.is_none());
        assert!(record.entries[1].text.is_none() && record.entries[1].answered_for.is_some());
    }

    #[test]
    fn more_is_written_only_when_there_is_more() {
        let record: AppliedDecisions = serde_json::from_str(SAMPLE).unwrap();
        let none = AppliedDecisions {
            more: false,
            ..record
        };
        assert!(serde_json::to_value(&none).unwrap().get("more").is_none());
    }

    #[test]
    fn a_line_with_a_field_it_does_not_know_is_still_read() {
        let line = r#"{"id":"00000000000000000000000000000000","appliedAt":"2026-11-24T12:00:00Z","kind":"answer","target":"r-1","member":"alice","device":"d-1","extra":1}"#;
        let read: AppliedDecision = serde_json::from_str(line).unwrap();
        assert_eq!(read.target, "r-1");
        assert_eq!(read.asked_at, None, "a line without it says nothing");
    }
}
