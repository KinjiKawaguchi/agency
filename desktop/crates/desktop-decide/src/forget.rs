//! Forgetting the key an app made for a pair and never got added (P13 of #2138): a window that closes before the app is
//! added leaves the key as the pair's pending key, reused at the next open, and it is deleted only on the node's evidence
//! that nobody holds it. A key the node might still list, or hold a request for, is never deleted: a key that is lost cannot
//! be added again, and a key that is kept costs nothing.
//!
//! The evidence is a read of the account's devices that is complete: every org the account belongs to is in the listing, the
//! node said which requests it holds open, no device of any org has this public key, and no open request names it. An
//! unreadable list, an org the listing misses, a node that does not say its requests, and an account of no org never delete.
//!
//! "No open request" is only what this node knows. A join that is held at the root on another node may not be visible here.
//! That is safe: a deleted pending key that is added later is a device no one holds, which the owner removes. The rule is not
//! to be widened to make up for what the node cannot say.
//!
//! The record goes first and the key second. A crash between the two leaves a key that nothing names, never a record that
//! names a key that is gone: `Forgetting::finish` deletes the key only when the book the caller says it kept has no record
//! of the pair.
use crate::keys::{KeyBook, KeyScope};
use crate::lifetime::KeyStore;
use crate::pairing::Listing;
use agency_proto::{Id, PublicKey};

/// Why a pending key is kept.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Kept {
    /// No key is kept for the pair.
    NothingPending,
    /// The account's orgs are not known, so the listing cannot be said to hold them all.
    NoOrgsKnown,
    /// An org of the account is not in the listing: it was not read.
    OrgNotRead(Id),
    /// The node did not say which requests it holds open.
    RequestsNotSaid,
    /// A device of an org of the account has this public key.
    Listed,
    /// An open request of the account names this public key.
    Requested,
}

/// Which of the pair's keys is forgotten: the one that is current, or one that a new key replaced.
#[derive(Debug)]
enum Which {
    Current,
    Retired(PublicKey),
}

/// A key to forget: the book without its record, which the caller keeps first, and the key's reference, deleted after.
#[derive(Debug)]
pub struct Forgetting {
    scope: KeyScope,
    which: Which,
    reference: String,
    book: KeyBook,
}

/// The book the caller says it kept still names the pair's key.
#[derive(Debug, Eq, PartialEq)]
pub struct RecordStillKept;

/// Whether the pair's pending key can be forgotten, from `listing` (the whole answer for the account) and `orgs` (the orgs
/// the account belongs to, as the node says). The book it gives is to be kept before the key is deleted.
pub fn forget_pending_key(
    book: &KeyBook,
    scope: &KeyScope,
    listing: &Listing,
    orgs: &[Id],
) -> Result<Forgetting, Kept> {
    let record = book.find(scope).ok_or(Kept::NothingPending)?;
    evidence(record.public(), listing, orgs)?;
    Ok(Forgetting {
        scope: scope.clone(),
        which: Which::Current,
        reference: record.reference().to_owned(),
        book: book.without(scope),
    })
}

/// The same for a key that a new one replaced (`replace_device_key`): it goes only on the same evidence, that the node
/// lists no device and holds no request with its public key in a complete read of the account.
pub fn forget_retired_key(
    book: &KeyBook,
    scope: &KeyScope,
    public: &PublicKey,
    listing: &Listing,
    orgs: &[Id],
) -> Result<Forgetting, Kept> {
    let record = book
        .retired(scope)
        .iter()
        .find(|record| record.public() == public)
        .ok_or(Kept::NothingPending)?;
    evidence(record.public(), listing, orgs)?;
    Ok(Forgetting {
        scope: scope.clone(),
        which: Which::Retired(public.clone()),
        reference: record.reference().to_owned(),
        book: book.without_retired(scope, public),
    })
}

/// The node's evidence that nobody holds `public`, or why there is none.
fn evidence(public: &PublicKey, listing: &Listing, orgs: &[Id]) -> Result<(), Kept> {
    if orgs.is_empty() {
        return Err(Kept::NoOrgsKnown);
    }
    if let Some(missing) = orgs
        .iter()
        .find(|org| !listing.orgs.iter().any(|listed| &listed.org == *org))
    {
        return Err(Kept::OrgNotRead(missing.clone()));
    }
    let requests = listing.requests.as_ref().ok_or(Kept::RequestsNotSaid)?;
    if listing.orgs.iter().any(|org| org.keys.contains(public)) {
        return Err(Kept::Listed);
    }
    if requests.contains(public) {
        return Err(Kept::Requested);
    }
    Ok(())
}

impl Forgetting {
    /// The book without the pair's record: kept first.
    pub fn book(&self) -> &KeyBook {
        &self.book
    }

    /// Deletes the key, once `kept` is the book as it was kept and no longer names it: not as the pair's key, or not among
    /// the keys that were replaced.
    pub fn finish<S: KeyStore>(self, store: &mut S, kept: &KeyBook) -> Result<(), RecordStillKept> {
        let is_named = match &self.which {
            Which::Current => kept.find(&self.scope).is_some(),
            Which::Retired(public) => kept
                .retired(&self.scope)
                .iter()
                .any(|record| record.public() == public),
        };
        if is_named {
            return Err(RecordStillKept);
        }
        store.delete(&self.reference);
        Ok(())
    }
}
