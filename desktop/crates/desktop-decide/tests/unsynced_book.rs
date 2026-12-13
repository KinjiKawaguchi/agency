//! A swap that answers `Failed` may have written the book first: the file was renamed into place and the flush of its folder
//! failed. The key the swap named is deleted only when the book read again does not name it, so a written book never names
//! a key that is gone and the next start can still sign.
mod support;

use desktop_decide::{
    BookFailure, BookStore, KeyBook, KeyRecord, KeyScope, NotReplaced, Outcome, Provider,
    SignRequest, open_device_key, replace_device_key,
};
use support::{Call, FakeStore, GOOD_FACTS, id, public, signing_key};

fn scope() -> KeyScope {
    KeyScope::new("https://node.example", id("alice"))
}

/// A book that keeps the test key `byte` for the pair, and the store that holds it.
fn kept(byte: u8) -> (KeyBook, FakeStore) {
    let reference = scope().reference();
    let store = FakeStore::new().with_key(&reference, byte, GOOD_FACTS);
    let record = KeyRecord::loaded(reference, public(&signing_key(byte)), true);
    (KeyBook::default().with_new(scope(), record).unwrap(), store)
}

/// How the swap of `Books` fails.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Swap {
    /// The new book is written, and then the swap answers `Failed`: the flush after the rename failed.
    WrittenThenFailed,
    /// The swap answers `Failed` and writes nothing.
    FailedUnwritten,
}

/// The book in memory, whose swap fails as `swap` says, and whose reads after a swap fail when `is_reread_failing`.
struct Books {
    book: KeyBook,
    swap: Swap,
    is_reread_failing: bool,
    has_swapped: bool,
}

impl Books {
    fn of(book: KeyBook, swap: Swap) -> Self {
        Self {
            book,
            swap,
            is_reread_failing: false,
            has_swapped: false,
        }
    }
}

impl BookStore for Books {
    fn load(&mut self) -> Result<KeyBook, BookFailure> {
        if self.has_swapped && self.is_reread_failing {
            return Err(BookFailure::Failed);
        }
        Ok(self.book.clone())
    }

    fn swap(&mut self, expected: &KeyBook, new: &KeyBook) -> Result<(), BookFailure> {
        self.has_swapped = true;
        if *expected != self.book {
            return Err(BookFailure::Changed);
        }
        if self.swap == Swap::WrittenThenFailed {
            self.book = new.clone();
        }
        Err(BookFailure::Failed)
    }
}

fn no_delete(store: &FakeStore) -> bool {
    !store
        .calls
        .iter()
        .any(|call| matches!(call, Call::Delete(_)))
}

/// Property: a book written before its flush failed names a key that is kept, and the next start opens it and signs.
#[test]
fn a_book_written_before_its_flush_failed_keeps_its_new_key_and_the_next_start_signs_with_it() {
    let (book, mut store) = kept(7);
    let mut books = Books::of(book, Swap::WrittenThenFailed);

    let replaced = replace_device_key(&mut store, &mut books, &scope(), &public(&signing_key(7)));

    let key = replaced.expect("the book names the new key, so it is the pair's");
    let named = books
        .book
        .find(&scope())
        .expect("the written book keeps a key");
    assert_eq!(named.reference(), scope().reference_at(1));
    assert_eq!(named.public(), key.public());
    assert!(no_delete(&store), "a key the book names is never deleted");
    drop(key);

    // The next start reads the book as it was written and opens the key it names.
    let next = books.load().unwrap();
    let mut opened = open_device_key(&mut store, &next, &scope()).expect("the named key opens");
    let request = SignRequest {
        key: opened.public().clone(),
        digest: [3; 32],
        silent: false,
    };
    assert!(matches!(opened.sign(&request), Outcome::Signed(_)));
}

/// Property: a swap that failed without writing leaves a key nothing names, and it is deleted.
#[test]
fn a_swap_that_failed_and_wrote_nothing_deletes_the_new_key() {
    let (book, mut store) = kept(7);
    let mut books = Books::of(book.clone(), Swap::FailedUnwritten);

    let replaced = replace_device_key(&mut store, &mut books, &scope(), &public(&signing_key(7)));

    assert!(matches!(replaced, Err(NotReplaced::Failed)));
    assert_eq!(books.book, book, "the book is as it was");
    assert!(
        store.calls.contains(&Call::Delete(scope().reference_at(1))),
        "the key the book does not name is deleted"
    );
    assert!(
        store.keys.contains_key(&scope().reference()),
        "the old key stays"
    );
}

/// Property: when the book cannot be read again, whether it names the new key is unknown, and the key is kept.
#[test]
fn a_swap_that_failed_with_a_book_that_cannot_be_read_again_keeps_the_new_key() {
    let (book, mut store) = kept(7);
    let mut books = Books::of(book, Swap::WrittenThenFailed);
    books.is_reread_failing = true;

    let replaced = replace_device_key(&mut store, &mut books, &scope(), &public(&signing_key(7)));

    assert!(matches!(replaced, Err(NotReplaced::Failed)));
    assert!(no_delete(&store), "a key the book may name is not deleted");
    assert!(store.keys.contains_key(&scope().reference_at(1)));

    // The next start, once the book reads again, opens the key the written book names.
    books.is_reread_failing = false;
    let next = books.load().unwrap();
    assert!(open_device_key(&mut store, &next, &scope()).is_ok());
}

/// Property: a book read again that names the new key otherwise than as the pair's key (a later writer replaced it) keeps it.
#[test]
fn a_book_read_again_that_names_the_new_key_as_replaced_keeps_it() {
    let (book, mut store) = kept(7);
    let books = Books::of(book, Swap::WrittenThenFailed);
    // Another writer replaces the new key right after the swap wrote the book, before it is read again.
    struct Later(Books);
    impl BookStore for Later {
        fn load(&mut self) -> Result<KeyBook, BookFailure> {
            let read = self.0.load()?;
            let Some(current) = read.find(&scope()).cloned() else {
                return Ok(read);
            };
            if current.reference() == scope().reference() {
                return Ok(read);
            }
            let later = KeyRecord::loaded(scope().reference_at(2), public(&signing_key(9)), true);
            Ok(read
                .replace(&scope(), current.public(), later, 2)
                .expect("the later writer replaces the new key"))
        }
        fn swap(&mut self, expected: &KeyBook, new: &KeyBook) -> Result<(), BookFailure> {
            self.0.swap(expected, new)
        }
    }
    let mut later = Later(books);

    let replaced = replace_device_key(&mut store, &mut later, &scope(), &public(&signing_key(7)));

    assert!(matches!(replaced, Err(NotReplaced::Failed)));
    assert!(
        no_delete(&store),
        "a key the book names as replaced is not deleted"
    );
}

/// Property: a book read again that has the new key's name with another public key does not make the key the pair's: the key
/// handed back is always the one the book names. The name is the book's, so the key is kept.
#[test]
fn a_book_read_again_that_has_the_name_with_another_public_key_does_not_hand_the_key_back() {
    let (book, mut store) = kept(7);
    let other = book
        .replace(
            &scope(),
            &public(&signing_key(7)),
            KeyRecord::loaded(scope().reference_at(1), public(&signing_key(9)), true),
            1,
        )
        .unwrap();
    // The swap fails, and the book read again names the new key's name with the public key of another.
    struct Other {
        book: KeyBook,
        other: KeyBook,
    }
    impl BookStore for Other {
        fn load(&mut self) -> Result<KeyBook, BookFailure> {
            Ok(self.book.clone())
        }
        fn swap(&mut self, _: &KeyBook, _: &KeyBook) -> Result<(), BookFailure> {
            self.book = self.other.clone();
            Err(BookFailure::Failed)
        }
    }
    let mut books = Other { book, other };

    let replaced = replace_device_key(&mut store, &mut books, &scope(), &public(&signing_key(7)));

    assert!(matches!(replaced, Err(NotReplaced::Failed)));
    assert!(no_delete(&store), "a name the book keeps is not deleted");
}
