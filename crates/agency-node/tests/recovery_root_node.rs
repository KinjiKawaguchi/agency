//! Where a member node sends what it sends to the root after a recovery (agency#3022).
//!
//! The property, for any order of a recovery's start (naming a node or none), the wait, its finish, a forged finish, a
//! root-signed version that cancels it, a rotation of the root key, and a version delivered again:
//! - the root's node a node records changes only when a finish that this node verified is taken, and then to the node the
//!   start named, and to none when the start named none;
//! - a start, a finish refused for its wait or its signature, a cancel, a rotation and a repost move no one;
//! - the key this node trusts follows the root key of the version it holds.
//!
//! The version is the only input of the check (no sender is known to it), so a finish posted again from another node is
//! the same call as the first and moves nothing more.
mod common;

use agency_core::devices::{add_device, Added};
use agency_core::orgs;
use agency_core::ErrorKind;
use agency_proto::clock::Duration;
use agency_proto::org::{PendingRoot, Root, SignedOrg, RECOVERY_WAIT_SECONDS};
use agency_proto::{AccountKey, Kind, OrgDefinition, Person, Signed};
use common::{id, memory_runtime, node, Running};
use proptest::prelude::*;

const OLD_NODE: &str = "https://old.example";

fn seed(byte: u8) -> AccountKey {
    AccountKey::from_seed([byte; 32])
}

fn sign(body: OrgDefinition, key: &AccountKey) -> SignedOrg {
    Signed::sign(Kind::Org, body, id("alice"), key).unwrap()
}

fn held(running: &Running) -> SignedOrg {
    running.node.store().load_org(&id("acme")).unwrap().unwrap()
}

/// Carol's node keeps version 1 of `acme`, whose root key is `seed(0x21)` and whose recovery key is `seed(0x22)`, and
/// records `OLD_NODE` as where the root is.
async fn carol_that_sends_to_the_old_node() -> Running {
    let carol = node("carol", memory_runtime().0).await;
    let body = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), seed(0x21).public()).with_recovery(seed(0x22).public()),
        carol.node.now_text(),
    )
    .with_people(vec![Person::new(
        id("alice"),
        "Alice",
        id("alice"),
        seed(0x24).public(),
    )]);
    carol
        .node
        .store()
        .save_org(&sign(body, &seed(0x21)))
        .unwrap();
    carol
        .node
        .update_config(|config| {
            config.trust_with_root_node(
                id("acme"),
                seed(0x21).public().fingerprint(),
                OLD_NODE.into(),
            )
        })
        .unwrap();
    carol
}

fn start_of(tip: &SignedOrg, new_root: &AccountKey, named: Option<&str>) -> SignedOrg {
    let mut body = OrgDefinition::successor_of(tip, tip.body.at.clone());
    let pending = PendingRoot::new().with_public_key(Some(new_root.public()));
    body.root.pending = Some(match named {
        Some(node) => pending.with_node(node),
        None => pending,
    });
    sign(body, &seed(0x22))
}

fn finish_of(start: &SignedOrg, new_root: &AccountKey, signer: &AccountKey) -> SignedOrg {
    let mut body = OrgDefinition::successor_of(start, start.body.at.clone());
    body.root.public_key = new_root.public();
    body.root.pending = None;
    sign(body, signer)
}

#[derive(Clone, Copy, Debug)]
enum Event {
    Start(Option<&'static str>),
    /// A start that names the node of this very node: it is the root's node then, and records none.
    StartHere,
    Wait,
    Finish,
    ForgedFinish,
    Cancel,
    Rotate,
    Repost,
}

fn events() -> impl Strategy<Value = Vec<Event>> {
    let event = prop_oneof![
        Just(Event::Start(None)),
        Just(Event::Start(Some("https://new-a.example"))),
        Just(Event::Start(Some("https://new-b.example"))),
        Just(Event::StartHere),
        Just(Event::Wait),
        Just(Event::Finish),
        Just(Event::ForgedFinish),
        Just(Event::Cancel),
        Just(Event::Rotate),
        Just(Event::Repost),
    ];
    proptest::collection::vec(event, 1..12)
}

/// What the interpreter and the model both know of the recovery that waits.
struct Waiting {
    new_root: AccountKey,
    named: Option<String>,
    start: SignedOrg,
    has_waited: bool,
}

struct Case {
    carol: Running,
    root: AccountKey,
    root_node: Option<String>,
    waiting: Option<Waiting>,
    made: u8,
}

impl Case {
    fn fresh_key(&mut self) -> AccountKey {
        self.made += 1;
        seed(0x40 + self.made)
    }

    async fn apply(&mut self, event: Event) -> Result<(), TestCaseError> {
        match event {
            Event::Start(named) if self.waiting.is_none() => self.start(named).await,
            Event::StartHere if self.waiting.is_none() => self.start_here().await,
            Event::Wait => {
                self.carol
                    .clock
                    .advance(Duration::seconds(RECOVERY_WAIT_SECONDS));
                if let Some(waiting) = &mut self.waiting {
                    waiting.has_waited = true;
                }
                Ok(())
            }
            Event::Finish if self.waiting.is_some() => self.finish().await,
            Event::ForgedFinish if self.waiting.is_some() => self.forged_finish().await,
            Event::Cancel if self.waiting.is_some() => self.cancel().await,
            Event::Rotate => self.rotate().await,
            Event::Repost => {
                let tip = held(&self.carol);
                prop_assert!(orgs::receive(&self.carol.node, tip).await.is_ok());
                Ok(())
            }
            _ => Ok(()),
        }
    }

    async fn start(&mut self, named: Option<&'static str>) -> Result<(), TestCaseError> {
        self.start_naming(named.map(str::to_owned)).await
    }

    async fn start_here(&mut self) -> Result<(), TestCaseError> {
        let here = self.carol.node.config().url.clone();
        self.start_naming(Some(here)).await
    }

    async fn start_naming(&mut self, named: Option<String>) -> Result<(), TestCaseError> {
        let new_root = self.fresh_key();
        let start = start_of(&held(&self.carol), &new_root, named.as_deref());
        prop_assert!(orgs::receive(&self.carol.node, start.clone()).await.is_ok());
        self.waiting = Some(Waiting {
            new_root,
            named,
            start,
            has_waited: false,
        });
        Ok(())
    }

    async fn finish(&mut self) -> Result<(), TestCaseError> {
        let waiting = self.waiting.as_ref().unwrap();
        let finish = finish_of(&waiting.start, &waiting.new_root, &seed(0x22));
        let received = orgs::receive(&self.carol.node, finish).await;
        if !waiting.has_waited {
            let refused = received.unwrap_err();
            prop_assert_eq!(refused.kind, ErrorKind::Conflict);
            return Ok(());
        }
        prop_assert!(received.is_ok(), "{:?}", received);
        let waiting = self.waiting.take().unwrap();
        self.root = waiting.new_root;
        if let Some(node) = waiting.named {
            let here = self.carol.node.config().url.clone();
            self.root_node = (node != here).then_some(node);
        }
        Ok(())
    }

    async fn forged_finish(&mut self) -> Result<(), TestCaseError> {
        let waiting = self.waiting.as_mut().unwrap();
        waiting.has_waited = true;
        self.carol
            .clock
            .advance(Duration::seconds(RECOVERY_WAIT_SECONDS));
        let forged = finish_of(&waiting.start, &waiting.new_root, &seed(0x7f));
        prop_assert!(orgs::receive(&self.carol.node, forged).await.is_err());
        Ok(())
    }

    async fn cancel(&mut self) -> Result<(), TestCaseError> {
        let tip = held(&self.carol);
        let mut body = OrgDefinition::successor_of(&tip, tip.body.at.clone());
        body.root.pending = None;
        prop_assert!(orgs::receive(&self.carol.node, sign(body, &self.root))
            .await
            .is_ok());
        self.waiting = None;
        Ok(())
    }

    async fn rotate(&mut self) -> Result<(), TestCaseError> {
        let next_root = self.fresh_key();
        let tip = held(&self.carol);
        let mut body = OrgDefinition::successor_of(&tip, tip.body.at.clone());
        body.root.public_key = next_root.public();
        body.root.pending = None;
        prop_assert!(orgs::receive(&self.carol.node, sign(body, &self.root))
            .await
            .is_ok());
        self.root = next_root;
        self.waiting = None;
        Ok(())
    }
}

async fn run(steps: Vec<Event>) -> Result<(), TestCaseError> {
    let carol = carol_that_sends_to_the_old_node().await;
    let mut case = Case {
        carol,
        root: seed(0x21),
        root_node: Some(OLD_NODE.to_owned()),
        waiting: None,
        made: 0,
    };
    for (index, event) in steps.into_iter().enumerate() {
        case.apply(event).await?;
        let config = case.carol.node.config();
        prop_assert_eq!(
            config.root_node(&id("acme")).map(str::to_owned),
            case.root_node.clone(),
            "step {} {:?}: the recorded root node",
            index,
            event
        );
        let root_fingerprint = case.root.public().fingerprint();
        prop_assert_eq!(
            config.trusted_fingerprint(&id("acme")),
            Some(root_fingerprint.as_str()),
            "step {} {:?}: the trusted key",
            index,
            event
        );
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_root_node_a_node_records_changes_only_on_a_verified_finish_that_names_one() {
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

/// The nodes of a recovery's org: alice's node was the root's, bob's is a member, and the recovery names `new_node`.
async fn bob_after_a_recovery_to(new_node: &str) -> (Running, Running) {
    let (alice, _) = common::alice().await;
    let bob = common::joined_bob(&alice).await;
    let words = seed(0x31);
    agency_core::recovery::add(&alice.node, &id("acme"), words.public()).unwrap();
    let with_recovery = held(&alice);
    orgs::receive(&bob.node, with_recovery.clone())
        .await
        .unwrap();
    let new_root = seed(0x32);
    let mut body = OrgDefinition::successor_of(&with_recovery, bob.node.now_text());
    body.root.pending = Some(
        PendingRoot::new()
            .with_public_key(Some(new_root.public()))
            .with_node(new_node),
    );
    let start = sign(body, &words);
    orgs::receive(&bob.node, start.clone()).await.unwrap();
    bob.clock.advance(Duration::seconds(RECOVERY_WAIT_SECONDS));
    orgs::receive(&bob.node, finish_of(&start, &new_root, &words))
        .await
        .unwrap();
    (alice, bob)
}

#[tokio::test]
async fn after_a_recovery_a_members_next_device_change_goes_to_the_new_roots_node() {
    let new_node = "http://127.0.0.1:9";
    let (alice, bob) = bob_after_a_recovery_to(new_node).await;
    assert_eq!(bob.node.config().root_node(&id("acme")), Some(new_node));
    let laptop = AccountKey::generate();
    let added = add_device(&bob.node, "Laptop", &laptop.public(), None)
        .await
        .unwrap();
    assert!(matches!(
        &added[..],
        [(_, Added::Done(result))] if result.outcome == agency_proto::client::DeviceChangeOutcome::Queued
    ));
    let destinations: Vec<String> = bob
        .node
        .store()
        .pending_parcels()
        .unwrap()
        .into_iter()
        .map(|parcel| parcel.to)
        .collect();
    assert_eq!(
        destinations,
        [new_node],
        "the change waits for the new root's node, not alice's"
    );
    assert!(!destinations.contains(&alice.url()));
}

#[tokio::test]
async fn after_a_recovery_a_catch_up_reads_the_new_roots_node() {
    // The new root's node is a socket that takes the connection and says nothing, so that what asked it is seen.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let new_node = format!("http://{}", listener.local_addr().unwrap());
    let was_asked = tokio::spawn(async move { listener.accept().await.is_ok() });
    let (_alice, bob) = bob_after_a_recovery_to(&new_node).await;
    let tip = held(&bob);
    let new_root = seed(0x32);
    let mut body = OrgDefinition::successor_of(&tip, tip.body.at.clone());
    body.label = "Acme again".into();
    let ahead_once = sign(body, &new_root);
    let mut body = OrgDefinition::successor_of(&ahead_once, tip.body.at.clone());
    body.label = "Acme once more".into();
    let refused = orgs::receive_posted(&bob.node, sign(body, &new_root))
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Unavailable, "{refused:?}");
    let asked = tokio::time::timeout(std::time::Duration::from_secs(5), was_asked).await;
    assert!(
        matches!(asked, Ok(Ok(true))),
        "the node read the versions it missed from the new root's node: {asked:?}"
    );
}

/// Alice's org with a second team on bob's node (bob is the one peer), and a recovery key whose words are `seed(0x31)`.
async fn alice_with_bob_as_a_peer() -> (Running, Running) {
    let (alice, _) = common::alice().await;
    let bob = common::joined_bob(&alice).await;
    let web = agency_proto::org::TeamPlace::new(id("web"), "Web", bob.url());
    orgs::add_team(&alice.node, &id("acme"), web).unwrap();
    keep_bob_without(&alice, &bob, &[]);
    agency_core::recovery::add(&alice.node, &id("acme"), seed(0x31).public()).unwrap();
    (alice, bob)
}

/// What alice has kept of bob: his `about`, read lately, without the capabilities named.
fn keep_bob_without(alice: &Running, bob: &Running, names: &[&str]) {
    let mut about = agency_proto::about::About::of_release("0.3.0");
    about
        .capabilities
        .retain(|one| !names.contains(&one.as_str()));
    let read_at = agency_proto::clock::format(alice.node.now() - Duration::minutes(5));
    let entry = agency_core::peer_about::PeerAbout {
        about: Some(about),
        read_at: Some(read_at.clone()),
        tried_at: read_at,
        ..agency_core::peer_about::PeerAbout::default()
    };
    let kept = std::collections::BTreeMap::from([(bob.url(), entry)]);
    alice
        .node
        .store()
        .save_peer_abouts(&id("acme"), &kept)
        .unwrap();
}

fn pending_node(running: &Running) -> Option<String> {
    held(running)
        .body
        .root
        .pending
        .and_then(|pending| pending.node)
}

#[tokio::test]
async fn a_start_names_this_node_where_every_node_lists_it_and_says_what_to_do_where_one_does_not()
{
    use agency_core::recovery::{self, Recovering};
    let (alice, bob) = alice_with_bob_as_a_peer().await;
    let words = seed(0x31);

    keep_bob_without(&alice, &bob, &["recoveryNode"]);
    let before = held(&alice).body.version;
    let refused = recovery::start(&alice.node, &id("acme"), &words, Recovering::RootKey)
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict, "{refused:?}");
    for part in ["recoveryNode", "--without-node", bob.url().as_str()] {
        assert!(
            refused.message.contains(part),
            "{part}: {}",
            refused.message
        );
    }
    assert_eq!(held(&alice).body.version, before, "nothing was written");
    assert_eq!(held(&alice).body.root.pending, None);

    let without = recovery::start(
        &alice.node,
        &id("acme"),
        &words,
        Recovering::RootKeyWithoutNode,
    )
    .await
    .unwrap();
    assert_eq!(without.body.root.pending.as_ref().unwrap().node, None);
    recovery::cancel(&alice.node, &id("acme")).unwrap();

    keep_bob_without(&alice, &bob, &["webPush"]);
    recovery::start(&alice.node, &id("acme"), &words, Recovering::RootKey)
        .await
        .unwrap();
    assert_eq!(
        pending_node(&alice),
        Some(alice.url()),
        "the node the new root key was made on"
    );
}
