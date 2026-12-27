//! What a node trusts for an org (the root's fingerprint, where the root's node is) is kept only while it holds a copy of the
//! org or waits for a join of it that the root's node holds for its owner (agency#3022).
//!
//! The property, for any order of a join the root's node holds, its refusal by the owner, its signing, and the joiner's
//! asking after it: after each step the joiner records a root for the org exactly when it holds a copy or waits for a
//! join. A copy it cannot read is a copy, and the trust stays.
mod common;

use agency_core::invites::{finish_joins, invite, join, Joined};
use agency_core::pending_root;
use agency_proto::Role;
use common::{alice, id, memory_runtime, node, Running};
use proptest::prelude::*;

#[derive(Clone, Copy, Debug)]
enum Event {
    Hold,
    Refuse,
    Sign,
    Ask,
}

fn events() -> impl Strategy<Value = Vec<Event>> {
    let event = prop_oneof![
        Just(Event::Hold),
        Just(Event::Refuse),
        Just(Event::Sign),
        Just(Event::Ask),
    ];
    proptest::collection::vec(event, 1..12)
}

fn holds_a_copy(bob: &Running) -> bool {
    bob.node.store().load_org(&id("acme")).unwrap().is_some()
}

fn waits_for_a_join(bob: &Running) -> bool {
    !bob.node.store().waiting_joins().unwrap().is_empty()
}

fn is_trusted(bob: &Running) -> bool {
    bob.node.config().is_trusted(&id("acme"))
}

async fn apply(alice: &Running, bob: &Running, event: Event) -> Result<(), TestCaseError> {
    match event {
        Event::Hold if !holds_a_copy(bob) && !waits_for_a_join(bob) => {
            let link = invite(&alice.node, &id("acme"), None, Role::Member).unwrap();
            let held = join(&bob.node, &link, |_| true).await.unwrap();
            prop_assert!(matches!(held, Joined::Waiting(_)), "{:?}", held);
        }
        Event::Refuse => {
            for one in pending_root::waiting(&alice.node).unwrap() {
                pending_root::refuse(&alice.node, &one.id).unwrap();
            }
        }
        Event::Sign => {
            let held: Vec<String> = pending_root::waiting(&alice.node)
                .unwrap()
                .into_iter()
                .map(|one| one.id)
                .collect();
            if !held.is_empty() {
                pending_root::sign_held(&alice.node, &id("acme"), &held)
                    .await
                    .unwrap();
            }
        }
        Event::Ask => {
            finish_joins(&bob.node).await.unwrap();
        }
        _ => {}
    }
    Ok(())
}

async fn run(steps: Vec<Event>) -> Result<(), TestCaseError> {
    let (alice, _) = alice().await;
    alice.root_keys.ask_presence(true);
    let bob = node("bob", memory_runtime().0).await;
    for (index, event) in steps.into_iter().enumerate() {
        apply(&alice, &bob, event).await?;
        prop_assert_eq!(
            is_trusted(&bob),
            holds_a_copy(&bob) || waits_for_a_join(&bob),
            "step {} {:?}: the trust, the copy and the join",
            index,
            event
        );
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_node_trusts_a_root_for_an_org_only_while_it_holds_a_copy_or_waits_for_a_join() {
    let mut runner = proptest::test_runner::TestRunner::new(ProptestConfig {
        cases: 24,
        failure_persistence: None,
        ..ProptestConfig::default()
    });
    let handle = tokio::runtime::Handle::current();
    let result = runner.run(&events(), |steps| {
        tokio::task::block_in_place(|| handle.block_on(run(steps)))
    });
    if let Err(failure) = result {
        panic!("{failure}");
    }
}

#[tokio::test]
async fn a_refused_join_frees_the_org_id_for_another_roots_invite() {
    let (alice, _) = alice().await;
    alice.root_keys.ask_presence(true);
    let bob = node("bob", memory_runtime().0).await;
    let link = invite(&alice.node, &id("acme"), None, Role::Member).unwrap();
    join(&bob.node, &link, |_| true).await.unwrap();
    assert!(is_trusted(&bob));
    for one in pending_root::waiting(&alice.node).unwrap() {
        pending_root::refuse(&alice.node, &one.id).unwrap();
    }
    finish_joins(&bob.node).await.unwrap();
    assert!(!is_trusted(&bob), "no copy and no join waits");
    assert_eq!(bob.node.config().root_node(&id("acme")), None);

    // Another root's org of the same id is no longer refused for the trusted root of the first.
    let (carol_root, _) = common::alice().await;
    carol_root.root_keys.ask_presence(true);
    let other = invite(&carol_root.node, &id("acme"), None, Role::Member).unwrap();
    let held = join(&bob.node, &other, |_| true).await.unwrap();
    assert!(matches!(held, Joined::Waiting(_)), "{held:?}");
}

#[tokio::test]
async fn a_copy_the_node_cannot_read_is_a_copy_and_the_trust_stays() {
    let (alice, _) = alice().await;
    alice.root_keys.ask_presence(true);
    let bob = node("bob", memory_runtime().0).await;
    let link = invite(&alice.node, &id("acme"), None, Role::Member).unwrap();
    join(&bob.node, &link, |_| true).await.unwrap();
    for one in pending_root::waiting(&alice.node).unwrap() {
        pending_root::refuse(&alice.node, &one.id).unwrap();
    }
    std::fs::create_dir_all(bob.data_dir().join("orgs")).unwrap();
    std::fs::write(bob.data_dir().join("orgs/acme.json"), "{ not an org").unwrap();
    assert!(
        finish_joins(&bob.node).await.is_err(),
        "the copy is not read"
    );
    assert!(
        is_trusted(&bob),
        "what the node trusts is not dropped on a copy it cannot read"
    );
}
