//! The node that serves never waits long on the lock of an org's versions (agency#794): a command of the CLI may hold
//! it across the owner's presence prompt, so a join, a device change or a version from another node is answered 503
//! after a try of about two seconds, and every other request goes on. A holder that lets go during the try is waited
//! out. A joiner that gave up waiting while the root added it
//! asks again and is answered with the version that added it.
mod common;

use agency_adapters::files::DataDir;
use agency_core::invites::{accept_join, invite, join, Joined};
use agency_core::ports::OrgStore;
use agency_proto::invite::{Invite, JoinRequest};
use agency_proto::org::{Role, TeamPlace};
use agency_proto::root_change::RootAnswer;
use agency_proto::signed::{Kind, Signed};
use agency_proto::Id;
use common::{alice, alice_trying_the_versions_for, id, memory_runtime, node, Running};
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
async fn a_join_while_a_command_holds_the_versions_is_refused_after_a_short_try_and_reads_go_on() {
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
    // The node tries for about two seconds, and answers then: never after the command.
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "answered after the try, not after the command: {:?}",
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
    let current = alice.node.store().load_org(&acme()).unwrap().unwrap();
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

// A writer of a version tries the versions lock before it takes the node's write lock, so a join or a version that
// waits on a command keeps no decision waiting. The tests do not time it: the node's try lasts as long as the test
// likes (`alice_trying_the_versions_for`), the command holds the lock all the while, and the decision is answered
// with the join or the version still waiting. The short sleep only lets the waiter reach the lock first: on a slow
// machine it makes the test weaker, never red. `HANG` ends a node that never answers.
const TRY: Duration = Duration::from_secs(120);
const HANG: Duration = Duration::from_secs(30);

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_decision_is_answered_while_a_join_waits_on_a_command() {
    let (alice, _) = alice_trying_the_versions_for(TRY).await;
    let key = common::device(&alice).await;
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let bob = node("bob", memory_runtime().0).await;
    let held = held_by_a_command(&alice);
    let joining = tokio::spawn(async move {
        join(&bob.node, &link, |definition| definition.label == "Acme").await
    });
    tokio::time::sleep(Duration::from_millis(300)).await;

    let decided = tokio::time::timeout(
        HANG,
        common::decide_as(&alice, &key, "r-1", common::answer("yes")),
    )
    .await
    .expect("the decision is answered while the join waits");
    assert!(decided.is_ok(), "{decided:?}");
    assert!(
        !joining.is_finished(),
        "the join still waits on the command when the decision is answered"
    );

    drop(held);
    let joined = tokio::time::timeout(HANG, joining)
        .await
        .expect("the join goes on once the command lets go")
        .unwrap();
    assert!(matches!(joined, Ok(Joined::Member(_))), "{joined:?}");
}

// The same for a version another node sends: it tries the lock before the write lock.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_decision_is_answered_while_a_received_version_waits_on_a_command() {
    let (alice, _) = alice_trying_the_versions_for(TRY).await;
    let key = common::device(&alice).await;
    let current = alice.node.store().load_org(&acme()).unwrap().unwrap();
    let held = held_by_a_command(&alice);
    let node = alice.node.clone();
    let receiving = tokio::spawn(async move { agency_core::orgs::receive(&node, current).await });
    tokio::time::sleep(Duration::from_millis(300)).await;

    let decided = tokio::time::timeout(
        HANG,
        common::decide_as(&alice, &key, "r-1", common::answer("yes")),
    )
    .await
    .expect("the decision is answered while the version waits");
    assert!(decided.is_ok(), "{decided:?}");
    assert!(
        !receiving.is_finished(),
        "the version still waits on the command when the decision is answered"
    );

    drop(held);
    let received = tokio::time::timeout(HANG, receiving)
        .await
        .expect("the version goes on once the command lets go")
        .unwrap();
    assert!(
        received
            .as_ref()
            .err()
            .is_none_or(|error| error.kind != agency_core::ErrorKind::Unavailable),
        "no longer busy once the command let go: {received:?}"
    );
}

// A holder that lets go in a moment (another request, or a child process forked while the lock was held, which keeps
// it until it starts its program) is waited out: the node that serves tries for a while, not once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_holder_that_lets_go_during_the_try_does_not_refuse_the_change() {
    let (alice, _) = alice().await;
    let held = held_by_a_command(&alice);
    let letting_go = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        drop(held);
    });
    let node = alice.node.clone();
    let place = TeamPlace::new(id("web"), "web", alice.url());
    let added = tokio::spawn(async move { agency_core::orgs::add_team(&node, &acme(), place) });
    let added = tokio::time::timeout(Duration::from_secs(5), added)
        .await
        .expect("answered within the try")
        .unwrap();
    assert!(added.is_ok(), "{added:?}");
    letting_go.join().unwrap();
}

/// `accept_join` on a thread of its own, waited for at most five seconds: a node that kept looking for the version that
/// added the joiner fails the test instead of hanging it (its thread is left behind).
async fn accept_join_within(
    alice: &Running,
    signed: Signed<JoinRequest>,
) -> agency_core::error::Result<RootAnswer> {
    let (node, runtime) = (alice.node.clone(), tokio::runtime::Handle::current());
    let (sender, answer) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let _ = sender.send(runtime.block_on(accept_join(&node, &acme(), signed)));
    });
    tokio::time::timeout(Duration::from_secs(5), answer)
        .await
        .expect("answered within five seconds")
        .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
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

    let again = accept_join_within(&alice, signed(alice.node.now_text()))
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

#[tokio::test]
async fn a_member_who_asks_with_an_invite_it_did_not_use_is_refused_and_not_answered_with_its_version(
) {
    let (alice, _) = alice().await;
    let bob = node("bob", memory_runtime().0).await;
    let signed = |link: &str| {
        let request = JoinRequest {
            org: acme(),
            code: Invite::parse(link).unwrap().code,
            account: id("bob"),
            label: "Bob".into(),
            public_key: bob.node.key().public(),
            at: alice.node.now_text(),
        };
        Signed::sign(Kind::Join, request, id("bob"), bob.node.key()).unwrap()
    };
    let used = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    accept_join(&alice.node, &acme(), signed(&used))
        .await
        .unwrap();

    let unused = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let answer = accept_join(&alice.node, &acme(), signed(&unused)).await;
    assert!(answer.is_err(), "bob is a member by now: {answer:?}");
}
