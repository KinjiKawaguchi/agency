//! P7 of #2138: a key belongs to one home node and account. Its reference is found under exactly that pair, never
//! under another, and a missing key is never answered with a different one.
mod support;

use desktop_decide::{AlreadyKept, KeyBook, KeyRecord, KeyScope, is_device_reference};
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
    KeyRecord::loaded(
        format!("provider-ref-{byte}"),
        public(&signing_key(byte)),
        true,
    )
}

proptest! {
    #[test]
    fn a_key_is_found_under_its_own_pair_and_under_no_other(
        pairs in prop::collection::btree_set((node_name(), account_name()), 1..8),
        probe in (node_name(), account_name()),
    ) {
        let mut book = KeyBook::default();
        for (index, (node, account)) in pairs.iter().enumerate() {
            book = book
                .with_new(scope(node, account), record(index as u8 + 1))
                .unwrap();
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
    let book = KeyBook::default()
        .with_new(scope("https://node.example", "alice"), record(1))
        .unwrap();
    assert!(
        book.find(&scope("https://other.example", "alice"))
            .is_none()
    );
    assert!(book.find(&scope("https://node.example", "bob")).is_none());
}

#[test]
fn a_pair_that_has_a_key_is_never_given_another_by_the_book() {
    let first = scope("https://node.example", "alice");
    let second = scope("https://node.example", "bob");
    let book = KeyBook::default()
        .with_new(first.clone(), record(1))
        .unwrap()
        .with_new(second.clone(), record(2))
        .unwrap();
    assert_eq!(book.with_new(first.clone(), record(3)), Err(AlreadyKept));
    assert_eq!(
        book.find(&first),
        Some(&record(1)),
        "the key kept is as it was"
    );
}

#[test]
fn a_removed_key_is_gone_for_its_pair_only_and_the_pair_may_then_be_given_another() {
    let first = scope("https://node.example", "alice");
    let second = scope("https://node.example", "bob");
    let book = KeyBook::default()
        .with_new(first.clone(), record(1))
        .unwrap()
        .with_new(second.clone(), record(2))
        .unwrap();
    let removed = book.without(&first);
    assert!(removed.find(&first).is_none());
    assert_eq!(removed.find(&second), Some(&record(2)));
    assert_eq!(
        book.find(&first),
        Some(&record(1)),
        "the earlier book is as it was"
    );
    let again = removed.with_new(first.clone(), record(3)).unwrap();
    assert_eq!(again.find(&first), Some(&record(3)));
}

proptest! {
    #[test]
    fn two_pairs_never_share_the_name_their_key_is_kept_under(
        left in (node_name(), account_name()),
        right in (node_name(), account_name()),
    ) {
        let (left_name, right_name) = (
            scope(&left.0, &left.1).reference(),
            scope(&right.0, &right.1).reference(),
        );
        prop_assert_eq!(left == right, left_name == right_name);
        prop_assert_eq!(scope(&left.0, &left.1).reference(), left_name, "the name is stable");
    }
}

#[test]
fn the_name_of_a_key_follows_each_part_of_the_pair_with_its_length() {
    // "ab" + "c" and "a" + "bc" would be one string without the lengths.
    assert_ne!(scope("ab", "c").reference(), scope("a", "bc").reference());
}

#[test]
fn a_record_holds_only_the_reference_and_the_public_key() {
    let kept = record(5);
    assert_eq!(kept.reference(), "provider-ref-5");
    assert_eq!(kept.public(), &public(&signing_key(5)));
    assert!(kept.is_generated_in_provider());
}

#[test]
fn a_name_of_the_form_of_a_reference_is_known_in_any_case_and_no_other_is() {
    let reference = KeyScope::new("http://node.example", id("alice")).reference();
    assert!(is_device_reference(&reference));
    assert!(is_device_reference(&reference.to_uppercase()));
    assert!(is_device_reference("Agency-Desktop-anything"));
    // KELVIN SIGN lowercases to the letter k of `desktop`.
    assert!(is_device_reference("agency-des\u{212a}top-0"));
    for other in [
        "",
        "AgencyDesktopQualification",
        "agency-desktop",
        "agency_desktop-0",
        "xagency-desktop-0",
    ] {
        assert!(!is_device_reference(other), "{other}");
    }
}
