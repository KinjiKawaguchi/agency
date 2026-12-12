//! The run that forgets a pair's pending key (P13 of #2138): what `forget_pending_key` decides on, read from the node, and
//! the two steps that follow it, in order. Closing a page deletes nothing; this runs on its own, off the window, and only for
//! a pair that nothing holds.
//!
//! - The pair is held for the whole run (`Holds`), so no page asks with the key between the read and the delete, and a page
//!   or an ask that holds the pair is never overtaken: the key is kept.
//! - The account's orgs come from `AccountOrgs`, a read of the node that is not the device listing. If they were built from
//!   the listing, "an org the listing misses" could never be true.
//! - The record is removed first, by a swap that succeeds only on the book that was read, and the key is deleted after, on a
//!   book read again that no longer names it.
use crate::forget::{Kept, forget_pending_key};
use crate::holds::Holds;
use crate::lifetime::{BookFailure, BookStore, KeyStore};
use crate::pairing::{DeviceNode, NodeFailure};
use agency_proto::Id;

/// The orgs the account belongs to, as the node says in its own answer for the account, apart from the device listing.
pub trait AccountOrgs {
    fn orgs(&mut self) -> Result<Vec<Id>, NodeFailure>;
}

/// Why the pair's pending key was kept.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NotForgotten {
    /// A page or a run holds the pair: nothing is read and nothing is deleted.
    Held,
    /// The evidence is not complete, or it shows the key is held.
    Kept(Kept),
    /// The node did not answer, for the orgs or for the devices.
    Node(NodeFailure),
    /// The book was not read, or another writer changed it first.
    Book(BookFailure),
    /// The book that was kept still names the key.
    RecordStillKept,
}

/// Forgets the pending key of the node's pair, when nothing holds the pair and the node's evidence shows nobody holds the
/// key. Any other outcome leaves the key and the book as they were, apart from a book that was kept and a key that a crash
/// leaves behind, which nothing names.
pub fn forget_unheld_pending_key<S, B, N>(
    store: &mut S,
    books: &mut B,
    node: &mut N,
    holds: &Holds,
) -> Result<(), NotForgotten>
where
    S: KeyStore,
    B: BookStore,
    N: DeviceNode + AccountOrgs,
{
    let scope = node.scope().clone();
    let _hold = holds.claim(&scope).ok_or(NotForgotten::Held)?;
    let book = books.load().map_err(NotForgotten::Book)?;
    if book.find(&scope).is_none() {
        return Err(NotForgotten::Kept(Kept::NothingPending));
    }
    let orgs = node.orgs().map_err(NotForgotten::Node)?;
    let listing = node.devices().map_err(NotForgotten::Node)?;
    let forgetting =
        forget_pending_key(&book, &scope, &listing, &orgs).map_err(NotForgotten::Kept)?;
    books
        .swap(&book, forgetting.book())
        .map_err(NotForgotten::Book)?;
    let kept = books.load().map_err(NotForgotten::Book)?;
    forgetting
        .finish(store, &kept)
        .map_err(|_| NotForgotten::RecordStillKept)
}
