//! The key book as plain data, for a file (P15 of #2138): a book round-trips, and a file is taken as a book only when each key's
//! name is the pair's own name of its generation, so that no edited file can point a pair at another pair's key.
mod support;

use agency_proto::PublicKey;
use desktop_decide::{KeyBook, KeyRecord, KeyScope, NotABook, StoredKey, StoredPair};
use support::{id, public, signing_key};

fn scope(account: &str) -> KeyScope {
    KeyScope::new("https://node.example", id(account))
}

fn key(byte: u8) -> PublicKey {
    public(&signing_key(byte))
}

/// A book of two pairs: alice's has a key that was replaced twice (the first replaced one is forgotten), bob's has its first key.
fn two_pairs() -> KeyBook {
    let alice = scope("alice");
    let first = KeyRecord::loaded(alice.reference(), key(1), true);
    let book = KeyBook::default().with_new(alice.clone(), first).unwrap();
    let book = book
        .replace(
            &alice,
            &key(1),
            KeyRecord::loaded(alice.reference_at(1), key(2), true),
            1,
        )
        .unwrap();
    let book = book
        .replace(
            &alice,
            &key(2),
            KeyRecord::loaded(alice.reference_at(2), key(3), true),
            2,
        )
        .unwrap();
    let book = book.without_retired(&alice, &key(1));
    let bob = scope("bob");
    book.with_new(
        bob.clone(),
        KeyRecord::loaded(bob.reference(), key(9), true),
    )
    .unwrap()
}

#[test]
fn a_book_is_written_as_data_and_read_back_whole() {
    let book = two_pairs();
    let data = book.snapshot();
    assert_eq!(data.len(), 2);
    assert_eq!(KeyBook::restore(&data), Ok(book.clone()));
    let alice = data.iter().find(|pair| pair.account == "alice").unwrap();
    assert_eq!(alice.mark, 2);
    assert_eq!(alice.current.as_ref().unwrap().generation, 2);
    assert_eq!(alice.retired.len(), 1, "the forgotten key is not kept");
    assert_eq!(alice.retired[0].generation, 1);
    assert_eq!(
        book.generation(&scope("alice")),
        2,
        "the mark survives the forget"
    );
    let restored = KeyBook::restore(&data).unwrap();
    assert_eq!(restored.generation(&scope("alice")), 2);
    assert_eq!(restored.find(&scope("alice")).unwrap().generation(), 2);
}

#[test]
fn an_empty_book_is_an_empty_list_and_back() {
    assert_eq!(KeyBook::default().snapshot(), Vec::<StoredPair>::new());
    assert_eq!(KeyBook::restore(&[]), Ok(KeyBook::default()));
}

fn pairs() -> Vec<StoredPair> {
    two_pairs().snapshot()
}

fn current_of<'a>(data: &'a mut [StoredPair], account: &str) -> &'a mut StoredKey {
    data.iter_mut()
        .find(|pair| pair.account == account)
        .and_then(|pair| pair.current.as_mut())
        .unwrap()
}

#[test]
fn a_file_that_points_a_pair_at_another_pairs_key_is_not_a_book() {
    let mut data = pairs();
    let bobs = current_of(&mut data, "bob").reference.clone();
    current_of(&mut data, "alice").reference = bobs;
    assert!(matches!(
        KeyBook::restore(&data),
        Err(NotABook::Reference(_))
    ));
    // Both swapped.
    let mut data = pairs();
    let (a, b) = (
        current_of(&mut data, "alice").reference.clone(),
        current_of(&mut data, "bob").reference.clone(),
    );
    current_of(&mut data, "alice").reference = b;
    current_of(&mut data, "bob").reference = a;
    assert!(matches!(
        KeyBook::restore(&data),
        Err(NotABook::Reference(_))
    ));
}

#[test]
fn a_name_of_another_generation_or_above_the_mark_is_not_a_book() {
    let mut data = pairs();
    current_of(&mut data, "alice").generation = 1;
    assert!(
        matches!(KeyBook::restore(&data), Err(NotABook::Reference(_))),
        "the name is generation 2's"
    );
    let mut data = pairs();
    let alice = scope("alice");
    let high = alice.reference_at(7);
    let key = current_of(&mut data, "alice");
    key.generation = 7;
    key.reference = high;
    assert!(
        matches!(KeyBook::restore(&data), Err(NotABook::Reference(_))),
        "above the mark"
    );
}

#[test]
fn generations_must_be_distinct_in_order_and_the_current_key_the_highest() {
    let mut data = pairs();
    // The retired key claims the current key's generation.
    let alice = scope("alice");
    let pair = data
        .iter_mut()
        .find(|pair| pair.account == "alice")
        .unwrap();
    pair.retired[0].generation = 2;
    pair.retired[0].reference = alice.reference_at(2);
    assert_eq!(KeyBook::restore(&data), Err(NotABook::Generations));
    // A current key below the mark.
    let mut data = pairs();
    let pair = data
        .iter_mut()
        .find(|pair| pair.account == "alice")
        .unwrap();
    pair.mark = 3;
    assert_eq!(KeyBook::restore(&data), Err(NotABook::Generations));
}

#[test]
fn the_same_pair_twice_an_unreadable_public_key_and_a_bad_account_are_not_a_book() {
    let mut data = pairs();
    data.push(data[0].clone());
    assert_eq!(KeyBook::restore(&data), Err(NotABook::PairTwice));
    let mut data = pairs();
    current_of(&mut data, "bob").public = "not a key".to_owned();
    assert!(matches!(KeyBook::restore(&data), Err(NotABook::Public(_))));
    let mut data = pairs();
    data[0].account = "not an account id!".to_owned();
    assert!(matches!(KeyBook::restore(&data), Err(NotABook::Account(_))));
}

#[test]
fn a_pair_whose_current_key_was_taken_out_keeps_its_retired_keys_and_its_mark() {
    let book = two_pairs().without(&scope("alice"));
    let data = book.snapshot();
    let alice = data.iter().find(|pair| pair.account == "alice").unwrap();
    assert!(alice.current.is_none());
    assert_eq!(alice.mark, 2);
    assert_eq!(KeyBook::restore(&data), Ok(book));
}
