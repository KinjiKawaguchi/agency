//! The key that a new one replaced, while an org still lists it and not the new one: the app goes on signing with it there
//! until the new key takes its place (`Awaited::Replacing`), also after the app was closed and opened again.
use crate::keys::KeyScope;
use crate::lifetime::{BookStore, DeviceKey, KeyStore, open_kept};
use crate::pairing::Listing;
use agency_proto::PublicKey;

/// The replaced key of `scope` that the app signs with while the pair's key waits to be added, opened: of the ones that some
/// org of `listing` lists without listing the pair's key, the one that the most orgs list, the newest among equals. None when
/// there is none, or when none of them opens; none is made and the book is not written.
pub fn open_old_key<S: KeyStore, B: BookStore>(
    store: &mut S,
    books: &mut B,
    scope: &KeyScope,
    listing: &Listing,
) -> Option<DeviceKey<S::Key>> {
    let book = books.load().ok()?;
    let current = book.find(scope)?.public();
    let mut old: Vec<_> = book
        .retired(scope)
        .iter()
        .rev()
        .filter(|record| is_listed_without(listing, record.public(), current))
        .collect();
    // The sort keeps the order of equals, which is the newest first.
    old.sort_by_key(|record| {
        std::cmp::Reverse(listing.orgs_with(&record.public().device_id()).len())
    });
    old.into_iter()
        .find_map(|record| open_kept(store, record, scope).ok())
}

/// Whether an org of `listing` lists `old` and not `current`.
fn is_listed_without(listing: &Listing, old: &PublicKey, current: &PublicKey) -> bool {
    listing
        .orgs
        .iter()
        .any(|org| org.keys.contains(old) && !org.keys.contains(current))
}
