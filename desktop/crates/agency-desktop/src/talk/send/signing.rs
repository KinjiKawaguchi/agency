//! What the app signs and posts a message with: the key's provider for the device, and the one request that takes the
//! signed message to the home node.
use desktop_client::{Error, signin::KeptFor, talk::MessageAnswer};
use desktop_decide::{DeviceKey, NotForThisSignIn, Provider, RawKey, Signer};
use std::sync::{Arc, Mutex};

/// Posts the body of a signed message to the home node and says what came of it. The same bytes are given for every
/// post of the same message.
pub type PostMessage = Arc<dyn Fn(&[u8]) -> Result<MessageAnswer, Error> + Send + Sync>;

/// What the app can sign a message with on this machine.
#[derive(Clone)]
pub enum TalkSigning {
    /// No key provider that is qualified to sign is here, so the app shows no send button that cannot work and says why.
    Unavailable,
    /// A key the app may sign with, and the app is not yet a device of the account: the box says so and offers the page
    /// where it asks to be added (#2138).
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "made once the app has a key it may sign with (#2138)"
        )
    )]
    NotAdded,
    /// The device whose key signs, and the key that asks the person for each signature (#2138; until it is wired only
    /// tests have one).
    #[cfg_attr(
        not(test),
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
    /// The device of `key`, signing for the sign-in of `sending`, the client that posts what is signed. The pair of home
    /// node and account is the one that client's token was kept for (`KeptFor`), and no caller gives it, so a signer
    /// cannot be made for a pair other than the one its message is posted over. The signer is made from the key (its
    /// account, its device, its public key) and the provider is the key itself, so that no caller can pair a signer
    /// with a provider of another key: a key of another pair is refused.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "made from the app's device key once it is wired (#2138)"
        )
    )]
    pub fn of<K: RawKey + Send + 'static>(
        key: DeviceKey<K>,
        sending: &impl KeptFor,
    ) -> Result<Self, NotForThisSignIn> {
        let kept = sending.kept_for();
        let signer = key.signer_for_sign_in(kept.origin(), kept.account())?;
        Ok(Self {
            signer,
            provider: Arc::new(Mutex::new(key)),
        })
    }

    /// A device and a provider of a test's own making: no key of the app's.
    #[cfg(test)]
    pub fn new(
        account: agency_proto::Id,
        device: agency_proto::Id,
        key: agency_proto::PublicKey,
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
