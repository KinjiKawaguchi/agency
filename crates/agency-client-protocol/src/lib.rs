//! Public device-key operations for native clients. Private keys stay with the platform.
mod device_change;
mod envelope;
mod held_approval;
mod keys;
mod message;

pub use device_change::{prepare_device_removal, PreparedDeviceChange};
pub use envelope::{prepare_envelope, PreparedEnvelope};
pub use held_approval::{
    complete_held_approval, held_approval_change_digest, held_approval_signing_text,
    prepare_held_approval, read_held_terms, HeldChangeFields, HeldTerms, PreparedHeldApproval,
};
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
    #[error("Invalid device change")]
    InvalidDeviceChange,
    #[error("Invalid held approval")]
    InvalidHeldApproval,
}
