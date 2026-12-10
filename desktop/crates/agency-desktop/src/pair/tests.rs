//! The page where this app asks to be added: what a press does, once, and what is said of each way the request ends. The
//! key is a fake store's, the node a fake that answers what the test says and keeps what it was asked.
use super::{Added, Back, KeyAndNode, PairView, SignInAgain};
use agency_proto::client::DeviceRequestInput;
use agency_proto::{Id, PublicKey};
use base64::{Engine, engine::general_purpose::STANDARD};
use desktop_decide::{
    AskedFor, DeviceNode, HeldKey, KeyBook, KeyScope, KeyStore, ListedOrg, Listing, NodeFailure,
    Outcome, ProviderFacts, ProviderKind, RawKey, SignRequest, StoreFailure, make_device_key,
};
use desktop_pairing::{Failure, Screen};
use desktop_words::{PairingSystem, Words};
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use gpui_component::Root;
use p256::ecdsa::SigningKey;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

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
}

/// A node the test keeps hold of.
struct Node {
    state: Arc<Mutex<NodeState>>,
    scope: KeyScope,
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
        Ok(Listing {
            orgs: vec![ListedOrg {
                org: Id::parse("acme").unwrap(),
                keys,
                labels: Vec::new(),
            }],
            node_command: None,
            requests: Some(Vec::new()),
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
}

fn open(cx: &mut TestAppContext, words: Words) -> Page<'_> {
    cx.update(gpui_component::init);
    let node = Arc::new(Mutex::new(NodeState::default()));
    let key = make_device_key(&mut Store, &KeyBook::default(), &scope())
        .map(|(_, key)| key)
        .unwrap_or_else(|refused| panic!("a key is made: {refused:?}"));
    let backend = KeyAndNode::new(
        key,
        Node {
            state: node.clone(),
            scope: scope(),
        },
    );
    let (back, added, sign_in) = (
        Arc::new(AtomicUsize::new(0)),
        Arc::new(AtomicUsize::new(0)),
        Arc::new(AtomicUsize::new(0)),
    );
    let (counted_back, counted_added, counted_sign_in) =
        (back.clone(), added.clone(), sign_in.clone());
    let mut view = None;
    let (_, visual) = cx.add_window_view(|window, cx| {
        let page = cx.new(|cx| {
            PairView::new(
                Arc::new(Mutex::new(backend)),
                PairingSystem::Windows,
                words,
                window,
                cx,
            )
        });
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
