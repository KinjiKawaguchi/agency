//! A root's node whose root key is kept under a passphrase never signs because someone else asked: the key asks at each
//! signing, so the node holds the change for `agency root-sign`, as it does for a key that asks for presence, while a
//! root key that asks nothing keeps signing at once.
mod common;

use agency_core::devices::{add_device, Added};
use agency_core::orgs;
use agency_core::pending_root::{self, sign_held};
use agency_proto::client::DeviceChangeOutcome;
use agency_proto::AccountKey;
use common::{alice, id, joined_bob};

async fn bob_asks_for_a_device(
    alice: &common::Running,
    bob: &common::Running,
) -> Vec<(agency_proto::Id, Added)> {
    let _ = alice;
    let key = AccountKey::generate();
    add_device(&bob.node, "Laptop", &key.public(), None).await
}

fn version(alice: &common::Running) -> u64 {
    alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .body
        .version
}

#[tokio::test]
async fn a_change_waits_for_root_sign_when_the_root_key_asks_for_a_passphrase() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    alice.root_keys.seal_new_keys(true);
    orgs::rotate_root(&alice.node, &id("acme")).unwrap();
    let before = version(&alice);
    assert!(
        alice.root_keys.prompts().is_empty(),
        "the rotation is signed by the old key"
    );

    let added = bob_asks_for_a_device(&alice, &bob).await;
    assert!(
        matches!(&added[..], [(_, Added::Done(result))] if result.outcome == DeviceChangeOutcome::Pending),
        "{added:?}"
    );
    assert!(
        alice.root_keys.prompts().is_empty(),
        "nobody else makes the question appear"
    );
    assert_eq!(version(&alice), before, "nothing was signed");
    assert_eq!(pending_root::waiting(&alice.node).unwrap().len(), 1);

    let held: Vec<String> = pending_root::waiting(&alice.node)
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect();
    let run = sign_held(&alice.node, &id("acme"), &held).await.unwrap();
    assert_eq!(run.signed.len(), 1);
    assert_eq!(
        alice.root_keys.prompts().len(),
        1,
        "one question for the run"
    );
    assert_eq!(version(&alice), before + 1);
}

#[tokio::test]
async fn a_root_key_that_asks_nothing_signs_a_change_at_once() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    orgs::rotate_root(&alice.node, &id("acme")).unwrap();
    let before = version(&alice);
    let added = bob_asks_for_a_device(&alice, &bob).await;
    assert!(
        matches!(&added[..], [(_, Added::Done(result))] if result.outcome != DeviceChangeOutcome::Pending),
        "{added:?}"
    );
    assert_eq!(version(&alice), before + 1);
    assert!(pending_root::waiting(&alice.node).unwrap().is_empty());
}
