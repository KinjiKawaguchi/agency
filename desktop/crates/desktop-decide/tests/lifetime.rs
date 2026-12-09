//! P11 of #2138: the app opens the kept key first and never replaces a key by itself. It makes a key only where
//! nothing is kept, a reopened key that is not the one kept is refused, and the fact that the app generated the key in
//! the provider is recorded at creation and required at every open.
mod support;

use desktop_decide::{
    KeyBook, KeyRecord, KeyScope, Outcome, Provider, ProviderFacts, ProviderKind, Refusal,
    SignRequest, StoreFailure, Unavailable, make_device_key, open_device_key,
};
use proptest::prelude::*;
use support::{Call, FakeStore, GOOD_FACTS, id, public, signing_key};

fn here() -> KeyScope {
    KeyScope::new("https://node.example", id("alice"))
}

fn elsewhere() -> KeyScope {
    KeyScope::new("https://other.example", id("alice"))
}

/// A book that keeps the test key `byte` for `scope`, under the name the app gives that pair.
fn book_with(scope: &KeyScope, byte: u8, is_generated: bool) -> KeyBook {
    let record = KeyRecord::new(scope.reference(), public(&signing_key(byte)), is_generated);
    KeyBook::default().with_new(scope.clone(), record).unwrap()
}

fn store_with(scope: &KeyScope, byte: u8, facts: ProviderFacts) -> FakeStore {
    FakeStore::new().with_key(&scope.reference(), byte, facts)
}

fn only_calls(store: &FakeStore, reference: &str) -> bool {
    store.calls.iter().all(|call| match call {
        Call::Open(name) | Call::Create(name) | Call::Delete(name) => name == reference,
    })
}

#[test]
fn the_kept_key_is_opened_and_signs_for_the_public_key_that_was_kept() {
    let book = book_with(&here(), 7, true);
    let mut store = store_with(&here(), 7, GOOD_FACTS);
    let mut key = match open_device_key(&mut store, &book, &here()) {
        Ok(key) => key,
        Err(refused) => panic!("a kept key opens: {refused:?}"),
    };
    assert_eq!(key.public(), &public(&signing_key(7)));
    let request = SignRequest {
        key: public(&signing_key(7)),
        digest: [3; 32],
        silent: false,
    };
    assert!(matches!(key.sign(&request), Outcome::Signed(_)));
    assert_eq!(store.calls, vec![Call::Open(here().reference())]);
}

#[test]
fn nothing_kept_opens_nothing_and_makes_nothing() {
    let mut store = FakeStore::new();
    let result = open_device_key(&mut store, &KeyBook::default(), &here());
    assert_eq!(result.err(), Some(Unavailable::NothingKept));
    assert!(store.calls.is_empty(), "no key is made or asked for");
}

#[test]
fn a_key_that_is_gone_is_reported_and_no_other_is_made_in_its_place() {
    let book = book_with(&here(), 7, true);
    let mut store = FakeStore::new();
    let result = open_device_key(&mut store, &book, &here());
    assert_eq!(result.err(), Some(Unavailable::Gone));
    assert_eq!(store.calls, vec![Call::Open(here().reference())]);
    assert!(store.keys.is_empty());
}

#[test]
fn a_key_under_the_kept_name_with_another_public_key_is_refused() {
    let book = book_with(&here(), 7, true);
    let mut store = store_with(&here(), 8, GOOD_FACTS);
    let result = open_device_key(&mut store, &book, &here());
    assert_eq!(result.err(), Some(Unavailable::Changed));
    assert_eq!(
        store.keys.get(&here().reference()).map(|key| key.0),
        Some(8),
        "the key that is there is left as it is"
    );
}

#[test]
fn a_record_that_does_not_say_the_app_generated_the_key_is_refused() {
    let book = book_with(&here(), 7, false);
    let mut store = store_with(&here(), 7, GOOD_FACTS);
    let result = open_device_key(&mut store, &book, &here());
    assert_eq!(
        result.err(),
        Some(Unavailable::Refused(Refusal::NotGeneratedInProvider))
    );
}

#[test]
fn a_provider_error_is_a_failure_and_not_a_missing_key() {
    let book = book_with(&here(), 7, true);
    let mut store = store_with(&here(), 7, GOOD_FACTS);
    store.failure = Some(StoreFailure::Failed);
    assert_eq!(
        open_device_key(&mut store, &book, &here()).err(),
        Some(Unavailable::Failed)
    );
}

#[test]
fn the_key_of_another_node_is_never_opened_for_this_one() {
    let book = book_with(&elsewhere(), 7, true);
    let mut store = store_with(&elsewhere(), 7, GOOD_FACTS);
    let result = open_device_key(&mut store, &book, &here());
    assert_eq!(result.err(), Some(Unavailable::NothingKept));
    assert!(store.calls.is_empty());
}

fn facts_strategy() -> impl Strategy<Value = ProviderFacts> {
    (
        prop::sample::select(vec![
            ProviderKind::Hardware,
            ProviderKind::Software,
            ProviderKind::Unknown,
        ]),
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(
            |(provider, is_exportable, is_archivable, asks_presence_each_use)| ProviderFacts {
                provider,
                is_exportable,
                is_archivable,
                asks_presence_each_use,
            },
        )
}

proptest! {
    /// Whatever is kept and whatever the provider holds, a key opens only when it is there, is the one kept, was
    /// generated by the app, and the provider reports it hardware, not copyable and asking presence.
    #[test]
    fn a_key_opens_only_when_it_is_there_the_one_kept_and_every_fact_allows_it(
        is_present in any::<bool>(),
        is_same_key in any::<bool>(),
        is_generated in any::<bool>(),
        facts in facts_strategy(),
    ) {
        let book = book_with(&here(), 7, is_generated);
        let held_byte = if is_same_key { 7 } else { 9 };
        let mut store = if is_present {
            store_with(&here(), held_byte, facts)
        } else {
            FakeStore::new()
        };
        let opened = open_device_key(&mut store, &book, &here());
        let should_open = is_present
            && is_same_key
            && is_generated
            && facts.provider == ProviderKind::Hardware
            && !facts.is_exportable
            && !facts.is_archivable
            && facts.asks_presence_each_use;
        prop_assert_eq!(opened.is_ok(), should_open);
        if !is_present {
            prop_assert_eq!(opened.err(), Some(Unavailable::Gone));
        } else if !is_same_key {
            prop_assert_eq!(opened.err(), Some(Unavailable::Changed));
        }
        prop_assert!(store.calls.iter().all(|call| matches!(call, Call::Open(_))), "opening never makes or deletes");
    }
}

#[test]
fn a_pair_with_none_kept_gets_one_made_under_its_own_name_and_kept_as_generated_there() {
    let mut store = FakeStore::new();
    let (book, key) =
        make_device_key(&mut store, &KeyBook::default(), &here()).expect("a key is made");
    assert_eq!(store.calls, vec![Call::Create(here().reference())]);
    let record = book.find(&here()).expect("the book keeps it");
    assert_eq!(record.reference(), here().reference());
    assert_eq!(record.public(), key.public());
    assert!(record.is_generated_in_provider());
    assert!(book.find(&elsewhere()).is_none());
}

#[test]
fn a_key_that_was_made_opens_again_as_the_same_key() {
    let mut store = FakeStore::new();
    let (book, made) =
        make_device_key(&mut store, &KeyBook::default(), &here()).expect("a key is made");
    let opened = open_device_key(&mut store, &book, &here()).expect("it opens");
    assert_eq!(opened.public(), made.public());
}

#[test]
fn a_pair_that_has_a_key_kept_gets_no_other_and_the_provider_is_not_asked() {
    let book = book_with(&here(), 7, true);
    let mut store = store_with(&here(), 7, GOOD_FACTS);
    let result = make_device_key(&mut store, &book, &here());
    assert_eq!(result.err(), Some(Unavailable::AlreadyKept));
    assert!(store.calls.is_empty(), "not even a create is tried");
    assert_eq!(store.keys.len(), 1);
}

#[test]
fn a_key_the_provider_already_has_under_the_name_is_not_overwritten() {
    let mut store = store_with(&here(), 7, GOOD_FACTS);
    let result = make_device_key(&mut store, &KeyBook::default(), &here());
    assert_eq!(result.err(), Some(Unavailable::NameTaken));
    assert_eq!(
        store.keys.get(&here().reference()).map(|key| key.0),
        Some(7)
    );
    assert!(only_calls(&store, &here().reference()));
    assert!(
        !store
            .calls
            .iter()
            .any(|call| matches!(call, Call::Delete(_)))
    );
}

#[test]
fn a_key_made_with_facts_that_are_refused_is_deleted_and_not_kept() {
    let mut store = FakeStore::new();
    store.made_facts = ProviderFacts {
        provider: ProviderKind::Software,
        ..GOOD_FACTS
    };
    let book = KeyBook::default();
    let result = make_device_key(&mut store, &book, &here());
    assert_eq!(
        result.err(),
        Some(Unavailable::Refused(Refusal::NotHardware))
    );
    assert!(store.keys.is_empty(), "the refused key is deleted");
    assert_eq!(
        store.calls,
        vec![
            Call::Create(here().reference()),
            Call::Delete(here().reference())
        ]
    );
    assert!(book.find(&here()).is_none());
}

#[test]
fn a_provider_error_while_making_a_key_keeps_nothing() {
    let mut store = FakeStore::new();
    store.failure = Some(StoreFailure::Failed);
    let result = make_device_key(&mut store, &KeyBook::default(), &here());
    assert_eq!(result.err(), Some(Unavailable::Failed));
}

#[test]
fn two_pairs_each_make_and_open_their_own_key() {
    let mut store = FakeStore::new();
    let (book, first) = make_device_key(&mut store, &KeyBook::default(), &here())
        .ok()
        .unwrap();
    let (book, second) = make_device_key(&mut store, &book, &elsewhere())
        .ok()
        .unwrap();
    assert_ne!(first.public(), second.public());
    let opened = open_device_key(&mut store, &book, &elsewhere())
        .ok()
        .unwrap();
    assert_eq!(opened.public(), second.public());
}
