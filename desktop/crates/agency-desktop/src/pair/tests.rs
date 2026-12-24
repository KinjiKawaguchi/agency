//! The page where this app asks to be added: what a press does, once, and what is said of each way the request ends. The
//! key is a fake store's, the node a fake that answers what the test says and keeps what it was asked.
mod hold_tests;
mod release_tests;
mod signers_tests;
mod starting_tests;
mod wiring_tests;

use super::starting::Records;
use super::{
    Added, Back, Backend, KeyAndNode, NewBackend, PairView, Posts, SignInAgain, signers::NodePosts,
};
use crate::talk::{PostMessage, TalkSigning};
use agency_proto::client::DeviceRequestInput;
use agency_proto::{Id, PublicKey};
use base64::{Engine, engine::general_purpose::STANDARD};
use desktop_client::{
    NodeOrigin,
    signin::{KeptFor, TokenKey},
    talk::{MessageAnswer, TalkWith},
};
use desktop_decide::{
    AskedFor, BookFailure, BookStore, Check, DeviceNode, Finding, HeldKey, KeyBook, KeyScope,
    KeyStore, ListedOrg, Listing, NodeFailure, Outcome, ProviderFacts, ProviderKind,
    QualificationRecords, RawKey, Record, SignRequest, StoreFailure, Verdict, Versions,
    machine_reference, make_device_key,
};
use desktop_pairing::{Failure, Screen};
use desktop_talk::Place;
use desktop_words::{PairingSystem, Words};
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use gpui_component::Root;
use p256::ecdsa::SigningKey;
use std::{
    cell::RefCell,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

/// The maker of a page that is not started again: it gives `backend`, once.
fn only(backend: Box<dyn Backend>) -> NewBackend {
    let once = RefCell::new(Some(backend));
    Box::new(move || {
        once.borrow_mut()
            .take()
            .expect("the page is not started again")
    })
}

fn public_key() -> PublicKey {
    let key = SigningKey::from_slice(&[9; 32]).unwrap();
    let point = key.verifying_key().to_sec1_point(false);
    PublicKey::try_from(format!("p256:{}", STANDARD.encode(point.as_bytes()))).unwrap()
}

struct Raw;

impl RawKey for Raw {
    fn sign_raw(&mut self, _: &SignRequest) -> Outcome {
        Outcome::Failed
    }
}

struct Store;

impl KeyStore for Store {
    type Key = Raw;

    fn open(&mut self, _: &str) -> Result<HeldKey<Raw>, StoreFailure> {
        Err(StoreFailure::Missing)
    }

    fn create(&mut self, _: &str) -> Result<HeldKey<Raw>, StoreFailure> {
        Ok(HeldKey {
            key: Raw,
            public: public_key(),
            facts: ProviderFacts {
                provider: ProviderKind::Hardware,
                is_exportable: false,
                is_archivable: false,
                asks_presence_each_use: true,
            },
        })
    }

    fn delete(&mut self, _: &str) {}
}

/// The keys a store of numbered keys has made, the book they are kept in, and whether the store fails.
#[derive(Clone, Default)]
struct Keys {
    made: Arc<AtomicUsize>,
    dropped: Arc<AtomicUsize>,
    fails: Arc<AtomicBool>,
    book: Arc<Mutex<KeyBook>>,
}

/// A key that counts when it is dropped: a key that was replaced is gone, and signs nothing again.
struct Counted(Arc<AtomicUsize>);

impl RawKey for Counted {
    fn sign_raw(&mut self, _: &SignRequest) -> Outcome {
        Outcome::Failed
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// The public key of the `number`th key a numbered store made.
fn numbered(number: u8) -> PublicKey {
    let key = SigningKey::from_slice(&[number; 32]).unwrap();
    let point = key.verifying_key().to_sec1_point(false);
    PublicKey::try_from(format!("p256:{}", STANDARD.encode(point.as_bytes()))).unwrap()
}

/// The number of the key a qualified machine keeps.
const MACHINE_NUMBER: u8 = 200;

/// What a store answers for `reference` on a qualified machine: the machine's key, and none for any other name.
fn machine_key_at(reference: &str, dropped: &Arc<AtomicUsize>) -> Option<HeldKey<Counted>> {
    (reference == machine_reference()).then(|| HeldKey {
        key: Counted(dropped.clone()),
        public: numbered(MACHINE_NUMBER),
        facts: ProviderFacts {
            provider: ProviderKind::Hardware,
            is_exportable: false,
            is_archivable: false,
            asks_presence_each_use: true,
        },
    })
}

/// The record of a run that passed every check on the machine of `machine_key_at`.
fn passed_record() -> Record {
    Record {
        versions: Versions {
            os: "ExampleOS 1.0".into(),
            provider: "Example provider 2.0".into(),
        },
        public_key: numbered(5).encoded(),
        machine_key: Some(numbered(MACHINE_NUMBER).encoded()),
        checks: Check::ALL
            .map(|check| Finding {
                check,
                verdict: Verdict::Passed,
            })
            .to_vec(),
    }
}

/// The machine's record in memory.
struct MachineRecord(Option<Record>);

impl QualificationRecords for MachineRecord {
    fn load(&mut self) -> Option<Record> {
        self.0.clone()
    }
}

fn qualified() -> Records {
    Box::new(MachineRecord(Some(passed_record())))
}

/// A platform store with no key but the machine's; it makes numbered ones.
struct NumberedStore(Keys);

impl KeyStore for NumberedStore {
    type Key = Counted;

    fn open(&mut self, reference: &str) -> Result<HeldKey<Counted>, StoreFailure> {
        machine_key_at(reference, &Arc::default()).ok_or(StoreFailure::Missing)
    }

    fn create(&mut self, _: &str) -> Result<HeldKey<Counted>, StoreFailure> {
        if self.0.fails.load(Ordering::SeqCst) {
            return Err(StoreFailure::Failed);
        }
        let number = self.0.made.fetch_add(1, Ordering::SeqCst) + 1;
        Ok(HeldKey {
            key: Counted(self.0.dropped.clone()),
            public: numbered(u8::try_from(number).unwrap()),
            facts: ProviderFacts {
                provider: ProviderKind::Hardware,
                is_exportable: false,
                is_archivable: false,
                asks_presence_each_use: true,
            },
        })
    }

    fn delete(&mut self, _: &str) {}
}

struct MemoryBook(Arc<Mutex<KeyBook>>);

impl BookStore for MemoryBook {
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

/// A backend whose first key is number 1 of a numbered store, kept in a book in memory, and which makes the next through them.
fn replacing_backend(keys: &Keys, node: Node) -> KeyAndNode<Counted, Node> {
    let (book, key) = make_device_key(
        &mut NumberedStore(keys.clone()),
        &KeyBook::default(),
        &scope(),
    )
    .unwrap_or_else(|refused| panic!("a key is made: {refused:?}"));
    *keys.book.lock().unwrap() = book;
    KeyAndNode::new(key, node).replacing(NumberedStore(keys.clone()), MemoryBook(keys.book.clone()))
}

fn scope() -> KeyScope {
    KeyScope::new("https://node.example", Id::parse("alice").unwrap())
}

/// What the node does: what it was asked, what it lists, and how it fails.
#[derive(Default)]
struct NodeState {
    asked: Vec<DeviceRequestInput>,
    ask_failure: Option<NodeFailure>,
    lists_the_key: bool,
    reads: usize,
    /// What was posted through the node's own client, as the app's talk box posts a message.
    posts: Vec<Vec<u8>>,
    /// The requests decided through the same client, as the decide box delivers a decision.
    decided: Vec<String>,
}

/// A node the test keeps hold of.
struct Node {
    state: Arc<Mutex<NodeState>>,
    scope: KeyScope,
    /// The pair this node's client says its token was kept for.
    kept: TokenKey,
}

fn kept_for(origin: &str, account: &str) -> TokenKey {
    TokenKey::new(&NodeOrigin::new(origin).unwrap(), account).unwrap()
}

impl KeptFor for Node {
    fn kept_for(&self) -> &TokenKey {
        &self.kept
    }
}

impl Posts for Node {
    fn into_posts(self) -> NodePosts {
        let state = self.state;
        let deciding = state.clone();
        NodePosts {
            messages: Arc::new(move |_: &Place| {
                let state = state.clone();
                let post: PostMessage = Arc::new(move |body: &[u8]| {
                    state.lock().unwrap().posts.push(body.to_vec());
                    Ok(MessageAnswer::SignInGone)
                });
                post
            }),
            decisions: Arc::new(move |document| {
                let target = document.body.target.to_string();
                deciding.lock().unwrap().decided.push(target);
                Ok(())
            }),
        }
    }
}

impl DeviceNode for Node {
    fn scope(&self) -> &KeyScope {
        &self.scope
    }

    fn ask(&mut self, input: &DeviceRequestInput) -> Result<AskedFor, NodeFailure> {
        let mut state = self.state.lock().unwrap();
        state.asked.push(input.clone());
        match state.ask_failure {
            Some(failure) => Err(failure),
            None => Ok(AskedFor {
                public_key: input.public_key.clone(),
                device_id: input.public_key.device_id(),
            }),
        }
    }

    fn devices(&mut self) -> Result<Listing, NodeFailure> {
        let mut state = self.state.lock().unwrap();
        state.reads += 1;
        let keys = if state.lists_the_key {
            vec![public_key()]
        } else {
            Vec::new()
        };
        let requests = state
            .asked
            .iter()
            .map(|asked| asked.public_key.clone())
            .collect();
        Ok(Listing {
            orgs: vec![ListedOrg {
                org: Id::parse("acme").unwrap(),
                keys,
                labels: Vec::new(),
            }],
            node_command: None,
            requests: Some(requests),
        })
    }
}

struct Page<'a> {
    view: Entity<PairView>,
    visual: &'a mut VisualTestContext,
    node: Arc<Mutex<NodeState>>,
    back: Arc<AtomicUsize>,
    added: Arc<AtomicUsize>,
    sign_in: Arc<AtomicUsize>,
    /// The keys the app makes, when the page was opened to replace one (`open_replacing`).
    keys: Keys,
}

fn open(cx: &mut TestAppContext, words: Words) -> Page<'_> {
    open_with(cx, words, false)
}

/// A page whose backend makes a new key through a store of numbered keys and a book in memory.
fn open_replacing(cx: &mut TestAppContext, words: Words) -> Page<'_> {
    open_with(cx, words, true)
}

fn open_with(cx: &mut TestAppContext, words: Words, is_replacing: bool) -> Page<'_> {
    cx.update(gpui_component::init);
    let node = Arc::new(Mutex::new(NodeState::default()));
    let keys = Keys::default();
    let node_of = || Node {
        state: node.clone(),
        scope: scope(),
        kept: kept_for("https://node.example", "alice"),
    };
    let backend: Box<dyn Backend> = if is_replacing {
        Box::new(replacing_backend(&keys, node_of()))
    } else {
        let key = make_device_key(&mut Store, &KeyBook::default(), &scope())
            .map(|(_, key)| key)
            .unwrap_or_else(|refused| panic!("a key is made: {refused:?}"));
        Box::new(KeyAndNode::new(key, node_of()))
    };
    let (back, added, sign_in) = (
        Arc::new(AtomicUsize::new(0)),
        Arc::new(AtomicUsize::new(0)),
        Arc::new(AtomicUsize::new(0)),
    );
    let (counted_back, counted_added, counted_sign_in) =
        (back.clone(), added.clone(), sign_in.clone());
    let mut view = None;
    let (_, visual) = cx.add_window_view(|window, cx| {
        let page =
            cx.new(|cx| PairView::new(only(backend), PairingSystem::Windows, words, window, cx));
        cx.subscribe(&page, move |_, _, _: &Back, _| {
            counted_back.fetch_add(1, Ordering::SeqCst);
        })
        .detach();
        cx.subscribe(&page, move |_, _, _: &Added, _| {
            counted_added.fetch_add(1, Ordering::SeqCst);
        })
        .detach();
        cx.subscribe(&page, move |_, _, _: &SignInAgain, _| {
            counted_sign_in.fetch_add(1, Ordering::SeqCst);
        })
        .detach();
        view = Some(page.clone());
        Root::new(page, window, cx)
    });
    visual.run_until_parked();
    Page {
        view: view.unwrap(),
        visual,
        node,
        back,
        added,
        sign_in,
        keys,
    }
}

impl Page<'_> {
    fn is_drawn(&mut self, selector: &'static str) -> bool {
        self.visual.run_until_parked();
        self.visual.debug_bounds(selector).is_some()
    }

    fn write(&mut self, text: &str) {
        let text = text.to_owned();
        self.view.update_in(self.visual, |view, window, cx| {
            view.input
                .update(cx, |input, cx| input.set_value(text, window, cx));
        });
        self.visual.run_until_parked();
    }

    fn field(&mut self) -> String {
        self.view.read_with(self.visual, |view, cx| {
            view.input.read(cx).value().to_string()
        })
    }

    fn click(&mut self, selector: &'static str) {
        self.visual.run_until_parked();
        let bounds = self.visual.debug_bounds(selector).expect(selector);
        self.visual
            .simulate_click(bounds.center(), Modifiers::default());
        self.visual.run_until_parked();
    }

    fn approval_open(&mut self) -> bool {
        self.view
            .read_with(self.visual, |view, _| view.is_approval_open())
    }

    fn screen(&mut self) -> Screen {
        self.view
            .read_with(self.visual, |view, _| view.screen().clone())
    }

    fn wait(&mut self, seconds: u64) {
        self.visual
            .executor()
            .advance_clock(Duration::from_secs(seconds));
        self.visual.run_until_parked();
    }

    fn asked(&self) -> Vec<DeviceRequestInput> {
        self.node.lock().unwrap().asked.clone()
    }
}

#[gpui::test]
fn the_page_starts_with_the_systems_name_in_the_field_and_the_button_ready(
    cx: &mut TestAppContext,
) {
    let mut page = open(cx, Words::English);
    assert_eq!(page.field(), "Agency on Windows");
    assert!(page.is_drawn("pair-help"));
    assert!(page.is_drawn("pair-ask"));
    assert!(page.is_drawn("pair-key-place"));
    assert!(!page.is_drawn("pair-code"));
    assert!(page.asked().is_empty());
}

#[gpui::test]
fn a_name_that_is_a_problem_asks_nothing(cx: &mut TestAppContext) {
    let mut page = open(cx, Words::English);
    page.write("");
    assert!(page.is_drawn("pair-problem"));
    page.click("pair-ask");
    assert!(page.asked().is_empty(), "an empty name asks nothing");
    page.write(&"a".repeat(81));
    page.click("pair-ask");
    assert!(page.asked().is_empty(), "a name too long asks nothing");
    assert!(matches!(page.screen(), Screen::NotAdded { .. }));
}

#[gpui::test]
fn a_press_asks_once_for_the_key_under_the_name_in_the_field_and_the_page_waits_with_its_code(
    cx: &mut TestAppContext,
) {
    let mut page = open(cx, Words::English);
    page.write("Desk app");
    page.click("pair-ask");
    let asked = page.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].label, "Desk app");
    assert_eq!(asked[0].public_key, public_key());
    let screen = page.screen();
    assert!(matches!(screen, Screen::Waiting { .. }));
    assert_eq!(screen.code(), Some(public_key().pairing_code()));
    assert!(page.is_drawn("pair-code"));
    // A waiting request is not asked again by a second press, and the page does not say it is added yet.
    page.wait(1);
    assert_eq!(page.asked().len(), 1);
    assert_eq!(page.added.load(Ordering::SeqCst), 0);
}

#[gpui::test]
fn the_explanation_of_how_it_gets_approved_opens_and_closes_under_the_code_and_only_while_waiting(
    cx: &mut TestAppContext,
) {
    let mut page = open(cx, Words::English);
    assert!(
        !page.is_drawn("pair-how"),
        "nothing to approve before it is asked"
    );
    page.click("pair-ask");
    assert!(page.is_drawn("pair-how"));
    assert!(!page.approval_open());
    page.click("pair-how");
    assert!(page.approval_open());
    assert!(page.is_drawn("pair-approval"));
    assert!(page.is_drawn("pair-command"));
    page.click("pair-how");
    assert!(!page.approval_open());
    page.click("pair-how");
    assert!(page.approval_open());
    // Once the node lists the key it is added, and the explanation goes with the wait.
    page.node.lock().unwrap().lists_the_key = true;
    page.wait(6);
    assert!(matches!(page.screen(), Screen::Added { .. }));
    assert!(!page.approval_open());
}

#[gpui::test]
fn a_waiting_request_is_read_again_and_the_page_is_added_only_when_the_node_lists_its_key(
    cx: &mut TestAppContext,
) {
    let mut page = open(cx, Words::English);
    page.click("pair-ask");
    page.wait(6);
    assert!(page.node.lock().unwrap().reads >= 1, "the list is read");
    assert!(matches!(page.screen(), Screen::Waiting { .. }));
    assert_eq!(page.added.load(Ordering::SeqCst), 0);
    page.node.lock().unwrap().lists_the_key = true;
    page.wait(6);
    let expected = public_key().device_id().to_string();
    assert_eq!(
        page.screen(),
        Screen::Added {
            device_id: expected
        }
    );
    assert_eq!(page.added.load(Ordering::SeqCst), 1);
    assert!(page.is_drawn("pair-id"));
    let reads = page.node.lock().unwrap().reads;
    page.wait(30);
    assert_eq!(
        page.node.lock().unwrap().reads,
        reads,
        "an added app is not read again"
    );
}

#[gpui::test]
fn each_way_the_request_does_not_go_keeps_the_name_and_the_button(cx: &mut TestAppContext) {
    for (failure, said) in [
        (NodeFailure::Unreachable, Failure::Unreachable),
        (NodeFailure::Refused, Failure::Refused),
        (NodeFailure::Other, Failure::NotAsked),
    ] {
        let mut page = open(cx, Words::English);
        page.node.lock().unwrap().ask_failure = Some(failure);
        page.write("Desk app");
        page.click("pair-ask");
        assert_eq!(
            page.screen(),
            Screen::NotAdded {
                name: "Desk app".to_owned(),
                problem: None,
                failure: Some(said),
            }
        );
        assert_eq!(page.field(), "Desk app");
        assert!(page.is_drawn("pair-ask"));
        assert_eq!(page.added.load(Ordering::SeqCst), 0);
    }
}

#[gpui::test]
fn a_sign_in_that_is_gone_offers_to_sign_in_and_says_so_once_it_is_pressed(
    cx: &mut TestAppContext,
) {
    let mut page = open(cx, Words::English);
    page.node.lock().unwrap().ask_failure = Some(NodeFailure::SignInGone);
    page.click("pair-ask");
    assert!(matches!(
        page.screen(),
        Screen::NotAdded {
            failure: Some(Failure::SignedOut),
            ..
        }
    ));
    assert!(page.is_drawn("pair-sign-in"));
    page.click("pair-sign-in");
    assert_eq!(page.sign_in.load(Ordering::SeqCst), 1);
}

#[gpui::test]
fn going_back_is_told_to_the_app_and_nothing_is_asked(cx: &mut TestAppContext) {
    let mut page = open(cx, Words::Japanese);
    assert_eq!(page.field(), "Windows の Agency");
    page.click("pair-back");
    assert_eq!(page.back.load(Ordering::SeqCst), 1);
    assert!(page.asked().is_empty());
}

impl Page<'_> {
    fn take_signing(&mut self) -> bool {
        self.view
            .update(self.visual, |view, _| view.take_signing())
            .is_some()
    }

    fn holds_key(&mut self) -> bool {
        self.view.read_with(self.visual, |view, _| view.holds_key())
    }
}

#[gpui::test]
fn the_key_is_given_up_for_signing_only_once_the_page_is_added_and_nothing_of_it_stays(
    cx: &mut TestAppContext,
) {
    let mut page = open(cx, Words::English);
    assert!(!page.take_signing(), "not asked yet");
    page.click("pair-ask");
    assert!(!page.take_signing(), "waiting is not added");
    assert!(page.holds_key(), "the page still holds the key it borrows");
    page.node.lock().unwrap().lists_the_key = true;
    page.wait(6);
    assert!(matches!(page.screen(), Screen::Added { .. }));
    assert!(
        page.take_signing(),
        "added: the key moves into the signing state"
    );
    assert!(!page.holds_key(), "the page's handle reads as gone");
    assert!(!page.take_signing(), "the key moves once");
    page.node.lock().unwrap().lists_the_key = false;
    page.wait(30);
    assert!(
        matches!(page.screen(), Screen::Added { .. }),
        "nothing is asked of a node that is gone"
    );
}

#[gpui::test]
fn a_key_the_node_says_was_removed_offers_a_new_key_and_one_press_makes_one_for_the_next_request(
    cx: &mut TestAppContext,
) {
    let mut page = open_replacing(cx, Words::English);
    page.node.lock().unwrap().ask_failure = Some(NodeFailure::KeyRevoked);
    page.click("pair-ask");
    assert!(page.is_drawn("pair-key-removed"));
    assert!(page.is_drawn("pair-new-key"));
    assert_eq!(
        page.keys.made.load(Ordering::SeqCst),
        1,
        "nothing is made until a person presses"
    );
    // Two presses before the first is answered make one key.
    page.view.update(page.visual, |view, cx| {
        view.press_new_key(cx);
        view.press_new_key(cx);
    });
    assert!(
        page.view
            .read_with(page.visual, |view, _| view.is_making_key())
    );
    page.visual.run_until_parked();
    assert_eq!(page.keys.made.load(Ordering::SeqCst), 2);
    assert!(
        !page
            .view
            .read_with(page.visual, |view, _| view.is_making_key())
    );
    // The page starts again at the name, and nothing of the refused request is shown.
    assert!(matches!(
        page.screen(),
        Screen::NotAdded { failure: None, .. }
    ));
    assert!(page.is_drawn("pair-ask"));
    // What the page draws is a function of its screen: with the screen started again, the refused request's sentence has no place.
    assert!(
        !page
            .view
            .read_with(page.visual, |view, _| view.offers_new_key())
    );
    // The next request is a fresh one, for the new key and its own code.
    page.node.lock().unwrap().ask_failure = None;
    page.click("pair-ask");
    let asked = page.asked();
    assert_eq!(asked.len(), 2);
    assert_eq!(asked[1].public_key, numbered(2));
    assert_eq!(page.screen().code(), Some(numbered(2).pairing_code()));
    // The book keeps the new key as the pair's and the refused one as retired.
    let book = page.keys.book.lock().unwrap().clone();
    assert_eq!(book.find(&scope()).unwrap().public(), &numbered(2));
    assert_eq!(book.retired(&scope()).len(), 1);
    assert_eq!(book.retired(&scope())[0].public(), &numbered(1));
}

#[gpui::test]
fn a_press_for_a_new_key_asks_nothing_unless_the_node_said_the_key_was_removed(
    cx: &mut TestAppContext,
) {
    let mut page = open_replacing(cx, Words::English);
    page.view
        .update(page.visual, |view, cx| view.press_new_key(cx));
    assert!(
        !page
            .view
            .read_with(page.visual, |view, _| view.is_making_key()),
        "the page itself starts nothing for a key the node did not say was removed"
    );
    page.visual.run_until_parked();
    assert_eq!(
        page.keys.made.load(Ordering::SeqCst),
        1,
        "nothing was refused yet"
    );
    page.node.lock().unwrap().ask_failure = Some(NodeFailure::Unreachable);
    page.click("pair-ask");
    page.view
        .update(page.visual, |view, cx| view.press_new_key(cx));
    assert!(
        !page
            .view
            .read_with(page.visual, |view, _| view.is_making_key()),
        "an unreachable node starts nothing either"
    );
    page.visual.run_until_parked();
    assert_eq!(
        page.keys.made.load(Ordering::SeqCst),
        1,
        "an unreachable node is no removed key"
    );
    assert!(
        !page
            .view
            .read_with(page.visual, |view, _| view.is_making_key())
    );
}

#[gpui::test]
fn no_request_goes_while_a_new_key_is_made_and_a_key_that_could_not_be_made_may_be_asked_again(
    cx: &mut TestAppContext,
) {
    let mut page = open_replacing(cx, Words::English);
    page.node.lock().unwrap().ask_failure = Some(NodeFailure::KeyRevoked);
    page.click("pair-ask");
    page.keys.fails.store(true, Ordering::SeqCst);
    page.view.update(page.visual, |view, cx| {
        view.press_new_key(cx);
        view.press_ask(cx);
    });
    page.visual.run_until_parked();
    assert_eq!(
        page.asked().len(),
        1,
        "no request goes while the key is made"
    );
    // It could not be made: the page says so, the old key and the book are as they were, and the person may press again.
    assert!(page.is_drawn("pair-new-key-failed"));
    assert_eq!(page.keys.made.load(Ordering::SeqCst), 1);
    assert_eq!(page.keys.dropped.load(Ordering::SeqCst), 0);
    assert_eq!(
        page.keys
            .book
            .lock()
            .unwrap()
            .find(&scope())
            .unwrap()
            .public(),
        &numbered(1)
    );
    page.keys.fails.store(false, Ordering::SeqCst);
    page.click("pair-new-key");
    assert_eq!(page.keys.made.load(Ordering::SeqCst), 2);
    assert!(
        !page
            .view
            .read_with(page.visual, |view, _| view.is_new_key_failed),
        "a key that was made takes the failed sentence away"
    );
}

fn numbered_backend(keys: &Keys, node: &Arc<Mutex<NodeState>>) -> KeyAndNode<Counted, Node> {
    replacing_backend(
        keys,
        Node {
            state: node.clone(),
            scope: scope(),
            kept: kept_for("https://node.example", "alice"),
        },
    )
}

#[test]
fn the_backend_makes_a_key_only_after_its_own_key_was_refused_and_the_old_key_is_dropped_by_it() {
    let (keys, node) = (Keys::default(), Arc::new(Mutex::new(NodeState::default())));
    let mut backend = numbered_backend(&keys, &node);
    let start = Screen::start("Desk");
    assert!(!backend.replace_key(), "nothing was asked yet");
    // Each other answer, and a sign-in that is gone, leave nothing to replace.
    node.lock().unwrap().ask_failure = Some(NodeFailure::Unreachable);
    backend.ask(&start, "Desk");
    assert!(!backend.replace_key());
    // The refusal, then a later answer that is not one: the key is no longer the refused one.
    node.lock().unwrap().ask_failure = Some(NodeFailure::KeyRevoked);
    backend.ask(&start, "Desk");
    node.lock().unwrap().ask_failure = Some(NodeFailure::SignInGone);
    backend.ask(&start, "Desk");
    assert!(!backend.replace_key());
    assert_eq!(keys.made.load(Ordering::SeqCst), 1);
    // The refusal: the new key takes its place and the old one is dropped in that very step.
    node.lock().unwrap().ask_failure = Some(NodeFailure::KeyRevoked);
    backend.ask(&start, "Desk");
    assert_eq!(keys.dropped.load(Ordering::SeqCst), 0);
    assert!(backend.replace_key());
    assert_eq!(
        keys.dropped.load(Ordering::SeqCst),
        1,
        "the old key is gone"
    );
    assert_eq!(keys.made.load(Ordering::SeqCst), 2);
    // Nothing is left to replace: a second call makes no third key.
    assert!(!backend.replace_key());
    assert_eq!(keys.made.load(Ordering::SeqCst), 2);
}

#[test]
fn a_key_of_a_backend_that_was_never_refused_is_not_replaced_by_another_backends_refusal() {
    let (keys, node) = (Keys::default(), Arc::new(Mutex::new(NodeState::default())));
    let mut refused = numbered_backend(&keys, &node);
    node.lock().unwrap().ask_failure = Some(NodeFailure::KeyRevoked);
    refused.ask(&Screen::start("Desk"), "Desk");
    // The sign-in ends and a new one builds another backend: its first press makes nothing.
    let mut again = numbered_backend(&keys, &node);
    let made = keys.made.load(Ordering::SeqCst);
    assert!(!again.replace_key());
    assert_eq!(keys.made.load(Ordering::SeqCst), made);
}

#[gpui::test]
fn no_other_failure_offers_a_new_key(cx: &mut TestAppContext) {
    for failure in [
        NodeFailure::Unreachable,
        NodeFailure::Refused,
        NodeFailure::Other,
        NodeFailure::SignInGone,
    ] {
        let mut page = open(cx, Words::English);
        page.node.lock().unwrap().ask_failure = Some(failure);
        page.click("pair-ask");
        assert!(!page.is_drawn("pair-new-key"), "{failure:?}");
        assert!(!page.is_drawn("pair-key-removed"), "{failure:?}");
    }
}

#[gpui::test]
fn a_key_the_node_says_was_removed_is_never_added_and_never_signs(cx: &mut TestAppContext) {
    let mut page = open(cx, Words::English);
    page.node.lock().unwrap().ask_failure = Some(NodeFailure::KeyRevoked);
    page.click("pair-ask");
    assert!(matches!(
        page.screen(),
        Screen::NotAdded {
            failure: Some(Failure::KeyRemoved),
            ..
        }
    ));
    // Even a list that shows the key (which a node that removed it does not give) reads nothing for a page not waiting.
    page.node.lock().unwrap().lists_the_key = true;
    page.wait(30);
    assert!(matches!(page.screen(), Screen::NotAdded { .. }));
    assert!(!page.take_signing());
    assert!(page.holds_key());
}

fn the_lead() -> Place {
    Place {
        org: "acme".into(),
        team: "app".into(),
        talk_with: TalkWith::new("lead").unwrap(),
    }
}

fn backend_of(node: Node) -> KeyAndNode<Raw, Node> {
    let key = make_device_key(&mut Store, &KeyBook::default(), &scope())
        .map(|(_, key)| key)
        .unwrap_or_else(|refused| panic!("a key is made: {refused:?}"));
    KeyAndNode::new(key, node)
}

/// The key moves into the signing state only for the pair its node's client says, and the post it gives goes through that
/// client and no other: two signed-in clients are never crossed.
#[test]
fn the_signing_and_the_post_are_one_clients_and_a_key_of_another_pair_is_refused() {
    use super::Backend;
    let (first, second) = (
        Arc::new(Mutex::new(NodeState::default())),
        Arc::new(Mutex::new(NodeState::default())),
    );
    // The first client is signed in as alice at this node, for whom the key was made; the second as bob.
    let alices = Node {
        state: first.clone(),
        scope: scope(),
        kept: kept_for("https://node.example", "alice"),
    };
    let bobs = Node {
        state: second.clone(),
        scope: scope(),
        kept: kept_for("https://node.example", "bob"),
    };
    assert!(
        Box::new(backend_of(bobs)).into_signing().is_none(),
        "a key of alice's pair is not bob's signer"
    );
    let signers = Box::new(backend_of(alices))
        .into_signing()
        .expect("the pair the client says");
    assert!(matches!(signers.messages, TalkSigning::Ready(_)));
    let _ = (signers.post)(&the_lead())(b"{}");
    assert_eq!(
        first.lock().unwrap().posts.len(),
        1,
        "the post goes through the client the key's pair came from"
    );
    assert!(
        second.lock().unwrap().posts.is_empty(),
        "and through no other"
    );
}
