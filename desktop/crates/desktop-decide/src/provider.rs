//! The port to the platform's key provider: one request per send, and what the provider answered.
use crate::prepare::Prepared;
use agency_proto::PublicKey;
use sha2::{Digest, Sha256};

/// What the provider is asked to sign: with which key (the public key the decision was prepared for, which the
/// provider's key reference must match), the SHA-256 of the prepared signed text, taken once here, and whether it may
/// sign without asking the person. The app never sets `silent`: every signature asks for the person's presence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignRequest {
    pub key: PublicKey,
    pub digest: [u8; 32],
    pub silent: bool,
}

impl SignRequest {
    pub(crate) fn of(prepared: &Prepared) -> Self {
        Self::for_text(&prepared.signer().key, prepared.signing_text())
    }

    /// The request for `text`, the prepared signed text of a document made for `key`: always asking the person.
    pub(crate) fn for_text(key: &PublicKey, text: &[u8]) -> Self {
        Self {
            key: key.clone(),
            digest: Sha256::digest(text).into(),
            silent: false,
        }
    }
}

/// The provider's answer to one request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A P-256 signature as the 64 bytes `r` then `s`, as the provider gave them (its `s` may be the high one).
    Signed(Vec<u8>),
    /// The person cancelled the check, or the system did.
    Cancelled,
    /// The provider would have needed to ask the person and was told not to.
    SilentContext,
    /// Any other error of the provider.
    Failed,
    /// The key is gone or can no longer be used.
    KeyInvalidated,
}

/// A key provider that asks the person for each signature (the platform adapter), or a fake in tests.
pub trait Provider {
    fn sign(&mut self, request: &SignRequest) -> Outcome;
}
