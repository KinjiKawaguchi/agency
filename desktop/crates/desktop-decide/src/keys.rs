//! The device keys the app has made, and for which home node and account each one is.
//!
//! A key belongs to one pair of a checked home node and an account: its reference is found only under exactly that
//! pair, never under another and never as a stand-in for a missing one, and a pair that has a key is never given
//! another by the book. What is kept is the provider's reference to the key, its public key, and the fact that it was
//! generated in the provider. The record has no place for a private scalar or an authorization secret, so none can be
//! kept with it.
use agency_proto::{Id, PublicKey};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// What every device key's reference starts with.
const REFERENCE_PREFIX: &str = "agency-desktop-";

/// Whether `name` is of the form a device key's reference has. The provider compares names without regard to case, so
/// this does not either: a name that differs from a reference only in case, or by a letter that lowercases into one of
/// its letters, is of the form too. Whatever may overwrite a key under a name it is given asks this first.
pub fn is_device_reference(name: &str) -> bool {
    name.to_lowercase().starts_with(REFERENCE_PREFIX)
}

/// Where a key is used: the home node as the app checked it, and the account on it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct KeyScope {
    node: String,
    account: Id,
}

/// The account of a sign-in is not an identifier of the protocol, so no key is kept for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAnAccountId;

impl KeyScope {
    pub fn new(node: impl Into<String>, account: Id) -> Self {
        Self {
            node: node.into(),
            account,
        }
    }

    /// The pair a sign-in was made for, from the origin and the account its token is kept under: the one way a sign-in
    /// names a scope, so that a node, a key and a signer are never given a pair two ways.
    pub fn of_sign_in(origin: &str, account: &str) -> Result<Self, NotAnAccountId> {
        let account = Id::parse(account).map_err(|_| NotAnAccountId)?;
        Ok(Self::new(origin, account))
    }

    pub fn account(&self) -> &Id {
        &self.account
    }

    /// The name the provider keeps this pair's key under. It is made from the whole pair, each part with its length, so
    /// that two pairs never share a name and the key of one is never opened for the other.
    pub fn reference(&self) -> String {
        self.reference_at(0)
    }

    /// The name of the key of generation `generation`: the first is `reference`, and each key that replaced a removed one
    /// has a name of its own, so that the provider, which never overwrites, can hold the old key beside the new one until
    /// the old one is forgotten.
    pub fn reference_at(&self, generation: u32) -> String {
        let mut hasher = Sha256::new();
        for part in [self.node.as_bytes(), self.account.as_str().as_bytes()] {
            hasher.update((part.len() as u64).to_be_bytes());
            hasher.update(part);
        }
        if generation > 0 {
            hasher.update(b"generation");
            hasher.update(generation.to_be_bytes());
        }
        let digest = hasher.finalize();
        let hex: String = digest[..16]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        format!("{REFERENCE_PREFIX}{hex}")
    }
}

/// What is kept of one key: the provider's reference to it, its public key, and whether the app generated it in the
/// provider. The fact is written when the key is made and read at every open: the provider cannot say it of a key it
/// holds, and a key without it is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyRecord {
    reference: String,
    public: PublicKey,
    is_generated_in_provider: bool,
}

impl KeyRecord {
    /// The record of a key the app has just made in the provider: the one place the fact is set from the creation, and
    /// only `make_device_key` calls it.
    pub(crate) fn created(reference: impl Into<String>, public: PublicKey) -> Self {
        Self::loaded(reference, public, true)
    }

    /// A record read back from storage, with the fact as the file holds it. The file is where that fact is trusted
    /// from, so the storage loader is the one caller; `tests/record_makers.rs` lists the call sites.
    pub fn loaded(
        reference: impl Into<String>,
        public: PublicKey,
        is_generated_in_provider: bool,
    ) -> Self {
        Self {
            reference: reference.into(),
            public,
            is_generated_in_provider,
        }
    }

    pub fn is_generated_in_provider(&self) -> bool {
        self.is_generated_in_provider
    }

    pub fn reference(&self) -> &str {
        &self.reference
    }

    pub fn public(&self) -> &PublicKey {
        &self.public
    }
}

/// The keys of every pair the app has made one for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyBook {
    records: BTreeMap<KeyScope, KeyRecord>,
    /// The keys that a new one replaced for a pair, oldest first: kept until the node's evidence says nobody holds them
    /// (`forget_retired_key`), never signed with.
    retired: BTreeMap<KeyScope, Vec<KeyRecord>>,
    /// The highest generation a key of the pair was named with. It only grows: a retired key that is forgotten does not
    /// lower it, so the name of a later key never falls on the name of one that was.
    generations: BTreeMap<KeyScope, u32>,
}

/// The pair has no key kept, the key kept is not the one that was to be replaced, or the generation is not a new one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotTheKeyKept;

/// The pair already has a key: the book never replaces it. It is taken out (`without`) first, which the person decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlreadyKept;

impl KeyBook {
    /// The book with `record` for `scope`, or `AlreadyKept` when the pair has a key.
    pub fn with_new(&self, scope: KeyScope, record: KeyRecord) -> Result<Self, AlreadyKept> {
        if self.records.contains_key(&scope) {
            return Err(AlreadyKept);
        }
        let mut records = self.records.clone();
        records.insert(scope, record);
        Ok(Self {
            records,
            retired: self.retired.clone(),
            generations: self.generations.clone(),
        })
    }

    /// The book without the key of `scope`.
    pub fn without(&self, scope: &KeyScope) -> Self {
        let mut records = self.records.clone();
        records.remove(scope);
        Self {
            records,
            retired: self.retired.clone(),
            generations: self.generations.clone(),
        }
    }

    /// The key of exactly this node and account; none when there is none, whatever other keys there are.
    pub fn find(&self, scope: &KeyScope) -> Option<&KeyRecord> {
        self.records.get(scope)
    }

    /// The highest generation a key of the pair was named with (0 for the first key). It never goes down, so a key's name
    /// is never used twice, and a key that was forgotten does not free its name.
    pub fn generation(&self, scope: &KeyScope) -> u32 {
        self.generations.get(scope).copied().unwrap_or(0)
    }

    /// The keys that replaced ones are kept for the pair, oldest first.
    pub fn retired(&self, scope: &KeyScope) -> &[KeyRecord] {
        self.retired.get(scope).map_or(&[], Vec::as_slice)
    }

    /// The book with `new` as the pair's key, named with `generation`, and the key it was, which must be the one with public
    /// key `replaced`, kept as retired. The generation must be one the pair has not used. The one place a pair's key changes:
    /// the book never gives a pair a second current key.
    pub fn replace(
        &self,
        scope: &KeyScope,
        replaced: &PublicKey,
        new: KeyRecord,
        generation: u32,
    ) -> Result<Self, NotTheKeyKept> {
        let current = self.find(scope).ok_or(NotTheKeyKept)?;
        if current.public() != replaced || generation <= self.generation(scope) {
            return Err(NotTheKeyKept);
        }
        let mut records = self.records.clone();
        let mut retired = self.retired.clone();
        retired
            .entry(scope.clone())
            .or_default()
            .push(current.clone());
        records.insert(scope.clone(), new);
        let mut generations = self.generations.clone();
        generations.insert(scope.clone(), generation);
        Ok(Self {
            records,
            retired,
            generations,
        })
    }

    /// The book without the retired key with public key `public` of `scope`.
    pub fn without_retired(&self, scope: &KeyScope, public: &PublicKey) -> Self {
        let mut retired = self.retired.clone();
        if let Some(kept) = retired.get_mut(scope) {
            kept.retain(|record| record.public() != public);
        }
        Self {
            records: self.records.clone(),
            retired,
            generations: self.generations.clone(),
        }
    }
}
