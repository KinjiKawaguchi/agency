//! P13 and P14 of #2138, the start of the pair's page: the key the book keeps is opened, a key is made only for a pair that keeps none, and it is named
//! by a swap on the book that was read; a book that cannot be read is never an empty one.
mod support;

use desktop_decide::{
    BookFailure, BookStore, DeviceKey, KeyBook, KeyRecord, KeyScope, NotStarted, ProviderFacts,
    Unavailable, machine_reference,
};
use support::{
    Call, FakeStore, GOOD_FACTS, MACHINE_KEY, RecordingProvider, Records, id, passed_record,
    public, signing_key,
};

fn scope() -> KeyScope {
    KeyScope::new("https://node.example", id("alice"))
}

fn other() -> KeyScope {
    KeyScope::new("https://node.example", id("bob"))
}

/// A book that keeps the test key `byte` for `scope`, and the store that holds it.
fn kept(scope: &KeyScope, byte: u8) -> (KeyBook, FakeStore) {
    let reference = scope.reference();
    let store = FakeStore::new().with_key(&reference, byte, GOOD_FACTS);
    let record = KeyRecord::loaded(reference, public(&signing_key(byte)), true);
    (
        KeyBook::default().with_new(scope.clone(), record).unwrap(),
        store,
    )
}

/// The book in memory, written only when it is still what the writer read. A `rival` is another writer that wins the moment after the book is read.
struct Books {
    book: KeyBook,
    rival: Option<KeyBook>,
    unread: bool,
    unwritable: bool,
    /// Writes the new book, then answers `Failed` (a rename that took, and a sync of the folder after it that did not).
    written_then_failed: bool,
    /// Reads fail once a swap has been tried.
    unread_after_swap: bool,
    swaps: usize,
}

impl Books {
    fn of(book: KeyBook) -> Self {
        Self {
            book,
            rival: None,
            unread: false,
            unwritable: false,
            written_then_failed: false,
            unread_after_swap: false,
            swaps: 0,
        }
    }
}

impl BookStore for Books {
    fn load(&mut self) -> Result<KeyBook, BookFailure> {
        if self.unread || (self.unread_after_swap && self.swaps > 0) {
            return Err(BookFailure::Failed);
        }
        let read = self.book.clone();
        if let Some(rival) = self.rival.take() {
            self.book = rival;
        }
        Ok(read)
    }

    fn swap(&mut self, expected: &KeyBook, new: &KeyBook) -> Result<(), BookFailure> {
        if self.unwritable {
            return Err(BookFailure::Failed);
        }
        if *expected != self.book {
            return Err(BookFailure::Changed);
        }
        self.book = new.clone();
        self.swaps += 1;
        if self.written_then_failed {
            return Err(BookFailure::Failed);
        }
        Ok(())
    }
}

/// The start on a machine that is qualified (`tests/machine.rs` has the others). The machine's key is in the store for the
/// start only, and its one opening is taken out of the calls, so that a test reads what became of the pair's key.
fn start_device_key(
    store: &mut FakeStore,
    books: &mut Books,
    scope: &KeyScope,
) -> Result<DeviceKey<RecordingProvider>, NotStarted> {
    let machine = machine_reference();
    store
        .keys
        .insert(machine.clone(), (MACHINE_KEY, GOOD_FACTS));
    let earlier = store.calls.len();
    let mut records = Records::of(Some(passed_record()));
    let started = desktop_decide::start_device_key(store, books, &mut records, scope);
    assert_eq!(store.calls.remove(earlier), Call::Open(machine.clone()));
    assert!(store.keys.remove(&machine).is_some());
    started
}

fn is_not_started<T>(result: Result<T, NotStarted>) -> NotStarted {
    result.err().expect("the key was not started")
}

#[test]
fn the_kept_key_is_opened_and_nothing_is_made_or_written() {
    let (book, mut store) = kept(&scope(), 7);
    let mut books = Books::of(book);
    let key = start_device_key(&mut store, &mut books, &scope()).expect("the kept key");
    assert_eq!(key.public(), &public(&signing_key(7)));
    assert_eq!(store.calls, [Call::Open(scope().reference())]);
    assert_eq!(books.swaps, 0, "the book is not written");
}

#[test]
fn a_pair_that_keeps_none_gets_one_made_and_named_by_one_swap_and_it_opens_again_as_the_same_key() {
    let mut store = FakeStore::new();
    let mut books = Books::of(KeyBook::default());
    let made = start_device_key(&mut store, &mut books, &scope()).expect("a new key");
    assert_eq!(books.swaps, 1);
    let record = books.book.find(&scope()).expect("the book names it");
    assert_eq!(record.public(), made.public());
    assert_eq!(record.reference(), scope().reference());
    assert!(record.is_generated_in_provider());
    let again = start_device_key(&mut store, &mut books, &scope()).expect("the same key");
    assert_eq!(again.public(), made.public());
    assert_eq!(books.swaps, 1, "the second start writes nothing");
}

#[test]
fn a_book_that_cannot_be_read_is_not_an_empty_one_and_no_key_is_made() {
    let mut store = FakeStore::new();
    let mut books = Books::of(KeyBook::default());
    books.unread = true;
    let failure = is_not_started(start_device_key(&mut store, &mut books, &scope()));
    assert_eq!(failure, NotStarted::BookUnread);
    assert!(store.calls.is_empty(), "the provider is not asked");
    assert_eq!(books.swaps, 0);
}

#[test]
fn a_book_another_writer_changed_first_deletes_the_key_made_before_it_was_named() {
    let (rival, _) = kept(&other(), 9);
    let mut store = FakeStore::new();
    let mut books = Books::of(KeyBook::default());
    books.rival = Some(rival.clone());
    let failure = is_not_started(start_device_key(&mut store, &mut books, &scope()));
    assert_eq!(failure, NotStarted::BookChanged);
    assert_eq!(
        store.calls,
        [
            Call::Create(scope().reference()),
            Call::Delete(scope().reference())
        ]
    );
    assert!(store.keys.is_empty(), "no key of this run is left");
    assert_eq!(
        books.book, rival,
        "the other writer's book is as they wrote it"
    );
}

#[test]
fn a_book_that_cannot_be_written_deletes_the_key_made_before_it_was_named() {
    let mut store = FakeStore::new();
    let mut books = Books::of(KeyBook::default());
    books.unwritable = true;
    let failure = is_not_started(start_device_key(&mut store, &mut books, &scope()));
    assert_eq!(failure, NotStarted::BookNotWritten);
    assert!(store.keys.is_empty());
    assert_eq!(books.book, KeyBook::default());
}

#[test]
fn a_kept_key_that_is_gone_is_not_replaced_by_a_new_one() {
    let (book, _) = kept(&scope(), 7);
    let mut store = FakeStore::new();
    let mut books = Books::of(book.clone());
    let failure = is_not_started(start_device_key(&mut store, &mut books, &scope()));
    assert_eq!(failure, NotStarted::Key(Unavailable::Gone));
    assert_eq!(
        store.calls,
        [Call::Open(scope().reference())],
        "nothing is made"
    );
    assert_eq!(books.book, book);
}

#[test]
fn a_made_key_whose_facts_are_refused_is_deleted_and_the_book_is_not_written() {
    let soft = ProviderFacts {
        is_exportable: true,
        ..GOOD_FACTS
    };
    let mut store = FakeStore::new();
    store.made_facts = soft;
    let mut books = Books::of(KeyBook::default());
    let failure = is_not_started(start_device_key(&mut store, &mut books, &scope()));
    assert!(matches!(failure, NotStarted::Key(Unavailable::Refused(_))));
    assert!(store.keys.is_empty());
    assert_eq!(books.swaps, 0);
}

#[test]
fn a_key_the_provider_holds_under_the_name_is_not_overwritten_and_nothing_is_named() {
    let mut store = FakeStore::new().with_key(&scope().reference(), 7, GOOD_FACTS);
    let mut books = Books::of(KeyBook::default());
    let failure = is_not_started(start_device_key(&mut store, &mut books, &scope()));
    assert_eq!(failure, NotStarted::Key(Unavailable::NameTaken));
    assert!(
        store.keys.contains_key(&scope().reference()),
        "the key is as it was"
    );
    assert_eq!(books.swaps, 0);
}

/// Property: a book written before the flush after it failed names the key made, so the key is kept and handed back, and the next start opens it.
#[test]
fn a_book_written_before_its_swap_answered_failed_keeps_the_key_it_names() {
    let mut store = FakeStore::new();
    let mut books = Books::of(KeyBook::default());
    books.written_then_failed = true;
    let key = start_device_key(&mut store, &mut books, &scope()).expect("the book names the key");
    let named = books.book.find(&scope()).expect("the book names a key");
    assert_eq!(named.reference(), scope().reference());
    assert_eq!(named.public(), key.public());
    assert!(
        !store.calls.contains(&Call::Delete(scope().reference())),
        "a key the book names is never deleted"
    );
    let public = key.public().clone();
    drop(key);
    books.written_then_failed = false;
    let again = start_device_key(&mut store, &mut books, &scope()).expect("the next start");
    assert_eq!(again.public(), &public);
}

/// Property: when the book cannot be read again, whether it names the key is unknown, and the key is kept.
#[test]
fn a_swap_that_failed_with_a_book_that_cannot_be_read_again_keeps_the_key_made() {
    let mut store = FakeStore::new();
    let mut books = Books::of(KeyBook::default());
    books.written_then_failed = true;
    books.unread_after_swap = true;
    let failure = is_not_started(start_device_key(&mut store, &mut books, &scope()));
    assert_eq!(failure, NotStarted::BookNotConfirmed);
    assert!(
        !store.calls.contains(&Call::Delete(scope().reference())),
        "a key the book may name is not deleted"
    );
    assert!(store.keys.contains_key(&scope().reference()));
}
