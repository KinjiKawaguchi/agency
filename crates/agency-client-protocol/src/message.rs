use crate::ProtocolError;
use std::sync::Arc;

/// Immutable message signing input. Completion accepts only the platform signature.
#[derive(uniffi::Object)]
pub struct PreparedMessage;

#[uniffi::export]
pub fn prepare_message(
    _body_json: String,
    _signer: String,
    _public_key: String,
) -> Result<Arc<PreparedMessage>, ProtocolError> {
    Err(ProtocolError::InvalidMessage)
}

#[uniffi::export]
impl PreparedMessage {
    pub fn signing_text(&self) -> Vec<u8> {
        Vec::new()
    }
    pub fn completed(&self, _signature: String) -> Result<String, ProtocolError> {
        Err(ProtocolError::InvalidSignature)
    }
}
