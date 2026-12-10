//! A message is signed by the device key of one sign-in, as the device that key names: the signer is made from the key
//! and only for the origin and account the sign-in's token is kept under, never from values a caller gives, so the
//! account in the message, the device that signs it and the key that verifies it cannot disagree with each other or with
//! the sign-in the post goes through.
mod support;

use agency_proto::conversation_answers::SignedMessageInput;
use desktop_decide::{
    DeviceKey, KeyBook, KeyScope, MessageTarget, NotAnAccountId, NotForThisSignIn, Provider,
    complete_message, make_device_key, message_body, prepare_message,
};
use proptest::prelude::*;
use support::{FakeStore, envelope_id, id, public, signing_key};

const NODE: &str = "https://node.example";

/// The key of alice on `NODE`, as the app makes it (the fake store gives the test key 100).
fn alices_key() -> DeviceKey<support::RecordingProvider> {
    let scope = KeyScope::new(NODE, id("alice"));
    let (_, key) = make_device_key(&mut FakeStore::new(), &KeyBook::default(), &scope)
        .unwrap_or_else(|refused| panic!("a key is made: {refused:?}"));
    key
}

fn target() -> MessageTarget {
    MessageTarget {
        org: id("acme"),
        team: id("app"),
        talk_with: "lead".to_owned(),
    }
}

#[test]
fn the_signer_is_the_key_s_own_account_device_and_key() {
    let signer = alices_key().signer_for_sign_in(NODE, "alice").unwrap();
    let key = public(&signing_key(100));
    assert_eq!(signer.account, id("alice"));
    assert_eq!(signer.device, key.device_id());
    assert_eq!(signer.key, key);
}

#[test]
fn a_signed_message_is_the_accounts_own_and_verifies_with_the_key_that_signed_it() {
    let mut key = alices_key();
    let signer = key.signer_for_sign_in(NODE, "alice").unwrap();
    let prepared = prepare_message(&target(), "hello", &signer, envelope_id(1)).unwrap();
    let outcome = key.sign(&prepared.sign_request());
    let signed = complete_message(prepared, outcome).expect("the key's own signature verifies");
    let body: SignedMessageInput = serde_json::from_slice(&message_body(signed)).unwrap();
    assert_eq!(body.message.body.account, id("alice"));
    assert_eq!(body.message.signer, public(&signing_key(100)).device_id());
}

#[test]
fn an_account_that_is_no_identifier_names_no_pair_and_no_signer() {
    for account in ["Alice", "a/b", "-a", "a_b", "", &"a".repeat(41)] {
        assert_eq!(KeyScope::of_sign_in(NODE, account), Err(NotAnAccountId));
        assert_eq!(
            alices_key().signer_for_sign_in(NODE, account).err(),
            Some(NotForThisSignIn),
            "{account:?}"
        );
    }
}

#[test]
fn a_sign_in_names_the_pair_its_token_is_kept_under() {
    assert_eq!(
        KeyScope::of_sign_in(NODE, "alice"),
        Ok(KeyScope::new(NODE, id("alice")))
    );
    assert_eq!(
        KeyScope::of_sign_in(NODE, "alice").unwrap().account(),
        &id("alice")
    );
}

fn origin() -> impl Strategy<Value = String> {
    prop::sample::select(vec![
        "https://node.example",
        "https://node.example:8443",
        "https://other.example",
        "http://127.0.0.1:7600",
    ])
    .prop_map(str::to_owned)
}

fn account() -> impl Strategy<Value = String> {
    prop::sample::select(vec!["alice", "bob", "alice-2", "carol", "Alice", "a b"])
        .prop_map(str::to_owned)
}

proptest! {
    /// Whatever sign-in is asked for, a signer exists exactly when it is the pair the key was made for, and then it is
    /// the key's own.
    #[test]
    fn a_key_signs_for_the_pair_it_was_made_for_and_for_no_other(
        origin in origin(),
        account in account(),
    ) {
        let key = alices_key();
        let is_its_pair = origin == NODE && account == "alice";
        match key.signer_for_sign_in(&origin, &account) {
            Ok(signer) => {
                prop_assert!(is_its_pair);
                prop_assert_eq!(&signer.key, key.public());
                prop_assert_eq!(signer.account, id("alice"));
            }
            Err(NotForThisSignIn) => prop_assert!(!is_its_pair),
        }
    }
}
