//! P14 of #2138: a pair's key is replaced only when the node said its key was removed, only for that key, under a name of its
//! own, with the book swapped only when it is still the one that was read; the old key is kept as retired and deleted only
//! on the node's evidence that nobody holds it, record first.
mod support;

use agency_proto::{Id, PublicKey};
use desktop_decide::{
    BookFailure, BookStore, Kept, KeyBook, KeyRecord, KeyScope, ListedOrg, Listing, NotReplaced,
    ProviderFacts, forget_retired_key, replace_device_key,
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

/// The book in memory, written only when it is still what the writer read. A `rival` is another writer that wins the moment
/// after the book is read.
struct Books {
    book: KeyBook,
    rival: Option<KeyBook>,
    fails: Option<BookFailure>,
    /// The swap writes the new book and then answers `Failed`: the file was replaced and a later step of the store did not take.
    written_then_failed: bool,
    swaps: usize,
}

impl Books {
    fn of(book: KeyBook) -> Self {
        Self {
            book,
            rival: None,
            fails: None,
            written_then_failed: false,
            swaps: 0,
        }
    }
}

impl BookStore for Books {
    fn load(&mut self) -> Result<KeyBook, BookFailure> {
        if let Some(failure) = self.fails {
            return Err(failure);
        }
        let read = self.book.clone();
        if let Some(rival) = self.rival.take() {
            self.book = rival;
        }
        Ok(read)
    }

    fn swap(&mut self, expected: &KeyBook, new: &KeyBook) -> Result<(), BookFailure> {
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

fn removed(byte: u8) -> PublicKey {
    public(&signing_key(byte))
}

#[test]
fn a_removed_key_is_replaced_under_a_name_of_its_own_and_the_old_one_is_kept_retired() {
    let (book, mut store) = kept(7);
    let mut books = Books::of(book);
    let key =
        replace_device_key(&mut store, &mut books, &scope(), &removed(7)).expect("a replacement");
    let current = books.book.find(&scope()).expect("a key for the pair");
    assert_eq!(current.public(), key.public(), "the book names the new key");
    assert_ne!(current.public(), &removed(7));
    assert_eq!(current.reference(), scope().reference_at(1));
    assert_ne!(scope().reference_at(1), scope().reference(), "its own name");
    let retired = books.book.retired(&scope());
    assert_eq!(retired.len(), 1);
    assert_eq!(retired[0].public(), &removed(7));
    assert_eq!(books.book.generation(&scope()), 1);
    assert_eq!(books.swaps, 1);
    assert!(
        store.keys.contains_key(&scope().reference()),
        "the old key is not deleted by the replacement"
    );
    assert!(!store.calls.contains(&Call::Delete(scope().reference())));
}

#[test]
fn each_replacement_has_a_generation_and_a_name_of_its_own() {
    let (book, mut store) = kept(7);
    let mut books = Books::of(book);
    let first = replace_device_key(&mut store, &mut books, &scope(), &removed(7)).unwrap();
    let second = replace_device_key(&mut store, &mut books, &scope(), first.public()).unwrap();
    assert_eq!(
        books.book.find(&scope()).unwrap().reference(),
        scope().reference_at(2)
    );
    assert_eq!(books.book.retired(&scope()).len(), 2);
    assert_eq!(books.book.find(&scope()).unwrap().public(), second.public());
}

#[test]
fn only_the_key_the_node_said_was_removed_is_replaced_and_nothing_is_made_for_another() {
    let (book, mut store) = kept(7);
    let mut books = Books::of(book.clone());
    let result = replace_device_key(&mut store, &mut books, &scope(), &removed(8));
    assert!(matches!(result, Err(NotReplaced::NotTheRemovedKey)));
    assert_eq!(books.book, book);
    assert!(
        !store
            .calls
            .iter()
            .any(|call| matches!(call, Call::Create(_))),
        "no key is made"
    );
    let nothing = replace_device_key(
        &mut FakeStore::new(),
        &mut Books::of(KeyBook::default()),
        &scope(),
        &removed(7),
    );
    assert!(matches!(nothing, Err(NotReplaced::NothingKept)));
}

#[test]
fn a_new_key_that_does_not_qualify_is_deleted_and_the_book_does_not_change() {
    let (book, mut store) = kept(7);
    store.made_facts = ProviderFacts {
        is_exportable: true,
        ..GOOD_FACTS
    };
    let mut books = Books::of(book.clone());
    let result = replace_device_key(&mut store, &mut books, &scope(), &removed(7));
    assert!(matches!(result, Err(NotReplaced::Refused(_))));
    assert_eq!(books.book, book);
    assert!(
        !store.keys.contains_key(&scope().reference_at(1)),
        "the refused key is deleted"
    );
    assert!(
        store.keys.contains_key(&scope().reference()),
        "the old key stays"
    );
}

#[test]
fn two_writers_make_one_new_key_and_the_one_that_loses_its_key_deletes_it() {
    let (book, mut store) = kept(7);
    let winner = book
        .replace(
            &scope(),
            &removed(7),
            KeyRecord::loaded(scope().reference_at(1), removed(200), true),
            1,
        )
        .unwrap();
    let mut books = Books::of(book);
    books.rival = Some(winner.clone());
    let result = replace_device_key(&mut store, &mut books, &scope(), &removed(7));
    assert!(matches!(result, Err(NotReplaced::Changed)));
    assert_eq!(books.book, winner, "the winner's book stands");
    assert_eq!(books.swaps, 0);
    assert!(
        store.calls.contains(&Call::Delete(scope().reference_at(1))),
        "the loser's key is deleted before it was named"
    );
}

#[test]
fn a_name_the_provider_already_holds_is_left_alone_and_the_next_name_is_used() {
    let (book, store) = kept(7);
    let mut store = store.with_key(&scope().reference_at(1), 9, GOOD_FACTS);
    let mut books = Books::of(book);
    let key =
        replace_device_key(&mut store, &mut books, &scope(), &removed(7)).expect("a replacement");
    assert_eq!(
        books.book.find(&scope()).unwrap().reference(),
        scope().reference_at(2)
    );
    assert_eq!(books.book.find(&scope()).unwrap().public(), key.public());
    assert!(
        store.keys.contains_key(&scope().reference_at(1)),
        "a key it did not make stays"
    );
    assert!(
        !store
            .calls
            .iter()
            .any(|call| matches!(call, Call::Delete(_)))
    );
}

#[test]
fn a_provider_that_holds_every_name_tried_blocks_the_replacement_and_nothing_is_overwritten() {
    let (book, store) = kept(7);
    let mut store = store;
    for generation in 1..=16 {
        store = store.with_key(&scope().reference_at(generation), 9, GOOD_FACTS);
    }
    let mut books = Books::of(book.clone());
    let result = replace_device_key(&mut store, &mut books, &scope(), &removed(7));
    assert!(matches!(result, Err(NotReplaced::NameTaken)));
    assert_eq!(books.book, book);
    assert!(
        !store
            .calls
            .iter()
            .any(|call| matches!(call, Call::Delete(_)))
    );
}

#[test]
fn a_book_that_cannot_be_read_or_written_changes_nothing() {
    let (book, mut store) = kept(7);
    let mut books = Books::of(book.clone());
    books.fails = Some(BookFailure::Failed);
    assert!(matches!(
        replace_device_key(&mut store, &mut books, &scope(), &removed(7)),
        Err(NotReplaced::Failed)
    ));
    assert_eq!(books.book, book);
    assert!(store.calls.is_empty(), "nothing is asked of the provider");
}

#[test]
fn a_replacement_written_before_the_swap_answered_failed_keeps_the_key_it_names() {
    let (book, mut store) = kept(7);
    let mut books = Books::of(book);
    books.written_then_failed = true;
    let result = replace_device_key(&mut store, &mut books, &scope(), &removed(7));
    assert!(matches!(result, Err(NotReplaced::Failed)));
    let named = books.book.find(&scope()).expect("the book names a key");
    assert_ne!(named.reference(), scope().reference(), "the new key");
    assert!(
        !store
            .calls
            .contains(&Call::Delete(named.reference().to_owned())),
        "a key the book names is not deleted"
    );
}

fn complete(orgs: &[&str], keys: &[u8], requests: &[u8]) -> Listing {
    Listing {
        orgs: orgs
            .iter()
            .map(|name| ListedOrg {
                org: id(name),
                keys: keys
                    .iter()
                    .map(|byte| public(&signing_key(*byte)))
                    .collect(),
                labels: Vec::new(),
            })
            .collect(),
        node_command: None,
        requests: Some(
            requests
                .iter()
                .map(|byte| public(&signing_key(*byte)))
                .collect(),
        ),
    }
}

fn orgs(names: &[&str]) -> Vec<Id> {
    names.iter().map(|name| id(name)).collect()
}

#[test]
fn a_retired_key_is_forgotten_on_the_same_evidence_record_first_and_then_the_key() {
    let (book, mut store) = kept(7);
    let mut books = Books::of(book);
    replace_device_key(&mut store, &mut books, &scope(), &removed(7)).unwrap();
    let book = books.book.clone();
    let forgetting = forget_retired_key(
        &book,
        &scope(),
        &removed(7),
        &complete(&["acme"], &[1], &[2]),
        &orgs(&["acme"]),
    )
    .expect("the old key is listed nowhere and requested by none");
    assert_eq!(
        forgetting.book().retired(&scope()).len(),
        0,
        "the book to keep has no retired record"
    );
    assert!(
        forgetting.book().find(&scope()).is_some(),
        "and still the pair's own key"
    );
    assert!(
        store.keys.contains_key(&scope().reference()),
        "nothing is deleted before the record is kept"
    );
    forgetting.finish(&mut store, &KeyBook::default()).unwrap();
    assert!(
        !store.keys.contains_key(&scope().reference()),
        "the old key is gone"
    );
    assert!(
        store.keys.contains_key(&scope().reference_at(1)),
        "the new key is not touched"
    );
}

#[test]
fn a_retired_key_is_kept_while_the_node_lists_it_holds_a_request_for_it_or_the_read_is_not_complete()
 {
    let (book, mut store) = kept(7);
    let mut books = Books::of(book);
    replace_device_key(&mut store, &mut books, &scope(), &removed(7)).unwrap();
    let book = books.book.clone();
    let asked = |listing: &Listing, names: &[&str]| {
        forget_retired_key(&book, &scope(), &removed(7), listing, &orgs(names)).err()
    };
    assert_eq!(
        asked(&complete(&["acme"], &[7], &[]), &["acme"]),
        Some(Kept::Listed)
    );
    assert_eq!(
        asked(&complete(&["acme"], &[], &[7]), &["acme"]),
        Some(Kept::Requested)
    );
    assert_eq!(
        asked(&complete(&["acme"], &[], &[]), &["acme", "lab"]),
        Some(Kept::OrgNotRead(id("lab")))
    );
    let mut unsaid = complete(&["acme"], &[], &[]);
    unsaid.requests = None;
    assert_eq!(asked(&unsaid, &["acme"]), Some(Kept::RequestsNotSaid));
    // A key that is not retired, or one that was never kept, is nothing to forget.
    assert!(matches!(
        forget_retired_key(
            &book,
            &scope(),
            &removed(99),
            &complete(&["acme"], &[], &[]),
            &orgs(&["acme"])
        ),
        Err(Kept::NothingPending)
    ));
    // The pair's own current key is not a retired one.
    let current = book.find(&scope()).unwrap().public().clone();
    assert!(matches!(
        forget_retired_key(
            &book,
            &scope(),
            &current,
            &complete(&["acme"], &[], &[]),
            &orgs(&["acme"])
        ),
        Err(Kept::NothingPending)
    ));
}

#[test]
fn a_retired_key_is_deleted_only_once_the_book_that_was_kept_no_longer_names_it() {
    let (book, mut store) = kept(7);
    let mut books = Books::of(book);
    replace_device_key(&mut store, &mut books, &scope(), &removed(7)).unwrap();
    let book = books.book.clone();
    let forgetting = forget_retired_key(
        &book,
        &scope(),
        &removed(7),
        &complete(&["acme"], &[], &[]),
        &orgs(&["acme"]),
    )
    .unwrap();
    assert!(
        forgetting.finish(&mut store, &book).is_err(),
        "the book still names it as retired"
    );
    assert!(store.keys.contains_key(&scope().reference()));
}

/// The book itself changes a pair's key only for the key it was told was replaced, whatever its caller checked.
#[test]
fn the_book_replaces_only_the_key_it_names_and_keeps_the_replaced_one_retired_in_order() {
    let (book, _) = kept(7);
    let record =
        |byte: u8| KeyRecord::loaded(scope().reference_at(u32::from(byte)), removed(byte), true);
    assert_eq!(
        book.replace(&scope(), &removed(8), record(20), 1),
        Err(desktop_decide::NotTheKeyKept),
        "not the key the book names"
    );
    assert_eq!(
        KeyBook::default().replace(&scope(), &removed(7), record(20), 1),
        Err(desktop_decide::NotTheKeyKept),
        "no key kept"
    );
    assert_eq!(
        book.replace(&scope(), &removed(7), record(20), 0),
        Err(desktop_decide::NotTheKeyKept),
        "a generation the pair has already used"
    );
    let once = book.replace(&scope(), &removed(7), record(20), 1).unwrap();
    assert_eq!(
        once.replace(&scope(), &removed(20), record(21), 1),
        Err(desktop_decide::NotTheKeyKept),
        "the generation of the key that is current is used"
    );
    let twice = once.replace(&scope(), &removed(20), record(21), 2).unwrap();
    let kept_in_order: Vec<&PublicKey> = twice
        .retired(&scope())
        .iter()
        .map(KeyRecord::public)
        .collect();
    assert_eq!(kept_in_order, vec![&removed(7), &removed(20)]);
    assert_eq!(twice.generation(&scope()), 2);
    assert_eq!(twice.find(&scope()).unwrap().public(), &removed(21));
    assert_eq!(
        book.generation(&scope()),
        0,
        "the book it was given is untouched"
    );
}

/// Property: a pair can be given a new key every time the node removes its key. A forgotten retired key does not make
/// the name of a later key collide with the current one (AgencyRed's proof for #4143).
#[test]
fn a_key_removed_again_after_the_old_one_was_forgotten_is_replaced() {
    let (book, mut store) = kept(7);
    let mut books = Books::of(book);
    let first = replace_device_key(&mut store, &mut books, &scope(), &removed(7)).unwrap();
    let before = books.book.clone();
    let forgetting = forget_retired_key(
        &before,
        &scope(),
        &removed(7),
        &complete(&["acme"], &[1], &[2]),
        &orgs(&["acme"]),
    )
    .unwrap();
    let after = forgetting.book().clone();
    books.swap(&before, &after).unwrap();
    forgetting.finish(&mut store, &after).unwrap();
    assert_eq!(
        after.generation(&scope()),
        1,
        "forgetting a key does not lower the generation"
    );

    // The node removes the first replacement too.
    let second = replace_device_key(&mut store, &mut books, &scope(), first.public());
    assert!(second.is_ok(), "{:?}", second.as_ref().err());
    assert_eq!(
        books.book.find(&scope()).unwrap().reference(),
        scope().reference_at(2)
    );
}

/// Property: a key the provider holds under the next name, which the book does not name (a run that stopped between
/// making the key and keeping the book), neither blocks every later replacement nor is deleted.
#[test]
fn a_key_left_by_a_run_that_stopped_does_not_block_the_replacement_for_good() {
    let (book, store) = kept(7);
    let mut store = store.with_key(&scope().reference_at(1), 9, GOOD_FACTS);
    let mut books = Books::of(book);

    let replaced = replace_device_key(&mut store, &mut books, &scope(), &removed(7));

    assert!(replaced.is_ok(), "{:?}", replaced.as_ref().err());
    assert!(
        store.keys.contains_key(&scope().reference_at(1)),
        "the key it did not name stays"
    );
}
