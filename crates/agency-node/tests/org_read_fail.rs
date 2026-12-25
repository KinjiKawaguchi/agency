//! The org's definition (`orgs/<org>.json`) is read whole or the read fails (agency#2905): a definition the node keeps
//! and cannot read is never taken for an org it is not in. What decides on it does not decide, what shows it says
//! why, and a version another node sends is judged as against no copy, which only the root key the node trusts passes.
mod common;

use agency_core::agent_keys::mapping_here;
use agency_core::orgs;
use agency_proto::org::TeamPlace;
use agency_proto::{AccountKey, Kind, Signed};
use common::{alice, id, joined_bob, Running};
use std::path::PathBuf;

const BROKEN: &str = "{ not a definition";

fn definition(running: &Running) -> PathBuf {
    running.data_dir().join("orgs").join("acme.json")
}

fn break_definition(running: &Running) {
    std::fs::write(definition(running), BROKEN).unwrap();
}

fn is_kept(running: &Running) -> bool {
    std::fs::read_to_string(definition(running)).unwrap() == BROKEN
}

fn names_the_file(message: &str) {
    assert!(
        message.contains("orgs/acme.json of this node could not be read"),
        "{message}"
    );
    assert!(
        !message.contains("not a definition"),
        "nothing it holds: {message}"
    );
}

#[tokio::test]
async fn what_decides_on_the_definition_fails_and_a_team_of_the_org_is_not_served() {
    let (alice, _) = alice().await;
    assert!(alice.node.hosted(&id("acme"), &id("app")).is_some());
    break_definition(&alice);

    names_the_file(
        &alice
            .node
            .store()
            .load_org(&id("acme"))
            .unwrap_err()
            .message,
    );
    assert!(
        alice.node.hosted(&id("acme"), &id("app")).is_none(),
        "whether the org still lists the team is not known"
    );
    let mapping = mapping_here(&alice.node, &id("acme"), &id("app"), "claude");
    names_the_file(&mapping.unwrap_err().message);
    names_the_file(&alice.node.root_key_asks(&id("acme")).unwrap_err().message);
    for checked in [
        orgs::unknown_addressees(&alice.node).map(|_| ()),
        orgs::addressees_that_sign_nothing(&alice.node).map(|_| ()),
        orgs::teams_owned_by_node_accounts(&alice.node).map(|_| ()),
        orgs::misplaced_teams(&alice.node).map(|_| ()),
    ] {
        names_the_file(&checked.unwrap_err().message);
    }
    let error = orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id("web"), "Web", alice.url()),
    )
    .unwrap_err();
    names_the_file(&error.message);
    assert!(is_kept(&alice), "nothing was written over it");
}

#[tokio::test]
async fn status_says_what_cannot_be_told() {
    let (alice, _) = alice().await;
    break_definition(&alice);
    let output = common::agency_in(&alice.data_dir())
        .arg("status")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    for what in [
        "whether the owner's messages to its agents are on could not be told: orgs/acme.json",
        "where the teams run here could not be told: orgs/acme.json",
        "whom the teams' people entries name could not be told: orgs/acme.json",
    ] {
        assert!(said.contains(what), "{what}: {said}");
    }
    assert!(is_kept(&alice));
}

/// alice adds the teams `names`, each in a version of its own, and bob's node takes each: their numbers.
async fn versions_taken(alice: &Running, bob: &Running, names: &[&str]) -> Vec<u64> {
    let mut numbers = vec![];
    for &name in names {
        orgs::add_team(
            &alice.node,
            &id("acme"),
            TeamPlace::new(id(name), name, alice.url()),
        )
        .unwrap();
        let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
        numbers.push(doc.body.version);
        orgs::receive(&bob.node, doc).await.unwrap();
    }
    numbers
}

fn version_of(alice: &Running, version: u64) -> agency_proto::org::SignedOrg {
    alice
        .node
        .store()
        .load_org_version(&id("acme"), version)
        .unwrap()
        .unwrap()
}

/// (a) bob's copy cannot be read: the next version, which the root key bob's node trusts signed, is taken over it.
/// It is the way back from a copy that cannot be read.
#[tokio::test]
async fn a_version_the_trusted_root_key_signed_is_taken_over_a_copy_that_cannot_be_read() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    versions_taken(&alice, &bob, &["web"]).await;
    orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id("ops"), "ops", alice.url()),
    )
    .unwrap();
    let next = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    break_definition(&bob);
    orgs::receive(&bob.node, next.clone()).await.unwrap();
    let taken = bob.node.store().load_org(&id("acme")).unwrap().unwrap();
    assert_eq!(
        taken.digest(),
        next.digest(),
        "bob's node reads its copy again"
    );
}

/// (c) bob's copy cannot be read: a version older than the last one bob's node kept is refused, though the root key
/// it trusts signed it, and the copy is not written over.
#[tokio::test]
async fn an_older_version_than_the_last_kept_is_refused_over_a_copy_that_cannot_be_read() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let numbers = versions_taken(&alice, &bob, &["web", "ops"]).await;
    let older = version_of(&alice, numbers[0]);
    break_definition(&bob);
    for sent in [
        orgs::receive(&bob.node, older.clone()).await,
        orgs::receive_posted(&bob.node, older).await,
    ] {
        let error = sent.unwrap_err();
        assert_eq!(
            error.kind,
            agency_core::ErrorKind::Conflict,
            "{}",
            error.message
        );
        assert!(
            error.message.contains("has a version of acme after"),
            "{}",
            error.message
        );
    }
    assert!(is_kept(&bob), "the copy was not written over");
}

/// (b) bob's copy cannot be read: a version signed by a key other than the root key bob's node trusts is refused, as
/// it is for an org bob's node keeps no copy of, and the copy is not written over.
#[tokio::test]
async fn a_version_sent_over_a_copy_that_cannot_be_read_needs_the_root_key_the_node_trusts() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let current = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let mallory = AccountKey::generate();
    let mut body = current.body.clone();
    body.version += 1;
    body.root.public_key = mallory.public();
    let forged = Signed::sign(Kind::Org, body, current.signer.clone(), &mallory).unwrap();
    break_definition(&bob);
    for sent in [
        orgs::receive(&bob.node, forged.clone()).await,
        orgs::receive_posted(&bob.node, forged).await,
    ] {
        let error = sent.unwrap_err();
        let why = error.reason.map(|reason| reason.text).unwrap_or_default();
        assert!(
            why.contains("not signed by the root key this node trusts"),
            "{why}"
        );
    }
    assert!(is_kept(&bob), "the copy was not written over");
}

/// A node that keeps a definition of `acme` it cannot read does not make a new org `acme` over it.
#[tokio::test]
async fn an_org_is_not_made_over_a_definition_that_cannot_be_read() {
    let carol = common::node("carol", common::memory_runtime().0).await;
    std::fs::create_dir_all(definition(&carol).parent().unwrap()).unwrap();
    break_definition(&carol);
    let error = orgs::create(&carol.node, id("acme"), "Acme".into()).unwrap_err();
    names_the_file(&error.message);
    assert!(is_kept(&carol));
}
