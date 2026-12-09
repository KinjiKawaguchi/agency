//! P7 of #2138: a key belongs to one home node and account. Its reference is found under exactly that pair, never
//! under another, and a missing key is never answered with a different one.
mod support;

use desktop_decide::{KeyBook, KeyRecord, KeyScope};
use proptest::prelude::*;
use support::{id, public, signing_key};

fn node_name() -> impl Strategy<Value = String> {
    prop::sample::select(vec![
        "https://node.example",
        "https://node.example:8443",
        "https://other.example",
        "http://127.0.0.1:7600",
    ])
    .prop_map(str::to_owned)
}

fn account_name() -> impl Strategy<Value = String> {
    prop::sample::select(vec!["alice", "bob", "alice-2", "carol"]).prop_map(str::to_owned)
}

fn scope(node: &str, account: &str) -> KeyScope {
    KeyScope::new(node, id(account))
}

fn record(byte: u8) -> KeyRecord {
    KeyRecord::new(format!("provider-ref-{byte}"), public(&signing_key(byte)))
}

proptest! {
    #[test]
    fn a_key_is_found_under_its_own_pair_and_under_no_other(
        pairs in prop::collection::btree_set((node_name(), account_name()), 1..8),
        probe in (node_name(), account_name()),
    ) {
        let mut book = KeyBook::default();
        for (index, (node, account)) in pairs.iter().enumerate() {
            book = book.with(scope(node, account), record(index as u8 + 1));
        }
        for (index, (node, account)) in pairs.iter().enumerate() {
            let found = book.find(&scope(node, account));
            prop_assert_eq!(found, Some(&record(index as u8 + 1)));
        }
        if !pairs.contains(&probe) {
            prop_assert_eq!(book.find(&scope(&probe.0, &probe.1)), None);
        }
    }
}

#[test]
fn the_same_account_name_on_another_node_has_no_key_and_is_not_given_this_one() {
    let book = KeyBook::default().with(scope("https://node.example", "alice"), record(1));
    assert!(
        book.find(&scope("https://other.example", "alice"))
            .is_none()
    );
    assert!(book.find(&scope("https://node.example", "bob")).is_none());
}

#[test]
fn a_replaced_or_removed_key_is_gone_for_its_pair_only() {
    let first = scope("https://node.example", "alice");
    let second = scope("https://node.example", "bob");
    let book = KeyBook::default()
        .with(first.clone(), record(1))
        .with(second.clone(), record(2));
    let replaced = book.with(first.clone(), record(3));
    assert_eq!(replaced.find(&first), Some(&record(3)));
    assert_eq!(replaced.find(&second), Some(&record(2)));
    let removed = replaced.without(&first);
    assert!(removed.find(&first).is_none());
    assert_eq!(removed.find(&second), Some(&record(2)));
    assert_eq!(
        book.find(&first),
        Some(&record(1)),
        "the earlier book is as it was"
    );
}

#[test]
fn a_record_holds_only_the_reference_and_the_public_key() {
    let kept = record(5);
    assert_eq!(kept.reference(), "provider-ref-5");
    assert_eq!(kept.public(), &public(&signing_key(5)));
}
