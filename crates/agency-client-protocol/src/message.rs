use crate::{keys::read_key, ProtocolError};
use agency_proto::{Id, Kind, Message, PublicKey, Signed};
use std::sync::Arc;

// Covers the message's bounded strings even when every character needs a JSON escape.
const MAX_MESSAGE_BYTES: usize = 64 * 1024;

/// Immutable across a platform authentication prompt. Completion accepts only the signature.
#[derive(uniffi::Object)]
pub struct PreparedMessage {
    body: Message,
    signer: Id,
    key: PublicKey,
    text: Vec<u8>,
}

/// Parse the exact signed schema, validate its shape, and retain the bytes the platform key must sign.
/// This checks no membership, custody, freshness or replay state; those remain the node's checks.
#[uniffi::export]
pub fn prepare_message(
    body_json: String,
    signer: String,
    public_key: String,
) -> Result<Arc<PreparedMessage>, ProtocolError> {
    if body_json.len() > MAX_MESSAGE_BYTES {
        return Err(ProtocolError::InvalidMessage);
    }
    // The closed Message schema refuses unknown and duplicate fields. Every field is
    // a string (apart from the optional reply id), so nested data is not accepted.
    let body: Message =
        serde_json::from_str(&body_json).map_err(|_| ProtocolError::InvalidMessage)?;
    body.validate().map_err(|_| ProtocolError::InvalidMessage)?;
    let signer = Id::parse(&signer).map_err(|_| ProtocolError::InvalidSigner)?;
    let key = read_key(public_key)?;
    let text =
        Signed::signing_text(Kind::Message, &body).map_err(|_| ProtocolError::InvalidMessage)?;
    Ok(Arc::new(PreparedMessage {
        body,
        signer,
        key,
        text,
    }))
}

#[uniffi::export]
impl PreparedMessage {
    /// Exact UTF-8 bytes, including the protocol kind line; the caller signs them without re-encoding.
    pub fn signing_text(&self) -> Vec<u8> {
        self.text.clone()
    }

    /// A standard padded-base64 signature: 64 Ed25519 bytes or 64 P-256 r || s bytes, never DER.
    /// Cancelling the platform prompt requires no call to this method and produces no document.
    pub fn completed(&self, signature: String) -> Result<String, ProtocolError> {
        if signature.len() != 88 {
            return Err(ProtocolError::InvalidSignature);
        }
        let signed = Signed::completed(
            Kind::Message,
            self.body.clone(),
            self.signer.clone(),
            signature,
            &self.key,
        )
        .map_err(|_| ProtocolError::InvalidSignature)?;
        agency_proto::canonical::canonical_of(&signed).map_err(|_| ProtocolError::InvalidMessage)
    }
}
