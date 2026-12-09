//! A message to an agent, prepared and completed as a decision is: made once from what the person wrote, signed as
//! the protocol's own bytes under the kind line of a message, and a document only from a signature that verifies.
//! A node never signs a message, and the signature of a decision is no signature of a message: the kind line differs.
use crate::complete::{NoDocument, finish};
use crate::prepare::NotPrepared;
use crate::provider::{Outcome, SignRequest};
use crate::request::Signer;
use agency_proto::conversation_answers::SignedMessageInput;
use agency_proto::{EnvelopeId, Id, Kind, Message, Signed};

/// The kind line of a message's signed text.
const KIND: Kind = Kind::Message;

/// Where a message goes: the team, and the agent's `talkWith` as the team's runtime gave it in the list, never built
/// from a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageTarget {
    pub org: Id,
    pub team: Id,
    pub talk_with: String,
}

/// A message ready for the key: the message, its signed text, and the device whose key signs it. None of them changes
/// after preparation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedMessage {
    message: Message,
    text: Vec<u8>,
    signer: Signer,
}

impl PreparedMessage {
    pub fn message(&self) -> &Message {
        &self.message
    }

    /// The bytes the key signs: `agency-proto`'s signed text of the message.
    pub fn signing_text(&self) -> &[u8] {
        &self.text
    }

    pub fn signer(&self) -> &Signer {
        &self.signer
    }

    /// The one request for the provider that this message gives: the key it was prepared for and the SHA-256 of its
    /// signed text, always asking the person.
    pub fn sign_request(&self) -> SignRequest {
        SignRequest::for_text(&self.signer.key, &self.text)
    }
}

/// Prepares the message with `text` (as written, never trimmed or cleaned) to `target`, signed by `signer`'s key. `id`
/// and `at` are the message's own, from the app's random source and clock, made for this message alone.
pub fn prepare_message(
    target: &MessageTarget,
    text: &str,
    signer: &Signer,
    (id, at): (EnvelopeId, String),
) -> Result<PreparedMessage, NotPrepared> {
    let message = Message {
        id,
        org: target.org.clone(),
        team: target.team.clone(),
        to: target.talk_with.clone(),
        text: text.to_owned(),
        in_reply_to: None,
        account: signer.account.clone(),
        at,
    };
    message.validate().map_err(|_| NotPrepared::Shape)?;
    let text = Signed::<Message>::signing_text(KIND, &message).map_err(|_| NotPrepared::Shape)?;
    Ok(PreparedMessage {
        message,
        text,
        signer: signer.clone(),
    })
}

/// The signed message of `prepared` from the provider's `outcome`: only a signature that, with its `s` made the low
/// one, verifies over the prepared text with the kept public key of the device it was prepared for. Every other
/// answer is no document.
pub fn complete_message(
    prepared: PreparedMessage,
    outcome: Outcome,
) -> Result<Signed<Message>, NoDocument> {
    finish(KIND, prepared.message, &prepared.signer, outcome)
}

/// The body of the post of a signed message: `SignedMessageInput` as JSON. The very bytes are kept for every post of
/// the same message, since a node takes a copy as the same only when it is the same bytes.
pub fn message_body(signed: Signed<Message>) -> Vec<u8> {
    serde_json::to_vec(&SignedMessageInput { message: signed })
        .expect("a signed message is JSON that serializes")
}
