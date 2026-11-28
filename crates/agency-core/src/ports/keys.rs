//! The keys a node signs with apart from its account key: the root keys of the orgs it is root of, and their sequencer keys.
use agency_proto::{Id, PublicKey};

/// The root keys of the orgs this node is root of, kept apart from its account key: the account key
/// signs automated things (reads, join requests), a root key only org definition versions, which a
/// person makes. An adapter reads a secret only to sign, may ask for the owner's presence first, and
/// never lets it out. An org created before root keys were kept apart uses the account key as its root
/// until it is rotated (`orgs::rotate_root`).
/// The sequencer keys of the orgs this node is root of (agency#684): the key that marks a unit-signed version's place
/// in the chain. It is used unattended, so it never asks for presence and is kept apart from the root keys (never in
/// the root key's store or item): a mark proves a version's place, never its content.
/// A mark the root's node made (agency#684): which version, for which unit, and when this node made it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitMark {
    pub version: u64,
    pub unit: Id,
    pub at: String,
}

impl UnitMark {
    pub fn new(version: u64, unit: Id, at: String) -> Self {
        Self { version, unit, at }
    }
}

pub trait SequencerKeys: Send + Sync {
    /// Makes a new sequencer key for `org`, keeps it, and answers its public key.
    fn create(&self, org: &Id) -> std::result::Result<PublicKey, String>;
    /// Whether this node keeps the secret of `key` as a sequencer key of `org`.
    fn holds(&self, org: &Id, key: &PublicKey) -> bool;
    /// Signs `message` with `key`, a sequencer key of `org` kept here, without asking anyone.
    fn sign(
        &self,
        org: &Id,
        key: &PublicKey,
        message: &[u8],
    ) -> std::result::Result<String, String>;
}

pub trait RootKeys: Send + Sync {
    /// Makes a new root key for `org`, keeps it, and answers its public key.
    fn create(&self, org: &Id) -> std::result::Result<PublicKey, String>;
    /// Whether this node keeps the secret of `key` as a root key of `org`. Never asks for presence.
    fn holds(&self, org: &Id, key: &PublicKey) -> bool;
    /// Whether the key may be here: `holds`, or a store that cannot say right now (a locked keychain). Only
    /// for knowing that this node is the root; anything that acts on the key being here uses `holds`.
    fn may_hold(&self, org: &Id, key: &PublicKey) -> bool {
        self.holds(org, key)
    }
    /// Signs `message` with `key`, a root key of `org` kept here. `purpose` says what it signs, for a
    /// presence prompt. Refused when the owner does not confirm, or the key is not kept here.
    fn sign(
        &self,
        org: &Id,
        key: &PublicKey,
        message: &[u8],
        purpose: &str,
    ) -> std::result::Result<String, String>;
    /// Forgets a root key of `org` that no version will be signed with again.
    fn forget(&self, org: &Id, key: &PublicKey) -> std::result::Result<(), String>;
    /// Whether signing asks for the owner's presence (a keychain). A root's node then never signs because
    /// someone else asked: it holds the change for `agency root-sign`.
    fn needs_presence(&self) -> bool {
        false
    }
    /// Asks for presence once, saying `purpose`, then hands `work` a signer for that one run: several
    /// versions in a row, one press. The secret is held in memory for the run only.
    fn with_signer(
        &self,
        org: &Id,
        key: &PublicKey,
        purpose: &str,
        work: &mut dyn FnMut(&RootSigner) -> std::result::Result<(), String>,
    ) -> std::result::Result<(), String> {
        let signer = |message: &[u8]| self.sign(org, key, message, purpose);
        work(&signer)
    }
    /// Whether a key made here cannot be copied out (a keychain), so that an org must have a recovery key
    /// before its root moves here: without one, losing this machine would lose the org.
    fn needs_recovery(&self) -> bool {
        false
    }
}

/// Signs one message with a root key, within `RootKeys::with_signer`.
pub type RootSigner<'a> = dyn Fn(&[u8]) -> std::result::Result<String, String> + 'a;
