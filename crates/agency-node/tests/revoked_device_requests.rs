//! A device that asks to be added with a key an org has revoked: a removed device's key never comes back, so the
//! node refuses the request with its own code before it shows anyone a pairing code for it.
mod common;

use agency_core::devices::{pending_requests, request_device_as};
use agency_core::guests::{Caller, Guest};
use agency_core::{ErrorKind, Node};
use agency_proto::client::{DeviceRequestInput, RequestVia};
use agency_proto::refusal::RefusalCode;
use agency_proto::{AccountKey, PublicKey};
use common::{alice, body, id, post, TOKEN};
use proptest::prelude::*;
use serde_json::json;

fn input(key: &PublicKey) -> DeviceRequestInput {
    DeviceRequestInput {
        label: "Laptop".into(),
        public_key: key.clone(),
        custody: None,
    }
}

fn ask(node: &Node, caller: &Caller, key: &PublicKey) -> agency_core::Result<()> {
    request_device_as(node, caller, input(key), Some(RequestVia::Local), None).map(|_| ())
}

/// Puts `keys` in acme's revoked list, as removing their devices does.
fn revoke(node: &Node, keys: &[PublicKey]) {
    agency_core::orgs::amend(node, &id("acme"), |definition| {
        definition.revoked.extend(keys.iter().cloned());
        Ok(())
    })
    .unwrap();
}

fn is_pending(node: &Node, key: &PublicKey) -> bool {
    pending_requests(node)
        .unwrap()
        .iter()
        .any(|one| &one.public_key == key)
}

#[tokio::test]
async fn a_revoked_key_is_refused_with_its_code_and_no_request_is_kept() {
    let (alice, _) = alice().await;
    let (removed, fresh) = (
        AccountKey::generate().public(),
        AccountKey::generate().public(),
    );
    revoke(&alice.node, std::slice::from_ref(&removed));

    let error = ask(&alice.node, &Caller::Owner, &removed).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
    assert_eq!(error.code, Some(RefusalCode::DeviceKeyRevoked));
    assert!(
        !is_pending(&alice.node, &removed),
        "no pairing code is shown for it"
    );

    ask(&alice.node, &Caller::Owner, &fresh).unwrap();
    assert!(is_pending(&alice.node, &fresh), "a new key asks as before");
}

#[tokio::test]
async fn a_guest_asking_with_a_key_its_org_revoked_is_refused() {
    let (alice, _) = alice().await;
    let removed = AccountKey::generate().public();
    revoke(&alice.node, std::slice::from_ref(&removed));
    let guest = Caller::Guest(Guest::new("bob@example.com", id("acme"), id("bob")));
    let error = ask(&alice.node, &guest, &removed).unwrap_err();
    assert_eq!(error.code, Some(RefusalCode::DeviceKeyRevoked));
}

#[tokio::test]
async fn the_client_api_answers_409_with_the_code_for_a_revoked_key() {
    let (alice, _) = alice().await;
    let removed = AccountKey::generate();
    revoke(&alice.node, &[removed.public()]);
    let (status, refusal) = body(
        post(
            &alice,
            "/api/devices/requests",
            &json!({ "label": "Laptop", "publicKey": removed.public().encoded() }),
        )
        .header("x-agency-token", TOKEN)
        .send()
        .await
        .unwrap(),
    )
    .await;
    assert_eq!(status, 409, "{refusal}");
    assert_eq!(refusal["code"], "deviceKeyRevoked");
    let words = refusal["error"].as_str().unwrap();
    assert!(
        words.contains("removed from acme") && words.contains("make a new key"),
        "{refusal}"
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]
    /// Of any keys, some revoked in the org: a request is refused, with the revoked-key code, exactly when its key is
    /// revoked, and only the others wait to be added.
    #[test]
    fn a_request_is_refused_exactly_when_its_key_is_revoked(revoked in proptest::collection::vec(any::<bool>(), 1..6)) {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let (alice, _) = alice().await;
            let keys: Vec<PublicKey> = revoked.iter().map(|_| AccountKey::generate().public()).collect();
            let removed: Vec<PublicKey> = keys.iter().zip(&revoked).filter(|(_, is)| **is).map(|(key, _)| key.clone()).collect();
            revoke(&alice.node, &removed);
            for (key, is_revoked) in keys.iter().zip(&revoked) {
                let answer = ask(&alice.node, &Caller::Owner, key);
                prop_assert_eq!(answer.as_ref().err().and_then(|error| error.code), is_revoked.then_some(RefusalCode::DeviceKeyRevoked));
                prop_assert_eq!(is_pending(&alice.node, key), !is_revoked);
            }
            Ok(())
        })?;
    }
}
