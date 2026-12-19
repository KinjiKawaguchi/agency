//! The key a node proves its calls that change a team's work with (agency#5114): its own account key, as the harness
//! pins it, and none where an org's root is that key.
mod common;

use agency_node::runtime_proof::key_to_pin;
use agency_proto::org::Root;
use agency_proto::{Kind, OrgDefinition, Person, PublicKey, Signed};
use common::{alice, id, memory_runtime, node, Running};

fn org_with_the_account_key_as_root(running: &Running) {
    let key = running.node.key();
    let me = Person::new(id("alice"), "Alice", id("alice"), key.public());
    let body = OrgDefinition::new(
        id("legacy"),
        "Legacy".into(),
        Root::new(id("alice"), key.public()),
        running.node.now_text(),
    )
    .with_people(vec![me]);
    let doc = Signed::sign(Kind::Org, body, id("alice"), key).unwrap();
    running.node.store().save_org(&doc).unwrap();
}

#[tokio::test]
async fn the_key_to_pin_is_the_account_key_as_the_harness_reads_it() {
    let (alice, _) = alice().await;
    let pinned = key_to_pin(&alice.node).unwrap();
    assert_eq!(pinned, alice.node.key().public().encoded());
    let parsed = PublicKey::try_from(pinned).unwrap();
    assert_eq!(parsed, alice.node.key().public());
    assert!(parsed.is_ed25519());
}

#[tokio::test]
async fn an_org_rooted_in_the_account_key_leaves_no_key_to_pin() {
    let running = node("alice", memory_runtime().0).await;
    org_with_the_account_key_as_root(&running);
    let error = key_to_pin(&running.node).unwrap_err().to_string();
    assert!(error.contains("legacy"), "{error}");
    assert!(error.contains("root-rotate"), "{error}");
}
