use crate::keys::KeyScope;
use crate::lifetime::{
    BookFailure, BookStore, DeviceKey, KeyStore, Naming, Unavailable, make_device_key,
    name_made_key, open_device_key,
};
use crate::machine::{QualificationRecords, is_machine_qualified};

/// Why the pair's key was not opened or made for the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotStarted {
    /// The machine has no record of a qualification that passed: no key was opened or made, and the book was not read.
    MachineNotQualified,
    /// The book could not be read. It is never taken for an empty book: an empty one would make a second key for a pair that has one.
    BookUnread,
    /// Another writer changed the book first, and the key made here was deleted before it was ever named.
    BookChanged,
    /// The book could not be written, and the book read again does not name the key made here: it was deleted before it was ever named.
    BookNotWritten,
    /// The book could not be written, and whether it names the key made here is not known (it could not be read again, or names the key otherwise): the key is kept.
    BookNotConfirmed,
    /// The key kept is not usable, or none could be made (the first reason).
    Key(Unavailable),
}

/// The key of `scope` for the page: the one the book keeps, opened, and a new one only when the book keeps none. A key kept that is gone, changed or
/// refused is never replaced here (`replace_device_key` does that, on the node's word).
/// - The machine's qualification record is read first (`is_machine_qualified`): without one that holds here, no key is opened or made, however good
///   the facts of a key would be. Every key the app signs with comes from here, or replaces one that did in the same run of the app.
/// - The book is read whole, and a book that cannot be read is no book (`BookUnread`).
/// - A key made here is named by a swap that succeeds only when the book is still the one that was read, so two windows that start at once keep one
///   key, and the key of the other is deleted before it is ever named. It was sent nowhere, so deleting it loses nothing.
/// - A swap that failed may have written the book: the book is read again (`name_made_key`), and a key it names is never deleted.
pub fn start_device_key<S: KeyStore, B: BookStore>(
    store: &mut S,
    books: &mut B,
    records: &mut dyn QualificationRecords,
    scope: &KeyScope,
) -> Result<DeviceKey<S::Key>, NotStarted> {
    if !is_machine_qualified(store, records) {
        return Err(NotStarted::MachineNotQualified);
    }
    let book = books.load().map_err(|_| NotStarted::BookUnread)?;
    if book.find(scope).is_some() {
        return open_device_key(store, &book, scope).map_err(NotStarted::Key);
    }
    let (kept, key) = make_device_key(store, &book, scope).map_err(NotStarted::Key)?;
    // Both the book and the kept record are of this scope: `make_device_key` records the key it made under its name.
    let Some(made) = kept.find(scope).map(|record| record.reference().to_owned()) else {
        drop(key);
        return Err(NotStarted::Key(Unavailable::Failed));
    };
    let naming = name_made_key(books, (&book, &kept), scope, (&made, key.public()));
    if let Naming::NotNamed {
        failure,
        is_unnamed,
    } = naming
    {
        drop(key);
        if is_unnamed {
            store.delete(&made);
        }
        return Err(match failure {
            BookFailure::Changed => NotStarted::BookChanged,
            BookFailure::Failed if is_unnamed => NotStarted::BookNotWritten,
            BookFailure::Failed => NotStarted::BookNotConfirmed,
        });
    }
    Ok(key)
}
