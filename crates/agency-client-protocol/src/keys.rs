use crate::ProtocolError;
use agency_proto::PublicKey;

#[derive(Debug, uniffi::Record)]
pub struct KeyDetails {
    pub public_key: String,
    pub fingerprint: String,
    pub pairing_code: String,
    pub device_id: String,
    pub is_ed25519: bool,
}

pub(crate) fn read_key(encoded: String) -> Result<PublicKey, ProtocolError> {
    if encoded.len() > 128 {
        return Err(ProtocolError::InvalidPublicKey);
    }
    PublicKey::try_from(encoded).map_err(|_| ProtocolError::InvalidPublicKey)
}

#[uniffi::export]
pub fn public_key_details(encoded: String) -> Result<KeyDetails, ProtocolError> {
    let key = read_key(encoded)?;
    Ok(KeyDetails {
        public_key: key.encoded(),
        fingerprint: key.fingerprint(),
        pairing_code: key.pairing_code(),
        device_id: key.device_id().to_string(),
        is_ed25519: key.is_ed25519(),
    })
}
