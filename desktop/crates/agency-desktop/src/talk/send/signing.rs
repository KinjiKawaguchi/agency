//! What the app signs and posts a message with: the key's provider for the device, and the one request that takes the
//! signed message to the home node.
use agency_proto::PublicKey;
use desktop_client::{Error, talk::MessageAnswer};
use desktop_decide::{Provider, Signer};
use std::sync::{Arc, Mutex};

/// Posts the body of a signed message to the home node and says what came of it. The same bytes are given for every
/// post of the same message.
pub type PostMessage = Arc<dyn Fn(&[u8]) -> Result<MessageAnswer, Error> + Send + Sync>;

/// What the app can sign a message with on this machine.
#[derive(Clone)]
pub enum TalkSigning {
    /// No key provider that is qualified to sign is here, so the app shows no send button that cannot work and says why.
    Unavailable,
    /// The device whose key signs, and the provider that asks the person for each signature (#2138; until it exists only
    /// tests and the capture build have one).
    #[cfg_attr(
        not(any(test, feature = "capture-fixtures")),
        expect(dead_code, reason = "made by the platform's key provider (#2138)")
    )]
    Ready(Box<TalkReady>),
}

/// The signer and its provider.
#[derive(Clone)]
pub struct TalkReady {
    pub(super) signer: Signer,
    pub(super) provider: Arc<Mutex<dyn Provider + Send>>,
}

impl TalkReady {
    /// The device `device` of the account, whose key is `key`, and the provider that signs with it. The device is the one
    /// the key names: a signer whose device and key were two independent things could ask for the signature of one
    /// device's key and name another device as the signer, which no node takes.
    #[cfg_attr(
        not(any(test, feature = "capture-fixtures")),
        expect(dead_code, reason = "made by the platform's key provider (#2138)")
    )]
    pub fn new(
        account: agency_proto::Id,
        device: agency_proto::Id,
        key: PublicKey,
        provider: Arc<Mutex<dyn Provider + Send>>,
    ) -> Option<Self> {
        if device != key.device_id() {
            return None;
        }
        Some(Self {
            signer: Signer {
                account,
                device,
                key,
            },
            provider,
        })
    }
}
