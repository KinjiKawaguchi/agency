//! Public device-key operations for native clients. Private keys stay with the platform.
mod envelope;
mod keys;

pub use envelope::{prepare_envelope, PreparedEnvelope};
pub use keys::{public_key_details, KeyDetails};

uniffi::setup_scaffolding!();

#[derive(Debug, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum ProtocolError {
    #[error("Invalid public key")]
    InvalidPublicKey,
    #[error("Invalid envelope")]
    InvalidEnvelope,
    #[error("Invalid signer")]
    InvalidSigner,
    #[error("Invalid signature")]
    InvalidSignature,
}
