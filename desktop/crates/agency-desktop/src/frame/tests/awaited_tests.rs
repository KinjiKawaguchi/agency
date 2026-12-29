//! An account in two orgs, one of which stops taking the app's device: the page that adds the app again waits for that org,
//! and the app signs on for the other one until then. The page's backend is the app's own (`StartsOnAsk`), over a store and a
//! book in memory and a node that lists, takes and refuses devices by org.
use super::signing_tests::key_of;
use super::*;
use crate::pair::{
    NodePosts, Posts,
    starting::{NodeOf, StartsOnAsk},
};
use crate::talk::PostMessage;
use agency_proto::{
    Id, PublicKey, client::DeviceRequestInput, conversation_answers::SignedMessageInput,
};
use desktop_client::{
    NodeOrigin,
    signin::{KeptFor, TokenKey},
    talk::{MessageAnswer, MessageTaken},
};
use desktop_decide::{
    AskedFor, BookFailure, BookStore, DeviceNode, HeldKey, Holds, KeyBook, KeyScope, KeyStore,
    ListedOrg, Listing, NodeFailure, Outcome, ProviderFacts, ProviderKind, RawKey, SignRequest,
    StoreFailure,
};
use p256::ecdsa::{Signature, SigningKey, signature::hazmat::PrehashSigner};
use std::{collections::BTreeMap, sync::Mutex};

const ORIGIN: &str = "https://node.example";

fn alice() -> Id {
    Id::parse("alice").unwrap()
}

pub(super) fn device_of(turn: usize) -> Id {
    key_of(turn).1.device_id()
}

/// What the node holds for the account. A key is named by its turn: the first the app made is 1.
#[derive(Default)]
struct Account {
    /// The keys each org lists.
    listed: BTreeMap<&'static str, Vec<usize>>,
    /// The keys of devices that an org removed: a request for one is not taken.
    removed: Vec<usize>,
    /// The org of each message that was posted, and whether it lists the device that signed it.
    posted: Vec<(String, bool)>,
    /// The org whose team takes no device's message, whatever the list says.
    refusing: Option<&'static str>,
    /// The list is not given.
    is_list_hidden: bool,
    /// The answer to a message that was posted does not come back.
    is_post_unanswered: bool,
}

#[derive(Clone, Default)]
pub(super) struct Node(Arc<Mutex<Account>>);

impl Node {
    pub(super) fn list(&self, org: &'static str, turns: &[usize]) {
        self.0.lock().unwrap().listed.insert(org, turns.to_vec());
    }

    pub(super) fn remove(&self, turn: usize) {
        self.0.lock().unwrap().removed.push(turn);
    }

    pub(super) fn refuse_posts_to(&self, org: &'static str) {
        self.0.lock().unwrap().refusing = Some(org);
    }

    pub(super) fn hide_the_list(&self, is_hidden: bool) {
        self.0.lock().unwrap().is_list_hidden = is_hidden;
    }

    pub(super) fn leave_posts_unanswered(&self, is_unanswered: bool) {
        self.0.lock().unwrap().is_post_unanswered = is_unanswered;
    }

    pub(super) fn posted(&self) -> Vec<(String, bool)> {
        self.0.lock().unwrap().posted.clone()
    }
}

/// The node of the account's sign-in, as the page and the boxes reach it.
struct SignedIn {
    node: Node,
    scope: KeyScope,
    kept: TokenKey,
}

impl KeptFor for SignedIn {
    fn kept_for(&self) -> &TokenKey {
        &self.kept
    }
}

impl DeviceNode for SignedIn {
    fn scope(&self) -> &KeyScope {
        &self.scope
    }

    fn ask(&mut self, input: &DeviceRequestInput) -> Result<AskedFor, NodeFailure> {
        let account = self.node.0.lock().unwrap();
        let is_removed = |turn: &usize| key_of(*turn).1 == input.public_key;
        if account.removed.iter().any(is_removed) {
            return Err(NodeFailure::KeyRevoked);
        }
        Ok(AskedFor {
            public_key: input.public_key.clone(),
            device_id: input.public_key.device_id(),
        })
    }

    fn devices(&mut self) -> Result<Listing, NodeFailure> {
        let account = self.node.0.lock().unwrap();
        if account.is_list_hidden {
            return Err(NodeFailure::Unreachable);
        }
        let orgs = account
            .listed
            .iter()
            .map(|(org, turns)| ListedOrg {
                org: Id::parse(org).unwrap(),
                keys: turns.iter().map(|turn| key_of(*turn).1).collect(),
                labels: Vec::new(),
            })
            .collect();
        Ok(Listing {
            orgs,
            ..Listing::default()
        })
    }
}

impl Posts for SignedIn {
    fn into_posts(self) -> NodePosts {
        let node = self.node;
        NodePosts {
            messages: Arc::new(move |_| {
                let node = node.clone();
                let post: PostMessage = Arc::new(move |body: &[u8]| {
                    let message = serde_json::from_slice::<SignedMessageInput>(body)
                        .unwrap()
                        .message;
                    let mut account = node.0.lock().unwrap();
                    let org = message.body.org.to_string();
                    let is_listed = account.listed.get(org.as_str()).is_some_and(|turns| {
                        turns.iter().any(|turn| device_of(*turn) == message.signer)
                    });
                    let is_taken = is_listed && account.refusing != Some(org.as_str());
                    account.posted.push((org, is_taken));
                    if account.is_post_unanswered {
                        return Err(Error::Transport);
                    }
                    Ok(if is_taken {
                        MessageAnswer::Taken(MessageTaken::Queued)
                    } else {
                        MessageAnswer::DeviceNotAccepted
                    })
                });
                post
            }),
            decisions: Arc::new(|_| Ok(())),
        }
    }
}

struct Key(SigningKey);

impl RawKey for Key {
    fn sign_raw(&mut self, request: &SignRequest) -> Outcome {
        let signature: Signature = self.0.sign_prehash(&request.digest).unwrap();
        Outcome::Signed(signature.normalize_s().to_bytes().to_vec())
    }
}

/// The names the platform's store has a key under, in the order the keys were made.
#[derive(Clone, Default)]
struct Store(Arc<Mutex<Vec<String>>>);

fn held(turn: usize) -> HeldKey<Key> {
    let (key, public): (SigningKey, PublicKey) = key_of(turn);
    HeldKey {
        key: Key(key),
        public,
        facts: ProviderFacts {
            provider: ProviderKind::Hardware,
            is_exportable: false,
            is_archivable: false,
            asks_presence_each_use: true,
        },
    }
}

impl KeyStore for Store {
    type Key = Key;

    fn open(&mut self, reference: &str) -> Result<HeldKey<Key>, StoreFailure> {
        let names = self.0.lock().unwrap();
        let place = names.iter().position(|name| name == reference);
        place
            .map(|index| held(index + 1))
            .ok_or(StoreFailure::Missing)
    }

    fn create(&mut self, reference: &str) -> Result<HeldKey<Key>, StoreFailure> {
        let mut names = self.0.lock().unwrap();
        if names.iter().any(|name| name == reference) {
            return Err(StoreFailure::Exists);
        }
        names.push(reference.to_owned());
        Ok(held(names.len()))
    }

    fn delete(&mut self, reference: &str) {
        panic!("no key of the app is deleted: {reference}");
    }
}

#[derive(Clone, Default)]
struct Book(Arc<Mutex<KeyBook>>);

impl BookStore for Book {
    fn load(&mut self) -> Result<KeyBook, BookFailure> {
        Ok(self.0.lock().unwrap().clone())
    }

    fn swap(&mut self, expected: &KeyBook, new: &KeyBook) -> Result<(), BookFailure> {
        let mut book = self.0.lock().unwrap();
        if *book != *expected {
            return Err(BookFailure::Changed);
        }
        *book = new.clone();
        Ok(())
    }
}

/// What stays of the app on its machine while it does not run: the keys and the book that names them.
#[derive(Default)]
pub(super) struct Machine {
    store: Store,
    book: Book,
}

/// The page's backends, each over the store and the book of `machine` and the same node, as the app makes them each time it
/// starts.
fn backends(node: &Node, machine: &Machine) -> NewBackend {
    let (node, store, book, holds) = (
        node.clone(),
        machine.store.clone(),
        machine.book.clone(),
        Holds::default(),
    );
    Box::new(move || {
        let node = node.clone();
        let sign_in: NodeOf<SignedIn> = Box::new(move || {
            Some(SignedIn {
                node: node.clone(),
                scope: KeyScope::new(ORIGIN, alice()),
                kept: TokenKey::new(&NodeOrigin::new(ORIGIN).unwrap(), "alice").unwrap(),
            })
        });
        Box::new(StartsOnAsk::new(
            store.clone(),
            book.clone(),
            sign_in,
            holds.clone(),
        ))
    })
}

/// The agents of the talk page, in the order of its rows: one of acme and two of lab.
pub(super) fn agents() -> Vec<Agent> {
    [("acme", "lead"), ("lab", "lead"), ("lab", "coder")]
        .map(|(org, talk_with)| Agent {
            org: org.into(),
            talk_with: TalkWith::new(talk_with).unwrap(),
            ..agent(None)
        })
        .to_vec()
}

/// The app as it starts on `machine`, on the conversation of acme, with words written to each agent.
pub(super) fn start_on<'a>(
    cx: &'a mut TestAppContext,
    node: &Node,
    machine: &Machine,
) -> Harness<'a> {
    let opener: ConversationOpener = Arc::new(|place| {
        Arc::new(move || {
            Ok(Some(Conversation {
                org: place.org.clone(),
                talk_with: place.talk_with.clone(),
                ..quiet_conversation()
            }))
        }) as ConversationRead
    });
    let list = || {
        Ok(Some(ConversationList {
            agents: agents(),
            unavailable: vec![],
        }))
    };
    let mut frame = open_with_backend(cx, list, opener, Some(backends(node, machine)));
    for agent in agents() {
        let place = desktop_talk::Place::of(&agent);
        frame
            .talk
            .read_with(frame.visual, |talk, _| talk.drafts().keep(&place, "Hello"));
    }
    frame.click("rail-talk");
    frame.click("talk-row-0");
    frame
}

/// The app after it was added in both orgs with its first key, on the conversation of acme.
pub(super) fn open_added<'a>(
    cx: &'a mut TestAppContext,
    node: &Node,
    machine: &Machine,
) -> Harness<'a> {
    let mut frame = start_on(cx, node, machine);
    node.list("acme", &[1]);
    node.list("lab", &[1]);
    frame.click("composer-add");
    frame.click("pair-ask");
    frame.wait(5);
    assert!(!frame.is_adding() && !frame.is_waiting());
    assert_eq!(frame.device(), Some(device_of(1)));
    frame
}

impl Harness<'_> {
    /// Whether the page that adds the app has a request that waits, shown or not.
    pub(super) fn is_waiting(&mut self) -> bool {
        self.visual.run_until_parked();
        let add = self.frame.read_with(self.visual, |frame, _| {
            frame.add.clone().expect("the frame has the page")
        });
        add.read_with(self.visual, |add, _| {
            matches!(add.screen(), Screen::Waiting { .. })
        })
    }

    /// The sentence at the top of the page that adds the app.
    pub(super) fn add_says(&mut self) -> String {
        self.visual.run_until_parked();
        let add = self.frame.read_with(self.visual, |frame, _| {
            frame.add.clone().expect("the frame has the page")
        });
        add.read_with(self.visual, |add, _| add.state_line())
    }

    /// Leaves the open conversation for the one of `row`, and sends what is written there.
    pub(super) fn send_in(&mut self, row: &'static str) {
        self.click("conversation-back");
        self.click(row);
        self.click("composer-send");
    }
}

/// What the page says while it waits for `orgs`.
fn waits_for(orgs: &[&str]) -> String {
    let names: Vec<String> = orgs.iter().map(|org| (*org).to_owned()).collect();
    Words::English.pairing_waiting_for(&names)
}

pub(super) fn taken(org: &str) -> (String, bool) {
    (org.to_owned(), true)
}

pub(super) fn refused(org: &str) -> (String, bool) {
    (org.to_owned(), false)
}

#[gpui::test]
fn the_page_waits_for_the_org_that_refused_the_app_and_the_other_org_signs_throughout(
    cx: &mut TestAppContext,
) {
    let node = Node::default();
    let mut frame = open_added(cx, &node, &Machine::default());
    node.list("acme", &[]);
    frame.click("composer-send");
    assert_eq!(node.posted(), [refused("acme")]);
    frame.click("composer-add");
    frame.click("pair-ask");
    for _ in 0..2 {
        frame.wait(5);
        assert!(
            frame.is_adding() && frame.is_waiting(),
            "lab lists the key, and acme does not"
        );
        assert_eq!(frame.add_says(), waits_for(&["acme"]));
    }
    frame.click("pair-back");
    frame.send_in("talk-row-1");
    frame.wait(5);
    assert!(frame.is_waiting(), "also while another page is shown");
    frame.send_in("talk-row-2");
    assert_eq!(node.posted(), [refused("acme"), taken("lab"), taken("lab")]);
    assert_eq!(frame.device(), Some(device_of(1)));
    node.list("acme", &[1]);
    frame.wait(5);
    assert!(!frame.is_waiting());
    assert_eq!(frame.device(), Some(device_of(1)));
    frame.send_in("talk-row-0");
    assert_eq!(node.posted().last(), Some(&taken("acme")));
}

/// acme removed the device, so the app needs a new key, which lab does not list yet either.
#[gpui::test]
fn a_new_key_takes_the_old_ones_place_only_once_the_org_that_lists_the_old_one_lists_it_too(
    cx: &mut TestAppContext,
) {
    let node = Node::default();
    let mut frame = open_added(cx, &node, &Machine::default());
    node.list("acme", &[]);
    node.remove(1);
    frame.click("composer-send");
    frame.click("composer-add");
    frame.click("pair-ask");
    frame.click("pair-new-key");
    frame.click("pair-ask");
    assert!(frame.is_waiting());
    assert_eq!(frame.add_says(), waits_for(&["acme", "lab"]));
    node.list("acme", &[2]);
    frame.wait(5);
    assert!(frame.is_waiting(), "lab lists the old key alone");
    assert_eq!(frame.add_says(), waits_for(&["lab"]));
    assert_eq!(frame.device(), Some(device_of(1)));
    frame.click("pair-back");
    frame.send_in("talk-row-1");
    assert_eq!(node.posted(), [refused("acme"), taken("lab")]);
    node.list("lab", &[1, 2]);
    frame.wait(5);
    assert!(!frame.is_waiting());
    assert_eq!(frame.device(), Some(device_of(2)));
    frame.send_in("talk-row-2");
    frame.send_in("talk-row-0");
    assert_eq!(
        node.posted(),
        [refused("acme"), taken("lab"), taken("lab"), taken("acme")]
    );
}

/// The page waits for acme when lab refuses the app too, and the person asks for the page from lab's box.
#[gpui::test]
fn a_page_that_waits_waits_for_the_org_it_was_last_wanted_for(cx: &mut TestAppContext) {
    let node = Node::default();
    let mut frame = open_added(cx, &node, &Machine::default());
    node.list("acme", &[]);
    frame.click("composer-send");
    frame.click("composer-add");
    frame.click("pair-ask");
    assert!(frame.is_waiting());
    frame.click("pair-back");
    node.list("lab", &[]);
    frame.send_in("talk-row-1");
    assert_eq!(node.posted(), [refused("acme"), refused("lab")]);
    frame.click("composer-add");
    node.list("acme", &[1]);
    for _ in 0..2 {
        frame.wait(5);
        assert!(frame.is_adding() && frame.is_waiting(), "lab does not");
        assert_eq!(frame.add_says(), waits_for(&["lab"]));
    }
    node.list("lab", &[1]);
    frame.wait(5);
    assert!(!frame.is_adding() && !frame.is_waiting());
    frame.click("composer-send");
    assert_eq!(node.posted().last(), Some(&taken("lab")));
}

/// The page waits for acme with a key that lab removes too, so that no org will ever list it.
#[gpui::test]
fn a_page_that_waits_offers_a_new_key_once_the_key_it_asks_with_was_removed(
    cx: &mut TestAppContext,
) {
    let node = Node::default();
    let mut frame = open_added(cx, &node, &Machine::default());
    node.list("acme", &[]);
    frame.click("composer-send");
    frame.click("composer-add");
    frame.click("pair-ask");
    assert!(frame.is_waiting());
    frame.click("pair-back");
    node.list("lab", &[]);
    node.remove(1);
    frame.send_in("talk-row-1");
    frame.click("composer-add");
    assert!(frame.is_adding() && !frame.is_waiting());
    frame.click("pair-new-key");
    frame.click("pair-ask");
    node.list("lab", &[2]);
    frame.wait(5);
    assert!(!frame.is_adding() && !frame.is_waiting());
    assert_eq!(frame.device(), Some(device_of(2)));
}
