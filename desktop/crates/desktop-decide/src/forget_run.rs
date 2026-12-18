//! The run that forgets a pair's pending key or a key that a new one replaced (P13 of #2138): what `forget_pending_key` or
//! `forget_retired_key` decides on, read from the node, and the two steps that follow it, in order. Closing a page deletes nothing; this runs on its own, off the window, and only for
//! a pair that nothing holds.
//!
//! - The pair is held for the whole run (`Holds`), so no page asks with the key between the read and the delete, and a page
//!   or an ask that holds the pair is never overtaken: the key is kept.
//! - The account's orgs come from `AccountOrgs`, a read of the node that is not the device listing. If they were built from
//!   the listing, "an org the listing misses" could never be true.
//! - The record is removed first, by a swap that succeeds only on the book that was read, and the key is deleted after, on a
//!   book read again that no longer names it.
use crate::forget::{Forgetting, Kept, forget_pending_key, forget_retired_key};
use crate::holds::Holds;
use crate::keys::{KeyBook, KeyScope};
use crate::lifetime::{BookFailure, BookStore, KeyStore};
use crate::pairing::{DeviceNode, NodeFailure};
use agency_proto::{Id, PublicKey};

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
    run(
        store,
        books,
        node,
        holds,
        |book, scope| book.find(scope).is_some(),
        forget_pending_key,
    )
}

/// The same for the key `public` of the node's pair that a new one replaced: it goes on the same evidence, under the same
/// hold, record first.
pub fn forget_unheld_retired_key<S, B, N>(
    store: &mut S,
    books: &mut B,
    node: &mut N,
    holds: &Holds,
    public: &PublicKey,
) -> Result<(), NotForgotten>
where
    S: KeyStore,
    B: BookStore,
    N: DeviceNode + AccountOrgs,
{
    run(
        store,
        books,
        node,
        holds,
        |book, scope| {
            book.retired(scope)
                .iter()
                .any(|record| record.public() == public)
        },
        |book, scope, listing, orgs| forget_retired_key(book, scope, public, listing, orgs),
    )
}

/// The steps both runs share. `is_kept` says whether the book keeps the key at all (when it does not, the node is not read),
/// and `decide` is the rule that says, on the node's evidence, whether the key may go.
fn run<S, B, N>(
    store: &mut S,
    books: &mut B,
    node: &mut N,
    holds: &Holds,
    is_kept: impl FnOnce(&KeyBook, &KeyScope) -> bool,
    decide: impl FnOnce(
        &KeyBook,
        &KeyScope,
        &crate::pairing::Listing,
        &[Id],
    ) -> Result<Forgetting, Kept>,
) -> Result<(), NotForgotten>
where
    S: KeyStore,
    B: BookStore,
    N: DeviceNode + AccountOrgs,
{
    let scope = node.scope().clone();
    let _hold = holds.claim(&scope).ok_or(NotForgotten::Held)?;
    let book = books.load().map_err(NotForgotten::Book)?;
    if !is_kept(&book, &scope) {
        return Err(NotForgotten::Kept(Kept::NothingPending));
    }
    let orgs = node.orgs().map_err(NotForgotten::Node)?;
    let listing = node.devices().map_err(NotForgotten::Node)?;
    let forgetting = decide(&book, &scope, &listing, &orgs).map_err(NotForgotten::Kept)?;
    books
        .swap(&book, forgetting.book())
        .map_err(NotForgotten::Book)?;
    let kept = books.load().map_err(NotForgotten::Book)?;
    forgetting
        .finish(store, &kept)
        .map_err(|_| NotForgotten::RecordStillKept)
}
