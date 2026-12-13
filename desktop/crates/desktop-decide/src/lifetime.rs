//! The life of the app's device key: it is opened from what is kept, made only where nothing is kept, and never
//! replaced by the app (`docs/desktop-signing.md`, "Signing and key lifetime"; P11 of #2138).
//!
//! The platform is the `KeyStore` port. `open_device_key` finds the record of exactly one home node and account, opens
//! the key under its reference, and refuses it when its public key is not the one kept, when its facts are refused by
//! `qualify`, or when the record does not say the app generated it in the provider. A key that is gone is reported as
//! gone: nothing is made in its place, since a new key is a new device that the person pairs. `make_device_key` makes a
//! key only for a pair with none kept and under a name the provider has no key of, and deletes one that is refused.
//!
//! `DeviceKey` is the one value a key can be signed with, and `qualify` is the only way to one.
use crate::keys::{KeyBook, KeyRecord, KeyScope};
use crate::provider::{Outcome, Provider, RawKey, SignRequest};
use crate::qualify::{KeyPolicy, ProviderKind, Qualified, Refusal, qualify};
use crate::request::Signer;
use agency_proto::PublicKey;

/// What a provider reports of a key it holds, from the key. It does not say whether the app generated the key in the
/// provider: that is recorded when the key is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProviderFacts {
    pub provider: ProviderKind,
    pub is_exportable: bool,
    pub is_archivable: bool,
    pub asks_presence_each_use: bool,
}

/// A key the provider holds: what signs, its public key and what the provider reports of it.
pub struct HeldKey<K> {
    pub key: K,
    pub public: PublicKey,
    pub facts: ProviderFacts,
}

/// Why the platform did not open or make a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreFailure {
    /// There is no key under that name.
    Missing,
    /// There is one already, and the provider did not overwrite it.
    Exists,
    /// Any other error of the provider.
    Failed,
}

/// The platform's keys: the Windows adapter, or a fake in tests.
pub trait KeyStore {
    type Key: RawKey;
    /// Opens the key under `reference`. Never makes one.
    fn open(&mut self, reference: &str) -> Result<HeldKey<Self::Key>, StoreFailure>;
    /// Makes a key under `reference`. Never overwrites: a name that has a key answers `Exists`.
    fn create(&mut self, reference: &str) -> Result<HeldKey<Self::Key>, StoreFailure>;
    /// Deletes the key under `reference`: one the app made and refused, or a pending one it forgets (`forget_pending_key`).
    fn delete(&mut self, reference: &str);
}

/// Why there is no key to sign with, or none was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unavailable {
    /// Nothing is kept for this node and account.
    NothingKept,
    /// What is kept names a key the provider no longer has.
    Gone,
    /// The key under the kept name has another public key than the one kept.
    Changed,
    /// The key's facts or the record are refused (the first reason).
    Refused(Refusal),
    /// A key is kept for this node and account, so none is made.
    AlreadyKept,
    /// The provider has a key under the name this pair's key would get, and it is not overwritten.
    NameTaken,
    /// Any other error of the provider.
    Failed,
}

/// A key the app may sign with: its public key, the provider that holds the private one, and the pair of home node and
/// account it was opened or made for. Only `qualify` makes one, from `open_device_key` and `make_device_key`.
pub struct DeviceKey<K> {
    key: K,
    public: PublicKey,
    qualified: Qualified,
    scope: KeyScope,
}

/// The key is not for the sign-in a signer was asked for: another home node, another account, or an account that is no
/// identifier of the protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotForThisSignIn;

impl<K> DeviceKey<K> {
    /// The pair of home node and account the key is for.
    pub fn scope(&self) -> &KeyScope {
        &self.scope
    }

    /// The device this key signs as, for the sign-in whose token is kept under `origin` and `account`, and only for
    /// that one: the account is the key's own, the device and the key are the ones the key names, and none of them is
    /// given by the caller. A key of another pair, or an account that is no identifier, is no signer.
    pub fn signer_for_sign_in(
        &self,
        origin: &str,
        account: &str,
    ) -> Result<Signer, NotForThisSignIn> {
        let named = KeyScope::of_sign_in(origin, account).map_err(|_| NotForThisSignIn)?;
        if named != self.scope {
            return Err(NotForThisSignIn);
        }
        Ok(Signer {
            account: self.scope.account().clone(),
            device: self.public.device_id(),
            key: self.public.clone(),
        })
    }

    pub fn public(&self) -> &PublicKey {
        &self.public
    }

    /// The proof that the key was accepted: its custody request is a method of it.
    pub fn qualified(&self) -> Qualified {
        self.qualified
    }
}

impl<K: RawKey> Provider for DeviceKey<K> {
    fn sign(&mut self, request: &SignRequest) -> Outcome {
        self.key.sign_raw(request)
    }
}

fn policy_of(facts: &ProviderFacts, is_generated_in_provider: bool) -> KeyPolicy {
    KeyPolicy {
        provider: facts.provider,
        is_generated_in_provider,
        is_exportable: facts.is_exportable,
        is_archivable: facts.is_archivable,
        asks_presence_each_use: facts.asks_presence_each_use,
    }
}

/// The kept key of `scope`, opened. A key that is gone, changed or refused is not replaced and signs nothing.
pub fn open_device_key<S: KeyStore>(
    store: &mut S,
    book: &KeyBook,
    scope: &KeyScope,
) -> Result<DeviceKey<S::Key>, Unavailable> {
    let record = book.find(scope).ok_or(Unavailable::NothingKept)?;
    let held = store
        .open(record.reference())
        .map_err(|failure| match failure {
            StoreFailure::Missing => Unavailable::Gone,
            StoreFailure::Exists | StoreFailure::Failed => Unavailable::Failed,
        })?;
    if held.public != *record.public() {
        return Err(Unavailable::Changed);
    }
    let policy = policy_of(&held.facts, record.is_generated_in_provider());
    let qualified = qualify(&policy).map_err(Unavailable::Refused)?;
    Ok(DeviceKey {
        key: held.key,
        public: held.public,
        qualified,
        scope: scope.clone(),
    })
}

/// The record of a key the app made now: the one place a record that says the app generated the key in the provider is built,
/// for the first key and for a replacement alike.
fn new_record(reference: &str, public: &PublicKey, generation: u32) -> KeyRecord {
    KeyRecord::created(reference, public.clone(), generation)
}

/// No key could be made under any name tried.
enum NoName {
    /// The provider holds a key under every name tried.
    Taken,
    /// Any other error of the provider.
    Failed,
}

/// A key made under the first free name of `scope` from generation `first` on: a name the provider already holds, and the
/// book does not, is a key this run did not make or one a stopped run left, so it is left as it is and the next name is
/// tried, and no such key blocks a new key for good.
fn create_under_a_free_name<S: KeyStore>(
    store: &mut S,
    scope: &KeyScope,
    first: u32,
) -> Result<(HeldKey<S::Key>, String, u32), NoName> {
    for generation in first..first.saturating_add(MOST_NAMES_TRIED) {
        let name = scope.reference_at(generation);
        match store.create(&name) {
            Ok(held) => return Ok((held, name, generation)),
            Err(StoreFailure::Exists) => {}
            Err(StoreFailure::Missing | StoreFailure::Failed) => return Err(NoName::Failed),
        }
    }
    Err(NoName::Taken)
}

/// A new key for `scope`, which has none kept, and the book that keeps it. The record says the app generated the key
/// in the provider. A key whose facts are refused is deleted and not kept.
pub fn make_device_key<S: KeyStore>(
    store: &mut S,
    book: &KeyBook,
    scope: &KeyScope,
) -> Result<(KeyBook, DeviceKey<S::Key>), Unavailable> {
    if book.find(scope).is_some() {
        return Err(Unavailable::AlreadyKept);
    }
    // The first key of a pair is named `reference`, and a name the provider holds is never overwritten. A pair that has named a
    // key beyond the first (it was replaced, and the keys were forgotten since) names the next one above its highest, as a
    // replacement does, so that the book it makes is one the file gives back and a name never meets a key that is kept.
    let mark = book.generation(scope);
    let (held, reference, generation) = if mark == 0 {
        let reference = scope.reference();
        let held = store.create(&reference).map_err(|failure| match failure {
            StoreFailure::Exists => Unavailable::NameTaken,
            StoreFailure::Missing | StoreFailure::Failed => Unavailable::Failed,
        })?;
        (held, reference, 0)
    } else {
        create_under_a_free_name(store, scope, mark + 1).map_err(|failure| match failure {
            NoName::Taken => Unavailable::NameTaken,
            NoName::Failed => Unavailable::Failed,
        })?
    };
    let qualified = match qualify(&policy_of(&held.facts, true)) {
        Ok(qualified) => qualified,
        Err(refusal) => {
            // The key is closed before it is deleted, so that the provider has no open handle to it.
            drop(held);
            store.delete(&reference);
            return Err(Unavailable::Refused(refusal));
        }
    };
    let record = new_record(&reference, &held.public, generation);
    let Ok(kept) = book.with_new(scope.clone(), record) else {
        store.delete(&reference);
        return Err(Unavailable::AlreadyKept);
    };
    Ok((
        kept,
        DeviceKey {
            key: held.key,
            public: held.public,
            qualified,
            scope: scope.clone(),
        },
    ))
}

/// Where the app's key book is kept: read whole, and written only when it is still what the writer read, so that two
/// writers never both win (a file written to a temporary name and renamed under a lock, as the app makes it).
pub trait BookStore {
    fn load(&mut self) -> Result<KeyBook, BookFailure>;
    /// Replaces the book with `new` when it is still `expected`; any other book answers `Changed`.
    fn swap(&mut self, expected: &KeyBook, new: &KeyBook) -> Result<(), BookFailure>;
}

/// Why the book was not read or not written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookFailure {
    /// The book is not what the writer read: another writer was first.
    Changed,
    /// Any other error of the store.
    Failed,
}

/// Deletes the key `reference` that was made for a swap that did not take.
/// - After `Changed` another writer's book is in place, and it cannot name a key made just now: the key goes.
/// - After `Failed` the book may still have been written (the file was replaced and a later step of the store failed), so the book is read again and
///   the key goes only when that book does not name it. A book that cannot be read again leaves the key: a key nothing names costs a name, a key
///   a book names that is gone locks the pair out of its own key.
pub(crate) fn delete_made_key<S: KeyStore, B: BookStore>(
    store: &mut S,
    books: &mut B,
    scope: &KeyScope,
    reference: &str,
    failure: BookFailure,
) {
    if failure == BookFailure::Failed {
        match books.load() {
            Ok(book) if !names(&book, scope, reference) => {}
            _ => return,
        }
    }
    store.delete(reference);
}

/// Whether `book` names `reference` as the pair's key.
fn names(book: &KeyBook, scope: &KeyScope, reference: &str) -> bool {
    book.find(scope)
        .is_some_and(|record| record.reference() == reference)
}

/// Why the pair's key was not replaced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotReplaced {
    /// No key is kept for the pair.
    NothingKept,
    /// The key kept is not the one the node said was removed.
    NotTheRemovedKey,
    /// The new key's facts are refused (the first reason).
    Refused(Refusal),
    /// The provider holds a key under every name tried, and none is overwritten.
    NameTaken,
    /// Another writer changed the book first: one new key is made, and it is theirs.
    Changed,
    /// Any other error of the provider or the book.
    Failed,
}

/// How many names after the book's own a replacement tries before it gives up: a key the provider holds under each is left as it is.
const MOST_NAMES_TRIED: u32 = 16;

/// A new key for `scope`, which the node removed the old one of (`removed` is the public key it said was removed), and
/// the book that keeps it. It happens only here, and only for a pair whose kept key is `removed`:
/// - the new key is made under a name of its own (the generation after the highest the pair has used, which never goes down;
///   a key the provider holds under a name the book does not, which a stopped run left, is not touched and the next name
///   is tried) and qualified as any key is. A qualified key is held in hardware
///   (`qualify` refuses any other and `requested_custody` says no other), so the new key is never held lower than the
///   old one, which was qualified the same way: there is no comparison of custody to get wrong;
/// - the book names it only by a swap that succeeds when the book is still the one that was read, so two windows that ask
///   at once make one new key and the other's is deleted before it is ever named;
/// - the old key is not deleted: the book keeps it as retired, and it goes only on the node's evidence
///   (`forget_retired_key`), as any key the app made and the node might still list.
pub fn replace_device_key<S: KeyStore, B: BookStore>(
    store: &mut S,
    books: &mut B,
    scope: &KeyScope,
    removed: &PublicKey,
) -> Result<DeviceKey<S::Key>, NotReplaced> {
    let book = books.load().map_err(|_| NotReplaced::Failed)?;
    let current = book.find(scope).ok_or(NotReplaced::NothingKept)?;
    if current.public() != removed {
        return Err(NotReplaced::NotTheRemovedKey);
    }
    let first = book.generation(scope) + 1;
    let (held, reference, generation) =
        create_under_a_free_name(store, scope, first).map_err(|failure| match failure {
            NoName::Taken => NotReplaced::NameTaken,
            NoName::Failed => NotReplaced::Failed,
        })?;
    let qualified = match qualify(&policy_of(&held.facts, true)) {
        Ok(qualified) => qualified,
        Err(refusal) => {
            drop(held);
            store.delete(&reference);
            return Err(NotReplaced::Refused(refusal));
        }
    };
    let record = new_record(&reference, &held.public, generation);
    let kept = match book.replace(scope, removed, record, generation) {
        Ok(kept) => kept,
        Err(_) => {
            drop(held);
            store.delete(&reference);
            return Err(NotReplaced::NotTheRemovedKey);
        }
    };
    if let Err(failure) = books.swap(&book, &kept) {
        drop(held);
        delete_made_key(store, books, scope, &reference, failure);
        return Err(match failure {
            BookFailure::Changed => NotReplaced::Changed,
            BookFailure::Failed => NotReplaced::Failed,
        });
    }
    Ok(DeviceKey {
        scope: scope.clone(),
        qualified,
        public: held.public,
        key: held.key,
    })
}
