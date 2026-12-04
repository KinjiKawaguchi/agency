//! From the provider's answer to a signed document, or to nothing.
use crate::prepare::{KIND, Prepared};
use crate::provider::Outcome;
use crate::request::Signer;
use agency_proto::{Envelope, Signed};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;

/// Why an answer of the provider made no document. Nothing was signed that can be sent, and nothing is retried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoDocument {
    Cancelled,
    SilentContext,
    ProviderFailed,
    KeyInvalidated,
    /// The provider answered bytes that are no P-256 signature.
    Malformed,
    /// The signature does not verify over the prepared text with the kept public key.
    DoesNotVerify,
}

/// The document of `prepared` from the provider's `outcome`: only a signature that, with its `s` made the low one,
/// verifies over the prepared signed text with the signer's kept public key. Every other answer is no document.
pub fn complete(
    prepared: Prepared,
    outcome: Outcome,
    signer: &Signer,
) -> Result<Signed<Envelope>, NoDocument> {
    let raw = match outcome {
        Outcome::Signed(raw) => raw,
        Outcome::Cancelled => return Err(NoDocument::Cancelled),
        Outcome::SilentContext => return Err(NoDocument::SilentContext),
        Outcome::Failed => return Err(NoDocument::ProviderFailed),
        Outcome::KeyInvalidated => return Err(NoDocument::KeyInvalidated),
    };
    let signature = low_s(&raw).ok_or(NoDocument::Malformed)?;
    Signed::completed(
        KIND,
        prepared.into_envelope(),
        signer.device.clone(),
        signature,
        &signer.key,
    )
    .map_err(|_| NoDocument::DoesNotVerify)
}

/// `raw` (`r` then `s`, 64 bytes) with its `s` in the low half, as standard base64: the only form a node accepts.
/// Platform ECDSA does not normalise, so about half of its signatures come with the high `s`.
pub fn low_s(raw: &[u8]) -> Option<String> {
    let signature = p256::ecdsa::Signature::from_slice(raw).ok()?;
    Some(STANDARD.encode(signature.normalize_s().to_bytes()))
}
