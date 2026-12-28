//! After a restart the app signs with a key that a new one replaced only while an org lists that old key and not
//! the new one. It opens that key under the rules of every kept key, and it makes none and changes no book for it.
mod support;

use desktop_decide::{
    BookFailure, BookStore, KeyBook, KeyRecord, KeyScope, ListedOrg, Listing, ProviderFacts,
    open_old_key,
};
use support::{Call, FakeStore, GOOD_FACTS, id, public, signing_key};

/// The pair's key now; 1 to 3 are the ones it replaced, the oldest first.
const NEW: u8 = 4;

fn scope() -> KeyScope {
    KeyScope::new("https://node.example", id("alice"))
}

fn record(byte: u8) -> KeyRecord {
    let reference = scope().reference_at(u32::from(byte) - 1);
    KeyRecord::loaded(reference, public(&signing_key(byte)), true)
}

/// The book of a pair whose keys were 1 to `NEW`, each replaced by the next.
fn book() -> KeyBook {
    let first = KeyBook::default().with_new(scope(), record(1)).unwrap();
    (2..=NEW).fold(first, |book, byte| {
        book.replace(
            &scope(),
            &public(&signing_key(byte - 1)),
            record(byte),
            u32::from(byte) - 1,
        )
        .expect("the next key takes the place")
    })
}

fn store() -> FakeStore {
    (1..=NEW).fold(FakeStore::new(), |store, byte| {
        store.with_key(record(byte).reference(), byte, GOOD_FACTS)
    })
}

struct Book(Result<KeyBook, BookFailure>);

impl BookStore for Book {
    fn load(&mut self) -> Result<KeyBook, BookFailure> {
        self.0.clone()
    }

    fn swap(&mut self, _: &KeyBook, _: &KeyBook) -> Result<(), BookFailure> {
        panic!("the book is not written")
    }
}

fn listing(orgs: &[(&str, Vec<u8>)]) -> Listing {
    Listing {
        orgs: orgs
            .iter()
            .map(|(org, keys)| ListedOrg {
                org: id(org),
                keys: keys
                    .iter()
                    .map(|byte| public(&signing_key(*byte)))
                    .collect(),
                labels: Vec::new(),
            })
            .collect(),
        ..Listing::default()
    }
}

/// The key that opens over `store`, by its number, when the node lists `orgs`.
fn opened(store: &mut FakeStore, orgs: &[(&str, Vec<u8>)]) -> Option<u8> {
    let key = open_old_key(store, &mut Book(Ok(book())), &scope(), &listing(orgs))?;
    (1..=NEW).find(|byte| key.public() == &public(&signing_key(*byte)))
}

#[test]
fn the_old_key_opens_while_an_org_lists_it_and_not_the_new_one() {
    for (orgs, expected) in [
        (vec![("acme", vec![]), ("lab", vec![3])], Some(3)),
        (vec![("acme", vec![NEW]), ("lab", vec![3])], Some(3)),
        (vec![("acme", vec![3, NEW]), ("lab", vec![3, NEW])], None),
        (vec![("acme", vec![NEW]), ("lab", vec![])], None),
        (vec![("acme", vec![9])], None),
        (vec![], None),
    ] {
        assert_eq!(opened(&mut store(), &orgs), expected, "{orgs:?}");
    }
}

#[test]
fn of_several_old_keys_the_one_most_orgs_list_opens_and_the_newest_among_equals() {
    for (orgs, expected) in [
        (vec![("acme", vec![1]), ("lab", vec![3])], 3),
        (vec![("acme", vec![3]), ("lab", vec![1])], 3),
        (
            vec![("acme", vec![1]), ("lab", vec![1]), ("club", vec![3])],
            1,
        ),
        (vec![("acme", vec![1, 2])], 2),
    ] {
        assert_eq!(opened(&mut store(), &orgs), Some(expected), "{orgs:?}");
    }
}

#[test]
fn an_old_key_that_does_not_open_or_may_not_sign_gives_way_to_the_next() {
    let orgs: &[(&str, Vec<u8>)] = &[("acme", vec![1, 2, 3])];
    let mut without = store();
    without.keys.remove(record(3).reference());
    assert_eq!(opened(&mut without, orgs), Some(2));
    let exportable = ProviderFacts {
        is_exportable: true,
        ..GOOD_FACTS
    };
    let mut refused = without.with_key(record(2).reference(), 2, exportable);
    assert_eq!(opened(&mut refused, orgs), Some(1));
    // Another key under the old one's name is not the old key.
    let mut changed = refused.with_key(record(1).reference(), 9, GOOD_FACTS);
    assert_eq!(opened(&mut changed, orgs), None);
}

#[test]
fn nothing_is_made_or_deleted_for_an_old_key_and_the_new_one_is_not_opened() {
    let mut store = store();
    assert_eq!(opened(&mut store, &[("acme", vec![3])]), Some(3));
    assert_eq!(store.calls, [Call::Open(record(3).reference().to_owned())]);
    let mut unread = Book(Err(BookFailure::Failed));
    let orgs = listing(&[("acme", vec![3])]);
    assert!(open_old_key(&mut store, &mut unread, &scope(), &orgs).is_none());
    let mut empty = Book(Ok(KeyBook::default()));
    assert!(open_old_key(&mut store, &mut empty, &scope(), &orgs).is_none());
    assert_eq!(store.calls.len(), 1, "no key is asked for");
}
