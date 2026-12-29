//! What the node answered to the post of a signed decision, as the app acts on it (protocol.md, `POST
//! /api/orgs/<org>/teams/<team>/envelopes`).
use crate::talk::{MessageAnswer, message_answer};

/// What came of the post of a signed decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DecisionAnswer {
    /// The node has the decision (any 2xx): whether the team took it is in the decision log.
    Taken,
    /// The sign-in is gone; a new one mends it.
    SignInGone,
    /// The node did not take the decision as signed by a device of the account.
    DeviceNotAccepted,
    /// The node refused this decision, and refuses it again however often it is sent.
    Refused,
    /// The node could not keep it now (408, 429, 503).
    Busy,
    /// The node did not answer, or failed: it may have kept the decision.
    NotAnswering,
}

/// The answer to a post of a decision from its status and body. A 401 and every refusal are told apart by the rule of the
/// messages' post (`message_answer`), which the node answers with the same codes; what differs is that any 2xx is a
/// decision the node has, whatever its body says.
pub(crate) fn decision_answer(
    status: u16,
    body: &[u8],
    is_signed_in: impl FnOnce() -> Option<bool>,
) -> DecisionAnswer {
    match status {
        200..=299 => return DecisionAnswer::Taken,
        408 => return DecisionAnswer::Busy,
        _ => {}
    }
    match message_answer(status, body, None, is_signed_in) {
        MessageAnswer::SignInGone => DecisionAnswer::SignInGone,
        MessageAnswer::DeviceNotAccepted => DecisionAnswer::DeviceNotAccepted,
        MessageAnswer::NotAccount | MessageAnswer::Refused(_) => DecisionAnswer::Refused,
        MessageAnswer::Busy { .. } => DecisionAnswer::Busy,
        // A success never gets here: every 2xx is answered above.
        MessageAnswer::Taken(_) | MessageAnswer::NotAnswering => DecisionAnswer::NotAnswering,
    }
}
