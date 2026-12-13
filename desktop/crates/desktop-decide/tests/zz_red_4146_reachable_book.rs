//! Red's proof for #4146: every book the app's own steps can make is a book the file gives back.
mod support;

use agency_proto::PublicKey;
use desktop_decide::{KeyBook, KeyRecord, KeyScope, make_device_key};
use support::{FakeStore, id, public, signing_key};

fn scope() -> KeyScope {
    KeyScope::new("https://node.example", id("alice"))
}

fn key(byte: u8) -> PublicKey {
    public(&signing_key(byte))
}

/// The pair's first key was replaced (mark 1), the replaced key was forgotten, then the new key was forgotten while it was
/// pending (`forget_pending_key` gives `book.without`), and the app makes the pair a key again with `make_device_key`.
fn made_again() -> KeyBook {
    let pair = scope();
    let book = KeyBook::default()
        .with_new(
            pair.clone(),
            KeyRecord::loaded(pair.reference(), key(1), true),
        )
        .unwrap()
        .replace(
            &pair,
            &key(1),
            KeyRecord::loaded(pair.reference_at(1), key(2), true),
            1,
        )
        .unwrap()
        .without_retired(&pair, &key(1))
        .without(&pair);
    let mut store = FakeStore::new();
    match make_device_key(&mut store, &book, &pair) {
        Ok((kept, _key)) => kept,
        Err(why) => panic!("the app makes the pair a new key: {why:?}"),
    }
}

#[test]
fn a_key_made_again_after_a_replacement_is_a_book_the_file_gives_back() {
    let book = made_again();
    assert_eq!(KeyBook::restore(&book.snapshot()), Ok(book));
}

/// The same with the replaced key still kept as retired: the new key must not take a name a kept key has.
#[test]
fn a_key_made_again_while_the_replaced_one_is_kept_gets_a_name_of_its_own() {
    let pair = scope();
    let book = KeyBook::default()
        .with_new(
            pair.clone(),
            KeyRecord::loaded(pair.reference(), key(1), true),
        )
        .unwrap()
        .replace(
            &pair,
            &key(1),
            KeyRecord::loaded(pair.reference_at(1), key(2), true),
            1,
        )
        .unwrap()
        .without(&pair);
    let mut store = FakeStore::new().with_key(&pair.reference(), 1, support::GOOD_FACTS);
    match make_device_key(&mut store, &book, &pair) {
        Ok((kept, _key)) => assert_eq!(KeyBook::restore(&kept.snapshot()), Ok(kept)),
        Err(why) => panic!("the pair gets a new key under a name no kept key has: {why:?}"),
    }
}
