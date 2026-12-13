use crate::keys::KeyScope;
use crate::lifetime::{
    BookFailure, BookStore, DeviceKey, KeyStore, Unavailable, delete_made_key, make_device_key,
    open_device_key,
};

/// Why the pair's key was not opened or made for the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotStarted {
    /// The book could not be read. It is never taken for an empty book: an empty one would make a second key for a pair that has one.
    BookUnread,
    /// Another writer changed the book first, and the key made here was deleted before it was ever named.
    BookChanged,
    /// The book could not be written. The key made here was deleted before it was ever named, unless the book, read again, names it.
    BookNotWritten,
    /// The key kept is not usable, or none could be made (the first reason).
    Key(Unavailable),
}

/// The key of `scope` for the page: the one the book keeps, opened, and a new one only when the book keeps none. A key kept that is gone, changed or
/// refused is never replaced here (`replace_device_key` does that, on the node's word).
/// - The book is read whole, and a book that cannot be read is no book (`BookUnread`).
/// - A key made here is named by a swap that succeeds only when the book is still the one that was read, so two windows that start at once keep one
///   key, and the key of the other is deleted before it is ever named. It was sent nowhere, so deleting it loses nothing.
/// - A swap that failed may still have written the book: the key made is then deleted only when the book read again does not name it.
pub fn start_device_key<S: KeyStore, B: BookStore>(
    store: &mut S,
    books: &mut B,
    scope: &KeyScope,
) -> Result<DeviceKey<S::Key>, NotStarted> {
    let book = books.load().map_err(|_| NotStarted::BookUnread)?;
    if book.find(scope).is_some() {
        return open_device_key(store, &book, scope).map_err(NotStarted::Key);
    }
    let (kept, key) = make_device_key(store, &book, scope).map_err(NotStarted::Key)?;
    if let Err(failure) = books.swap(&book, &kept) {
        // Both the book and the kept record are of this scope: a made key has a record under this name.
        let made = kept.find(scope).map(|record| record.reference().to_owned());
        drop(key);
        if let Some(reference) = made {
            delete_made_key(store, books, scope, &reference, failure);
        }
        return Err(match failure {
            BookFailure::Changed => NotStarted::BookChanged,
            BookFailure::Failed => NotStarted::BookNotWritten,
        });
    }
    Ok(key)
}
