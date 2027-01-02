//! An org's root key is its own, apart from the node's account key, and can be moved to a new key.
mod common;

use agency_core::departments;
use agency_core::orgs;
use agency_core::views::refresh;
use agency_core::ErrorKind;
use agency_proto::org::{Department, Root, SignedOrg};
use agency_proto::{Kind, OrgDefinition, Person, Signed};
use common::{alice, id, joined_bob, memory_runtime, node, Running};

fn current(running: &Running) -> SignedOrg {
    running.node.store().load_org(&id("acme")).unwrap().unwrap()
}

fn department(raw: &str) -> Department {
    Department {
        id: id(raw),
        label: raw.into(),
        parent: None,
        head: None,
    }
}

#[tokio::test]
async fn a_new_org_gets_a_root_key_of_its_own() {
    let (alice, _) = alice().await;
    let doc = current(&alice);
    let root = &doc.body.root.public_key;
    assert_ne!(root, &alice.node.key().public(), "not the account key");
    assert!(orgs::is_root(&alice.node, &doc));
    assert!(doc.verify(Kind::Org, root));
    let member = doc.body.member(&id("alice")).unwrap();
    assert_eq!(
        member.public_key,
        Some(alice.node.key().public()),
        "the member keeps the account key"
    );
    assert_eq!(
        alice.node.config().trusted_fingerprint(&id("acme")),
        Some(root.fingerprint().as_str())
    );
}

/// An org made the old way, with the account key as its root.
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
    running
        .node
        .update_config(|config| config.trust(id("legacy"), key.public().fingerprint()))
        .unwrap();
}

#[tokio::test]
async fn an_org_rooted_in_the_account_key_moves_to_a_key_of_its_own() {
    let running = node("alice", memory_runtime().0).await;
    org_with_the_account_key_as_root(&running);
    let legacy = id("legacy");
    let before = running.node.store().load_org(&legacy).unwrap().unwrap();
    assert!(
        orgs::is_root(&running.node, &before),
        "the account key is its root"
    );

    let rotated = orgs::rotate_root(&running.node, &legacy).unwrap();
    let new = rotated.body.root.public_key.clone();
    assert_ne!(new, running.node.key().public());
    assert!(
        rotated.verify(Kind::Org, &running.node.key().public()),
        "the version naming the new root is signed by the old one"
    );
    assert!(agency_proto::org::verify_successor(&before, &rotated).is_ok());
    assert_eq!(
        running.node.config().trusted_fingerprint(&legacy),
        Some(new.fingerprint().as_str())
    );

    let next = departments::add(&running.node, &legacy, department("ops")).unwrap();
    assert!(
        next.verify(Kind::Org, &new),
        "later versions are signed by the new root"
    );
    assert!(agency_proto::org::verify_successor(&rotated, &next).is_ok());

    let mut taken = OrgDefinition::successor_of(&next, running.node.now_text());
    taken.label = "Taken".into();
    let by_old: SignedOrg =
        Signed::sign(Kind::Org, taken, id("alice"), running.node.key()).unwrap();
    assert!(
        agency_proto::org::verify_successor(&next, &by_old).is_err(),
        "the account key, the old root, signs no later version"
    );
}

#[tokio::test]
async fn members_follow_a_rotation_and_the_old_root_signs_no_more() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let old = current(&alice).body.root.public_key;

    let rotated = orgs::rotate_root(&alice.node, &id("acme")).unwrap();
    let new = rotated.body.root.public_key.clone();
    use agency_core::ports::RootKeys;
    assert!(
        !alice.root_keys.holds(&id("acme"), &old),
        "the old key is forgotten"
    );
    assert!(alice.root_keys.holds(&id("acme"), &new));

    departments::add(&alice.node, &id("acme"), department("ops")).unwrap();
    refresh(&bob.node).await.unwrap();
    let seen = current(&bob);
    assert_eq!(
        seen.body.version,
        current(&alice).body.version,
        "bob caught up through the rotation"
    );
    assert_eq!(seen.body.root.public_key, new);
    assert_eq!(
        bob.node.config().trusted_fingerprint(&id("acme")),
        Some(new.fingerprint().as_str()),
        "bob's trust moved to the new root"
    );
}

#[tokio::test]
async fn a_refused_signature_writes_nothing() {
    let (alice, _) = alice().await;
    let before = current(&alice);
    alice.root_keys.refuse(true);
    let refused = departments::add(&alice.node, &id("acme"), department("ops")).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Forbidden);
    assert!(refused.message.contains("did not sign"), "{refused:?}");
    let rotation = orgs::rotate_root(&alice.node, &id("acme")).unwrap_err();
    assert_eq!(rotation.kind, ErrorKind::Forbidden);
    assert_eq!(
        current(&alice).digest(),
        before.digest(),
        "no version was written"
    );
    assert!(
        orgs::is_root(&alice.node, &current(&alice)),
        "a refused rotation keeps the current root"
    );
    alice.root_keys.refuse(false);
    departments::add(&alice.node, &id("acme"), department("ops")).unwrap();
}

/// Version 1 of org `acme`, rooted in `root`, kept by `running` as an org it trusts.
fn kept_genesis(running: &Running, root: &agency_proto::AccountKey) -> SignedOrg {
    let body = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), root.public()),
        running.node.now_text(),
    )
    .with_people(vec![Person::new(
        id("alice"),
        "Alice",
        id("alice"),
        agency_proto::AccountKey::from_seed([3; 32]).public(),
    )]);
    let doc = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    running.node.store().save_org(&doc).unwrap();
    running
        .node
        .update_config(|config| config.trust(id("acme"), root.public().fingerprint()))
        .unwrap();
    doc
}

fn naming(
    previous: &SignedOrg,
    root: &agency_proto::AccountKey,
    by: &agency_proto::AccountKey,
) -> SignedOrg {
    let mut body = OrgDefinition::successor_of(previous, previous.body.at.clone());
    body.root.public_key = root.public();
    Signed::sign(Kind::Org, body, id("alice"), by).unwrap()
}

fn trusted(running: &Running) -> String {
    running
        .node
        .config()
        .trusted_fingerprint(&id("acme"))
        .unwrap()
        .to_owned()
}

#[tokio::test]
async fn a_node_takes_one_rotation_signed_by_the_old_root_and_nothing_else() {
    let carol = node("carol", memory_runtime().0).await;
    let (old, new, other) = (
        agency_proto::AccountKey::from_seed([0x11; 32]),
        agency_proto::AccountKey::from_seed([0x22; 32]),
        agency_proto::AccountKey::from_seed([0x33; 32]),
    );
    let v1 = kept_genesis(&carol, &old);

    let by_new = naming(&v1, &new, &new);
    assert!(
        orgs::receive(&carol.node, by_new).await.is_err(),
        "a naming version signed by the new key"
    );
    assert_eq!(
        trusted(&carol),
        old.public().fingerprint(),
        "the trust did not move"
    );
    assert_eq!(current(&carol).digest(), v1.digest());

    let v2 = naming(&v1, &new, &old);
    assert!(
        v2.verify(Kind::Org, &old.public()),
        "v2 is signed by the old root"
    );
    assert_eq!(
        current(&carol).body.root.public_key,
        old.public(),
        "the copy is rooted in the old key"
    );
    orgs::receive(&carol.node, v2.clone()).await.unwrap();
    assert_eq!(trusted(&carol), new.public().fingerprint());
    orgs::receive(&carol.node, v2.clone()).await.unwrap();
    assert_eq!(
        current(&carol).digest(),
        v2.digest(),
        "a replay of the same version changes nothing"
    );

    let fork = naming(&v1, &other, &old);
    let refused = orgs::receive(&carol.node, fork).await.unwrap_err();
    // Refused like anything not signed by the copy's root: after the rotation the old key is not it, so
    // whoever signs with it (a stolen old key, too) learns nothing, not even the version kept here.
    assert_eq!(
        refused.kind,
        ErrorKind::NotFound,
        "a second v2 naming another root, signed by the old key"
    );
    assert_eq!(trusted(&carol), new.public().fingerprint());

    let mut v3 = OrgDefinition::successor_of(&v2, v2.body.at.clone());
    v3.label = "Acme Inc".into();
    let by_old = Signed::sign(Kind::Org, v3.clone(), id("alice"), &old).unwrap();
    assert!(
        orgs::receive(&carol.node, by_old).await.is_err(),
        "the old root signs no v3"
    );
    assert_eq!(current(&carol).digest(), v2.digest());
    let by_new_root = Signed::sign(Kind::Org, v3, id("alice"), &new).unwrap();
    orgs::receive(&carol.node, by_new_root).await.unwrap();
    assert_eq!(current(&carol).body.label, "Acme Inc");
}

#[tokio::test]
async fn the_presence_prompt_names_what_the_version_changes() {
    let (alice, _) = alice().await;
    alice.root_keys.ask_presence(true);
    departments::add(&alice.node, &id("acme"), department("ops")).unwrap();
    agency_core::recovery::add(
        &alice.node,
        &id("acme"),
        agency_proto::AccountKey::from_seed([0x51; 32]).public(),
    )
    .unwrap();
    orgs::rotate_root(&alice.node, &id("acme")).unwrap();
    let prompts = alice.root_keys.prompts();
    assert_eq!(
        prompts,
        [
            "acme: add department ops (\"ops\")",
            "acme: add a recovery key",
            "acme: move the root to a new key",
        ],
        "{prompts:?}"
    );
}

#[tokio::test]
async fn the_prompt_names_a_key_swap_a_role_and_counts_what_it_does_not_name() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let _ = bob;
    alice.root_keys.ask_presence(true);
    let other = agency_proto::AccountKey::from_seed([0x52; 32]).public();
    orgs::amend(&alice.node, &id("acme"), |body| {
        let member = body
            .people
            .iter_mut()
            .find(|one| one.id == id("bob"))
            .unwrap();
        member.public_key = Some(other.clone());
        member.role = agency_proto::Role::Answerer;
        Ok(())
    })
    .unwrap();
    orgs::amend(&alice.node, &id("acme"), |body| {
        for raw in ["a", "b", "c", "d", "e"] {
            body.departments_mut().push(department(raw));
        }
        Ok(())
    })
    .unwrap();
    let prompts = alice.root_keys.prompts();
    assert_eq!(
        prompts[0],
        "acme: replace the key of member bob, make bob an answerer"
    );
    assert_eq!(
        prompts[1],
        "acme: add department a (\"a\"), add department b (\"b\"), add department c (\"c\"), add department d (\"d\"), and 1 other changes: department"
    );
}

#[tokio::test]
async fn a_custody_hold_is_not_signed_with_an_account_key_root_even_where_the_keychain_asks_presence(
) {
    let running = node("alice", memory_runtime().0).await;
    org_with_the_account_key_as_root(&running);
    running.root_keys.ask_presence(true);
    let phone = agency_proto::AccountKey::generate();
    let now = agency_proto::Timestamp::parse(&running.node.now_text()).unwrap();
    let device = agency_proto::Device::new(
        phone.public().device_id(),
        "iPhone".into(),
        phone.public(),
        now.clone(),
    )
    .with_custody(agency_proto::Custody::Hardware);
    let change = agency_proto::DeviceChange {
        org: id("legacy"),
        account: id("alice"),
        op: agency_proto::DeviceOp::Add {
            device: Box::new(device),
        },
        at: now,
    };
    let signed = Signed::sign(Kind::Device, change, id("alice"), running.node.key()).unwrap();
    let result = agency_core::devices::submit_device_change(&running.node, signed)
        .await
        .unwrap();
    assert_eq!(
        result.outcome,
        agency_proto::client::DeviceChangeOutcome::Pending,
        "{result:?}"
    );
    let ids: Vec<String> = agency_core::pending_root::waiting(&running.node)
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect();
    let run = agency_core::pending_root::sign_held(&running.node, &id("legacy"), &ids)
        .await
        .unwrap();
    assert!(
        run.signed.is_empty(),
        "the account key signs without the keychain's prompt"
    );
    assert_eq!(run.waiting.len(), 1);
    assert!(running.root_keys.prompts().is_empty());
}
