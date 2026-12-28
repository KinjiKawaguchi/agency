//! An org that is no longer used is forgotten on its root's node: refused while a team or another member keeps it in
//! use, refused when the root key does not confirm, and otherwise moved into a dated archive, keys included, so that the
//! node lists it nowhere.
mod common;

use agency_core::{client, orgs, pending_root, ErrorKind};
use agency_proto::org::{Person, SignedOrg};
use agency_proto::{AccountKey, Custody, Device, DeviceChange, DeviceOp, Kind, Signed, Timestamp};
use common::{alice, id, Running};
use std::path::Path;

fn old_org(alice: &Running) -> SignedOrg {
    orgs::create(&alice.node, id("old"), "Old".into()).unwrap()
}

fn listed(alice: &Running) -> Vec<String> {
    let me = client::me(&alice.node).unwrap();
    me.orgs.iter().map(|org| org.id.to_string()).collect()
}

#[tokio::test]
async fn an_unused_org_moves_into_the_archive_and_is_listed_nowhere() {
    let (alice, _) = alice().await;
    let doc = old_org(&alice);
    let root = doc.body.root.public_key.clone();
    assert!(listed(&alice).contains(&"old".to_owned()));
    alice.root_keys.ask_presence(true);

    let forgotten = orgs::forget(&alice.node, &id("old")).unwrap();

    let archive = Path::new(&forgotten.archive);
    let name = archive.file_name().unwrap().to_string_lossy().into_owned();
    assert!(
        name.ends_with("-old"),
        "the archive is dated and named for the org: {name}"
    );
    assert!(archive.join("orgs/old.json").is_file());
    assert!(
        archive.join("orgs/old.history/000001.json").is_file(),
        "its history too"
    );
    assert!(alice.node.store().load_org(&id("old")).unwrap().is_none());
    assert_eq!(
        listed(&alice),
        vec!["acme".to_owned()],
        "the apps' next read lists it no more"
    );
    assert!(!alice.node.config().is_trusted(&id("old")));
    assert_eq!(
        alice.root_keys.archived(),
        vec![(name, root.clone())],
        "its root key is archived"
    );
    assert_eq!(forgotten.keys.len(), 1);
    assert!(forgotten.keys[0].outcome.is_ok(), "{:?}", forgotten.keys);
    assert!(
        alice
            .root_keys
            .prompts()
            .iter()
            .any(|one| one.contains("forget org old")),
        "the root key's check says what it confirms: {:?}",
        alice.root_keys.prompts()
    );
    assert!(
        alice.node.store().load_org(&id("acme")).unwrap().is_some(),
        "another org stays"
    );

    let again = orgs::create(&alice.node, id("old"), "Old again".into()).unwrap();
    assert_eq!(again.body.version, 1, "the id is free for a new org");
}

#[tokio::test]
async fn an_org_with_a_team_is_refused_and_the_team_is_named() {
    let (alice, _) = alice().await;
    let refused = orgs::forget(&alice.node, &id("acme")).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict);
    let url = alice.node.config().url;
    assert!(
        refused.message.contains(&format!("team app on {url}")),
        "{refused:?}"
    );
    assert!(
        refused
            .message
            .contains("team app in this node's config.json"),
        "{refused:?}"
    );
    assert!(
        alice.node.store().load_org(&id("acme")).unwrap().is_some(),
        "nothing moved"
    );
    assert!(alice.root_keys.archived().is_empty());
}

#[tokio::test]
async fn an_org_with_another_member_is_refused_and_the_member_is_named() {
    let (alice, _) = alice().await;
    old_org(&alice);
    let bob = AccountKey::from_seed([7; 32]).public();
    orgs::amend(&alice.node, &id("old"), |body| {
        body.people
            .push(Person::new(id("bob"), "Bob", id("bob"), bob));
        Ok(())
    })
    .unwrap();

    let refused = orgs::forget(&alice.node, &id("old")).unwrap_err();

    assert_eq!(refused.kind, ErrorKind::Conflict);
    assert!(refused.message.contains("member bob (Bob)"), "{refused:?}");
    assert!(
        !refused.message.contains("member alice"),
        "the root's person keeps nothing: {refused:?}"
    );
    assert!(alice.node.store().load_org(&id("old")).unwrap().is_some());
    assert!(alice.root_keys.archived().is_empty());
}

#[tokio::test]
async fn a_root_key_that_does_not_confirm_moves_nothing() {
    let (alice, _) = alice().await;
    old_org(&alice);
    alice.root_keys.refuse(true);

    let refused = orgs::forget(&alice.node, &id("old")).unwrap_err();

    assert_eq!(refused.kind, ErrorKind::Forbidden);
    assert!(refused.message.contains("did not confirm"), "{refused:?}");
    assert!(alice.node.store().load_org(&id("old")).unwrap().is_some());
    assert!(alice.node.config().is_trusted(&id("old")));
    assert!(alice.root_keys.archived().is_empty());
}

#[tokio::test]
async fn an_org_this_node_is_not_the_root_of_is_refused() {
    let (alice, _) = alice().await;
    let bob = common::joined_bob(&alice).await;
    let refused = orgs::forget(&bob.node, &id("acme")).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Forbidden);
    assert!(bob.node.store().load_org(&id("acme")).unwrap().is_some());
}

/// Holds for the root's signature an add of a hardware key to alice's devices in `org`, signed by her account.
async fn hold_a_device_add(alice: &Running, org: &str) {
    let key = AccountKey::generate();
    let now = Timestamp::parse(&alice.node.now_text()).unwrap();
    let device = Device::new(
        key.public().device_id(),
        "Phone".into(),
        key.public(),
        now.clone(),
    )
    .with_custody(Custody::Hardware);
    let change = DeviceChange {
        org: id(org),
        account: id("alice"),
        op: DeviceOp::Add {
            device: Box::new(device),
        },
        at: now,
    };
    let signed = Signed::sign(Kind::Device, change, id("alice"), alice.node.key()).unwrap();
    agency_core::devices::submit_device_change(&alice.node, signed)
        .await
        .unwrap();
    let held = pending_root::waiting(&alice.node).unwrap();
    assert!(
        held.iter().any(|one| one.org == id(org)),
        "held in {org}: {held:?}"
    );
}

#[tokio::test]
async fn a_change_held_for_the_roots_signature_keeps_its_org_in_use() {
    let (alice, _) = alice().await;
    old_org(&alice);
    hold_a_device_add(&alice, "old").await;
    let refused = orgs::forget(&alice.node, &id("old")).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict);
    assert!(
        refused
            .message
            .contains("a change held for the root's signature"),
        "{refused:?}"
    );
}

#[tokio::test]
async fn a_change_held_in_another_org_does_not_keep_this_one_in_use() {
    let (alice, _) = alice().await;
    old_org(&alice);
    hold_a_device_add(&alice, "acme").await;
    alice.root_keys.ask_presence(true);
    orgs::forget(&alice.node, &id("old")).expect("acme's held change keeps acme only");
}
