use crate::{keys::read_key, ProtocolError};
use agency_proto::{DeviceChange, DeviceOp, Id, Kind, PublicKey, Signed, Timestamp};
use std::sync::Arc;

/// Immutable across a platform authentication prompt. Completion accepts only the signature.
#[derive(uniffi::Object)]
pub struct PreparedDeviceChange {
    body: DeviceChange,
    signer: Id,
    key: PublicKey,
    text: Vec<u8>,
}

/// Build the change that removes `device` from `account`'s devices in `org`, and retain the bytes the
/// signing device's key must sign. Only removal can be prepared: the body is made from typed fields, so it has
/// no unknown or duplicate member, and a device cannot be added or renamed from here. This checks the
/// shape of each field only; membership, custody, rank, freshness and that `signer` is a listed device remain
/// the node's checks. `signer` is not required to equal `public_key`'s device id: a device listed under
/// another id stays valid, and the node verifies against the key it lists for `signer`.
#[uniffi::export]
pub fn prepare_device_removal(
    org: String,
    account: String,
    device: String,
    at: String,
    signer: String,
    public_key: String,
) -> Result<Arc<PreparedDeviceChange>, ProtocolError> {
    let body = DeviceChange {
        org: Id::parse(&org).map_err(|_| ProtocolError::InvalidDeviceChange)?,
        account: Id::parse(&account).map_err(|_| ProtocolError::InvalidDeviceChange)?,
        op: DeviceOp::Remove {
            device: Id::parse(&device).map_err(|_| ProtocolError::InvalidDeviceChange)?,
        },
        at: Timestamp::parse(&at).map_err(|_| ProtocolError::InvalidDeviceChange)?,
    };
    let signer = Id::parse(&signer).map_err(|_| ProtocolError::InvalidSigner)?;
    let key = read_key(public_key)?;
    let text = Signed::signing_text(Kind::Device, &body)
        .map_err(|_| ProtocolError::InvalidDeviceChange)?;
    Ok(Arc::new(PreparedDeviceChange {
        body,
        signer,
        key,
        text,
    }))
}

#[uniffi::export]
impl PreparedDeviceChange {
    /// Exact UTF-8 bytes, including the protocol kind line; the caller signs them without re-encoding.
    pub fn signing_text(&self) -> Vec<u8> {
        self.text.clone()
    }

    /// A standard padded-base64 signature: 64 Ed25519 bytes or 64 P-256 r || s bytes (low s), never DER.
    /// Returns the signed change as canonical JSON, the body of `POST /api/devices/changes`.
    /// Cancelling the platform prompt requires no call to this method and produces no document.
    pub fn completed(&self, signature: String) -> Result<String, ProtocolError> {
        if signature.len() != 88 {
            return Err(ProtocolError::InvalidSignature);
        }
        let signed = Signed::completed(
            Kind::Device,
            self.body.clone(),
            self.signer.clone(),
            signature,
            &self.key,
        )
        .map_err(|_| ProtocolError::InvalidSignature)?;
        agency_proto::canonical::canonical_of(&signed)
            .map_err(|_| ProtocolError::InvalidDeviceChange)
    }
}
