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
    /// How many things the version removed, which the hourly limit of an agent's key counts.
    #[serde(default)]
    pub removals: u32,
}

impl UnitMark {
    pub fn new(version: u64, unit: Id, at: String) -> Self {
        Self {
            version,
            unit,
            at,
            removals: 0,
        }
    }

    #[must_use]
    pub fn with_removals(self, removals: u32) -> Self {
        Self { removals, ..self }
    }
}

/// A suspension the root's node keeps: it marks no version of `public_key` for `unit`. One with no key, which releases
/// before the key was kept wrote, is of whatever key the unit has.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "StoredSuspension", into = "StoredSuspension")]
pub struct SuspendedKey {
    pub unit: Id,
    pub public_key: Option<PublicKey>,
}

impl SuspendedKey {
    pub fn new(unit: Id, public_key: PublicKey) -> Self {
        Self {
            unit,
            public_key: Some(public_key),
        }
    }

    /// Whether this suspends `key` as the key of `unit`.
    pub fn is_of(&self, unit: &Id, key: &PublicKey) -> bool {
        &self.unit == unit && self.public_key.as_ref().is_none_or(|one| one == key)
    }
}

/// `SuspendedKey` as the file holds it: the unit's id alone, or the unit and the key.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
enum StoredSuspension {
    AnyKey(Id),
    Key {
        unit: Id,
        #[serde(rename = "publicKey")]
        public_key: PublicKey,
    },
}

impl From<StoredSuspension> for SuspendedKey {
    fn from(stored: StoredSuspension) -> Self {
        match stored {
            StoredSuspension::AnyKey(unit) => Self {
                unit,
                public_key: None,
            },
            StoredSuspension::Key { unit, public_key } => Self::new(unit, public_key),
        }
    }
}

impl From<SuspendedKey> for StoredSuspension {
    fn from(kept: SuspendedKey) -> Self {
        match kept.public_key {
            None => Self::AnyKey(kept.unit),
            Some(public_key) => Self::Key {
                unit: kept.unit,
                public_key,
            },
        }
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
    /// Removes `key`, a sequencer key of `org` kept here and named by no version: the one a new key replaced, or
    /// one made for a version that was not written. Removing a key that is not here is not an error.
    fn remove(&self, org: &Id, key: &PublicKey) -> std::result::Result<(), String>;
    /// Moves `key`, a sequencer key of `org` kept here, into the store's archive `name`, which nothing signs from, and
    /// answers where it is kept now. A store that keeps no archive refuses and keeps the key.
    fn archive(
        &self,
        _org: &Id,
        _key: &PublicKey,
        _name: &str,
    ) -> std::result::Result<String, String> {
        Err("this store keeps no archive".into())
    }
    /// Whether `sign` can read the key now without anybody answering a question, so that a mark finds out before
    /// it takes the org's versions. A store that never asks has nothing to check.
    fn check_readable(&self, _org: &Id, _key: &PublicKey) -> std::result::Result<(), String> {
        Ok(())
    }
    /// What a node adds to "this node keeps no sequencer key" when its store can say where else the key may be.
    fn absence_hint(&self) -> String {
        String::new()
    }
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
    /// Moves `key`, a root key of `org` kept here, into the store's archive `name` without asking anyone (the caller
    /// asked already), and answers where it is kept now. Nothing signs from the archive: the key is kept for the owner
    /// to copy out or delete. A store that keeps no archive refuses and keeps the key.
    fn archive(
        &self,
        _org: &Id,
        _key: &PublicKey,
        _name: &str,
    ) -> std::result::Result<String, String> {
        Err("this store keeps no archive".into())
    }
    /// Whether signing asks for the owner's presence (a keychain). A root's node then never signs because
    /// someone else asked: it holds the change for `agency root-sign`.
    fn needs_presence(&self) -> bool {
        false
    }
    /// Whether signing with `key`, a root key of `org`, asks the owner for something that a process of the owner's OS
    /// user cannot give (a keychain's presence, a passphrase typed at the terminal). A root's node then never signs
    /// because someone else asked: it holds the change for `agency root-sign`. A store that asks for every key says it
    /// in `needs_presence`; one that asks for some says it here.
    fn asks_for(&self, _org: &Id, _key: &PublicKey) -> bool {
        self.needs_presence()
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
    /// Whether this store can ask for presence with nobody at a terminal, by a prompt the platform puts on this
    /// machine's screen (a keychain; not a passphrase). Only then may the node that serves ask.
    fn prompts_on_screen(&self) -> bool {
        false
    }
    /// Asks for presence on this machine's screen, saying `purpose`, and hands back a signer of `key` for one run.
    /// Blocks until the owner answers or the prompt's time runs out.
    fn ask(
        &self,
        _org: &Id,
        _key: &PublicKey,
        _purpose: &str,
    ) -> std::result::Result<AllowedSigner, String> {
        Err("this store puts no prompt on the screen".into())
    }
    /// Whether a key made here cannot be copied out (a keychain), so that an org must have a recovery key
    /// before its root moves here: without one, losing this machine would lose the org.
    fn needs_recovery(&self) -> bool {
        false
    }
}

/// A signer of one root key the owner has just allowed at a prompt (`RootKeys::ask`), dropped after the run.
pub type AllowedSigner = Box<dyn Fn(&[u8]) -> std::result::Result<String, String> + Send>;

/// Signs one message with a root key, within `RootKeys::with_signer`.
pub type RootSigner<'a> = dyn Fn(&[u8]) -> std::result::Result<String, String> + 'a;

#[cfg(test)]
mod tests {
    use super::*;

    /// A store that keeps no archive: it does not define `archive`, and it makes and signs nothing.
    struct NoArchive;

    impl SequencerKeys for NoArchive {
        fn create(&self, _org: &Id) -> std::result::Result<PublicKey, String> {
            Err("not made here".into())
        }
        fn holds(&self, _org: &Id, _key: &PublicKey) -> bool {
            true
        }
        fn sign(
            &self,
            _org: &Id,
            _key: &PublicKey,
            _message: &[u8],
        ) -> std::result::Result<String, String> {
            Err("not signed here".into())
        }
        fn remove(&self, _org: &Id, _key: &PublicKey) -> std::result::Result<(), String> {
            Ok(())
        }
    }

    impl RootKeys for NoArchive {
        fn create(&self, _org: &Id) -> std::result::Result<PublicKey, String> {
            Err("not made here".into())
        }
        fn holds(&self, _org: &Id, _key: &PublicKey) -> bool {
            true
        }
        fn sign(
            &self,
            _org: &Id,
            _key: &PublicKey,
            _message: &[u8],
            _purpose: &str,
        ) -> std::result::Result<String, String> {
            Err("not signed here".into())
        }
        fn forget(&self, _org: &Id, _key: &PublicKey) -> std::result::Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn a_store_that_keeps_no_archive_refuses_to_archive_a_key() {
        let org = Id::parse("acme").unwrap();
        let key = agency_proto::AccountKey::from_seed([7; 32]).public();
        let refused = Err("this store keeps no archive".to_owned());
        assert_eq!(
            SequencerKeys::archive(&NoArchive, &org, &key, "acme-1"),
            refused
        );
        assert_eq!(RootKeys::archive(&NoArchive, &org, &key, "acme-1"), refused);
    }
}
