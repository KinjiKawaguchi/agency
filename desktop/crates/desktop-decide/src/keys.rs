//! The device keys the app has made, and for which home node and account each one is.
//!
//! A key belongs to one pair of a checked home node and an account: its reference is found only under exactly that
//! pair, never under another and never as a stand-in for a missing one. What is kept is the provider's reference to
//! the key and its public key. The record has no place for a private scalar or an authorization secret, so none can be
//! kept with it.
use agency_proto::{Id, PublicKey};
use std::collections::BTreeMap;

/// Where a key is used: the home node as the app checked it, and the account on it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct KeyScope {
    node: String,
    account: Id,
}

impl KeyScope {
    pub fn new(node: impl Into<String>, account: Id) -> Self {
        Self {
            node: node.into(),
            account,
        }
    }
}

/// What is kept of one key: the provider's reference to it, and its public key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyRecord {
    reference: String,
    public: PublicKey,
}

impl KeyRecord {
    pub fn new(reference: impl Into<String>, public: PublicKey) -> Self {
        Self {
            reference: reference.into(),
            public,
        }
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
}

impl KeyBook {
    /// The book with `record` for `scope`; a record that was there for the same pair is replaced.
    pub fn with(&self, scope: KeyScope, record: KeyRecord) -> Self {
        let mut records = self.records.clone();
        records.insert(scope, record);
        Self { records }
    }

    /// The book without the key of `scope`.
    pub fn without(&self, scope: &KeyScope) -> Self {
        let mut records = self.records.clone();
        records.remove(scope);
        Self { records }
    }

    /// The key of exactly this node and account; none when there is none, whatever other keys there are.
    pub fn find(&self, scope: &KeyScope) -> Option<&KeyRecord> {
        self.records.get(scope)
    }
}
