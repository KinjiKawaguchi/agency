use crate::{keys::read_key, ProtocolError};
use agency_proto::{Envelope, Id, Kind, PublicKey, Signed};
use std::sync::Arc;

// Covers the envelope's bounded strings even when every character needs a JSON escape.
const MAX_ENVELOPE_BYTES: usize = 64 * 1024;

/// Immutable across a platform authentication prompt. Completion accepts only the signature.
#[derive(uniffi::Object)]
pub struct PreparedEnvelope {
    body: Envelope,
    signer: Id,
    key: PublicKey,
    text: Vec<u8>,
}

/// Parse the exact signed schema, validate its shape, and retain the bytes the platform key must sign.
/// This checks no membership, custody, freshness or replay state; those remain the node's checks.
#[uniffi::export]
pub fn prepare_envelope(
    body_json: String,
    signer: String,
    public_key: String,
) -> Result<Arc<PreparedEnvelope>, ProtocolError> {
    if body_json.len() > MAX_ENVELOPE_BYTES {
        return Err(ProtocolError::InvalidEnvelope);
    }
    // The closed Envelope/Payload schema refuses unknown and duplicate members. Its only
    // nested value is Payload; arrays, deeper containers and numeric fields cannot be read.
    let body: Envelope =
        serde_json::from_str(&body_json).map_err(|_| ProtocolError::InvalidEnvelope)?;
    body.validate()
        .map_err(|_| ProtocolError::InvalidEnvelope)?;
    let signer = Id::parse(&signer).map_err(|_| ProtocolError::InvalidSigner)?;
    let key = read_key(public_key)?;
    let text =
        Signed::signing_text(Kind::Envelope, &body).map_err(|_| ProtocolError::InvalidEnvelope)?;
    Ok(Arc::new(PreparedEnvelope {
        body,
        signer,
        key,
        text,
    }))
}

#[uniffi::export]
impl PreparedEnvelope {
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
            Kind::Envelope,
            self.body.clone(),
            self.signer.clone(),
            signature,
            &self.key,
        )
        .map_err(|_| ProtocolError::InvalidSignature)?;
        agency_proto::canonical::canonical_of(&signed).map_err(|_| ProtocolError::InvalidEnvelope)
    }
}
