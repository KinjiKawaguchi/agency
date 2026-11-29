//! A key of small order is read nowhere (agency#1014): not as a key of its own, not in an org definition (an account,
//! a device, the root, the recovery, the sequencer, a unit's key), not in a request, and a signature for one is
//! never taken.
mod common;

use agency_proto::keys::is_refused_encoding;
use agency_proto::{AccountKey, PublicKey};
use common::weak_key_vectors::{text_of, NOT_CANONICAL, WEAK_ENCODINGS};
use common::*;
use serde_json::{json, Value};

fn weak() -> impl Iterator<Item = (&'static str, String)> {
    WEAK_ENCODINGS
        .iter()
        .map(|(what, hex)| (*what, text_of(hex)))
}

#[test]
fn every_weak_encoding_is_refused_as_a_key_and_found_as_weak() {
    for (what, text) in weak() {
        let refused = PublicKey::try_from(text.clone()).unwrap_err();
        assert!(refused.contains("weak"), "{what}: {refused}");
        assert!(is_refused_encoding(&text), "{what}");
    }
    let honest = AccountKey::from_seed([1; 32]).public().encoded();
    assert!(PublicKey::try_from(honest.clone()).is_ok());
    assert!(!is_refused_encoding(&honest));
    for other in ["", "not base64", "AAAA", "p256:AAAA"] {
        assert!(!is_refused_encoding(other), "{other:?} is no key at all");
    }
}

#[test]
fn a_point_written_with_a_y_that_is_not_reduced_is_not_read_as_a_second_text_of_a_key() {
    for (what, hex) in NOT_CANONICAL {
        let refused = PublicKey::try_from(text_of(hex)).unwrap_err();
        assert!(refused.contains("canonical"), "{what}: {refused}");
        assert!(
            is_refused_encoding(&text_of(hex)),
            "{what}: found in what a node kept"
        );
    }
}

/// `value` with each string equal to `from` replaced by `to`; how many it replaced.
fn replace_strings(value: &mut Value, from: &str, to: &str) -> usize {
    match value {
        Value::String(text) if text == from => {
            *text = to.to_owned();
            1
        }
        Value::Array(items) => items
            .iter_mut()
            .map(|one| replace_strings(one, from, to))
            .sum(),
        Value::Object(fields) => fields
            .values_mut()
            .map(|one| replace_strings(one, from, to))
            .sum(),
        _ => 0,
    }
}

#[test]
fn a_definition_a_request_and_a_join_that_hold_one_are_refused() {
    let root = AccountKey::from_seed([7; 32]);
    let honest = root.public().encoded();
    let org = genesis(&root);
    let definition = serde_json::to_value(&org.body).unwrap();
    assert!(serde_json::from_value::<agency_proto::OrgDefinition>(definition.clone()).is_ok());
    let signed = serde_json::to_value(&org).unwrap();
    assert!(serde_json::from_value::<agency_proto::org::SignedOrg>(signed.clone()).is_ok());
    for (what, text) in weak() {
        let mut changed = definition.clone();
        let replaced = replace_strings(&mut changed, &honest, &text);
        assert!(replaced >= 2, "the root key and the account's: {replaced}");
        assert!(
            serde_json::from_value::<agency_proto::OrgDefinition>(changed).is_err(),
            "{what}: a definition"
        );
        let mut changed = signed.clone();
        replace_strings(&mut changed, &honest, &text);
        assert!(
            serde_json::from_value::<agency_proto::org::SignedOrg>(changed).is_err(),
            "{what}: a signed version"
        );
        let request = json!({ "label": "Phone", "publicKey": text });
        assert!(
            serde_json::from_value::<agency_proto::client::DeviceRequestInput>(request).is_err(),
            "{what}: a request"
        );
    }
}
