//! Public device-key operations for native clients. Private keys stay with the platform.
mod envelope;
mod keys;
mod message;

pub use envelope::{prepare_envelope, PreparedEnvelope};
pub use keys::{public_key_details, KeyDetails};
pub use message::{prepare_message, PreparedMessage};

uniffi::setup_scaffolding!();

#[derive(Debug, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum ProtocolError {
    #[error("Invalid public key")]
    InvalidPublicKey,
    #[error("Invalid envelope")]
    InvalidEnvelope,
    #[error("Invalid message")]
    InvalidMessage,
    #[error("Invalid signer")]
    InvalidSigner,
    #[error("Invalid signature")]
    InvalidSignature,
}
