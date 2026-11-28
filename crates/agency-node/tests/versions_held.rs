//! The node that serves never waits on the lock of an org's versions (agency#794, RED-38): a command of the CLI may
//! hold it across the owner's presence prompt, so a join, a device change or a version from another node is
//! answered 503 at once, and every other request goes on. A joiner that gave up waiting while the root added it
//! asks again and is answered with the version that added it.
mod common;

use agency_adapters::files::DataDir;
use agency_core::invites::{accept_join, invite, join, Joined};
use agency_core::ports::OrgStore;
use agency_proto::invite::{Invite, JoinRequest};
use agency_proto::org::Role;
use agency_proto::root_change::RootAnswer;
use agency_proto::signed::{Kind, Signed};
use agency_proto::Id;
use common::{alice, id, memory_runtime, node, Running};
use std::time::{Duration, Instant};

fn acme() -> Id {
    id("acme")
}

/// The lock a command of the CLI takes: another open file of the same lock, so the node's own try is refused.
fn held_by_a_command(alice: &Running) -> Box<dyn Send> {
    DataDir::new(alice.data_dir())
        .lock_versions(&acme(), true)
        .unwrap()
        .expect("the command takes it")
}

// More than one thread, so that a node that blocked a thread on the lock still lets the timeout below fire.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_join_while_a_command_holds_the_versions_is_refused_at_once_and_reads_go_on() {
    let (alice, _) = alice().await;
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let bob = node("bob", memory_runtime().0).await;
    let held = held_by_a_command(&alice);

    let started = Instant::now();
    // Bounded, so that a node that waited on the lock again fails this test instead of hanging it.
    let refused = tokio::time::timeout(
        Duration::from_secs(5),
        join(&bob.node, &link, |definition| definition.label == "Acme"),
    )
    .await
    .expect("the join is answered while the command holds the lock");
    assert!(refused.is_err(), "{refused:?}");
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "answered at once, not after the command: {:?}",
        started.elapsed()
    );

    let started = Instant::now();
    let me = common::get(&alice, "/api/me")
        .timeout(Duration::from_secs(1))
        .send()
        .await
        .expect("a read is answered while the command holds the lock");
    assert!(me.status().is_success(), "{}", me.status());
    assert!(started.elapsed() < Duration::from_secs(1));

    drop(held);
    let joined = join(&bob.node, &link, |definition| definition.label == "Acme")
        .await
        .unwrap();
    assert!(
        matches!(joined, Joined::Member(_)),
        "and it joins once the command is done"
    );
}

// More than one thread, and the receive in a task of its own, so that a node that blocked on the lock fails the
// test at the timeout instead of hanging it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_version_another_node_sends_while_a_command_holds_the_versions_is_answered_503() {
    let (alice, _) = alice().await;
    let current = alice.node.store().load_org(&acme()).unwrap();
    let held = held_by_a_command(&alice);
    let node = alice.node.clone();
    let receiving = tokio::spawn(async move { agency_core::orgs::receive(&node, current).await });
    let refused = tokio::time::timeout(Duration::from_secs(5), receiving)
        .await
        .expect("answered while the command holds the lock")
        .unwrap()
        .unwrap_err();
    assert_eq!(
        refused.kind,
        agency_core::ErrorKind::Unavailable,
        "{refused:?}"
    );
    drop(held);
}

#[tokio::test]
async fn a_join_asked_again_after_it_was_taken_is_answered_with_the_version_that_added_it() {
    let (alice, _) = alice().await;
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let bob = node("bob", memory_runtime().0).await;
    let request = |at: String| JoinRequest {
        org: acme(),
        code: Invite::parse(&link).unwrap().code,
        account: id("bob"),
        label: "Bob".into(),
        public_key: bob.node.key().public(),
        at,
    };
    let signed =
        |at: String| Signed::sign(Kind::Join, request(at), id("bob"), bob.node.key()).unwrap();

    let first = accept_join(&alice.node, &acme(), signed(alice.node.now_text()))
        .await
        .unwrap();
    let RootAnswer::Signed(added) = first else {
        panic!("signed at once: {first:?}")
    };
    // The root signs something else before the joiner asks again.
    agency_core::orgs::amend(&alice.node, &acme(), |body| {
        body.label = "Acme Inc".into();
        Ok(())
    })
    .unwrap();

    let again = accept_join(&alice.node, &acme(), signed(alice.node.now_text()))
        .await
        .unwrap();
    let RootAnswer::Signed(answered) = again else {
        panic!("answered with a version: {again:?}")
    };
    assert_eq!(
        answered.digest(),
        added.digest(),
        "the version that added bob, not the latest"
    );
}
