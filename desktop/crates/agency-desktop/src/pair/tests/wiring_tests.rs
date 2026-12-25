//! The page as the app wires it: making it (the store, the book in its folder, the node) opens and writes nothing, the book is
//! in the app's own directory, and a key the book keeps and the store lost offers a new key on the page.
use super::super::starting::NodeOf;
use super::super::wiring::{book_folder, node_of_sign_in, on_qualified_machine, starting_backend};
use super::starting_tests::starting;
use super::*;
use desktop_client::Token;
use desktop_client::signin::{StoreError, TokenStore};
use desktop_decide::{
    Awaited, Check, Finding, Holds, Record, Verdict, Versions, keep_machine_record,
};
use std::path::{Path, PathBuf};

/// A store that counts every call: building and drawing the page must make none.
#[derive(Clone, Default)]
struct CountingStore(Arc<AtomicUsize>);

impl KeyStore for CountingStore {
    type Key = Counted;

    fn open(&mut self, _: &str) -> Result<HeldKey<Counted>, StoreFailure> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Err(StoreFailure::Missing)
    }

    fn create(&mut self, _: &str) -> Result<HeldKey<Counted>, StoreFailure> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Err(StoreFailure::Failed)
    }

    fn delete(&mut self, _: &str) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// A folder of the test's own under the system's temporary one, removed before and after.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "agency-desktop-wiring-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[gpui::test]
fn making_and_drawing_the_page_opens_no_key_reads_no_sign_in_and_writes_nothing(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_component::init);
    let folder = Folder::new("unasked");
    let book = book_folder(&folder.0);
    let store = CountingStore::default();
    let sign_ins = Arc::new(AtomicUsize::new(0));
    let state = Arc::new(Mutex::new(NodeState::default()));
    let node_of: NodeOf<Node> = {
        let (sign_ins, state) = (sign_ins.clone(), state.clone());
        Box::new(move || {
            sign_ins.fetch_add(1, Ordering::SeqCst);
            Some(Node {
                state: state.clone(),
                scope: scope(),
                kept: kept_for("https://node.example", "alice"),
            })
        })
    };
    let backend = starting_backend(store.clone(), book.clone(), node_of, Holds::default());
    let (_, visual) = cx.add_window_view(|window, cx| {
        let page = cx.new(|cx| {
            PairView::new(
                only(backend),
                PairingSystem::Windows,
                Words::English,
                window,
                cx,
            )
        });
        Root::new(page, window, cx)
    });
    visual.run_until_parked();
    assert!(
        visual.debug_bounds("pair-ask").is_some(),
        "the page is drawn"
    );
    assert_eq!(
        store.0.load(Ordering::SeqCst),
        0,
        "no key is opened or made"
    );
    assert_eq!(
        sign_ins.load(Ordering::SeqCst),
        0,
        "the sign-in is not read"
    );
    assert!(
        !folder.0.exists(),
        "nothing is written: not even the book's folder"
    );
    // The first press is what reads them.
    let bounds = visual.debug_bounds("pair-ask").unwrap();
    visual.simulate_click(bounds.center(), Modifiers::default());
    visual.run_until_parked();
    assert_eq!(sign_ins.load(Ordering::SeqCst), 1);
    assert!(store.0.load(Ordering::SeqCst) > 0);
    assert!(book.is_dir());
}

/// A store whose every key passes `qualify` signs nothing on a machine with no record of a run that passed: no backend is made,
/// so the frame has no page and the boxes say the app cannot sign. With the record, the same store opens the page.
#[test]
fn a_key_that_would_qualify_is_not_used_on_a_machine_with_no_passed_record() {
    const PROVIDER: &str = "Example provider";
    let folder = Folder::new("machine-record");
    let path = folder.0.join("qualification.json");
    let state = Arc::new(Mutex::new(NodeState::default()));
    let keys = Keys::default();
    let backends = |record: Option<&Path>| {
        let (keys, state) = (keys.clone(), state.clone());
        on_qualified_machine(record, PROVIDER, |_| {
            Box::new(move || Box::new(starting(&keys, &state, &Holds::default())))
        })
    };
    let record = |verdict: Verdict| Record {
        versions: Versions {
            os: "ExampleOS 1.0".to_owned(),
            provider: PROVIDER.to_owned(),
        },
        public_key: "p256:key".to_owned(),
        checks: Check::ALL
            .map(|check| Finding {
                check,
                verdict: verdict.clone(),
            })
            .to_vec(),
    };
    assert!(backends(None).is_none(), "no folder for a record");
    assert!(backends(Some(&path)).is_none(), "no record");
    keep_machine_record(&path, &record(Verdict::NotRun)).unwrap();
    assert!(backends(Some(&path)).is_none(), "no run that passed");
    assert_eq!(keys.made.load(Ordering::SeqCst), 0);

    keep_machine_record(&path, &record(Verdict::Passed)).unwrap();
    let new_backend = backends(Some(&path)).expect("the machine is qualified");
    let screen = new_backend().ask(&Screen::start("Desk app"), "Desk app");
    assert!(matches!(screen, Screen::Waiting { .. }));
    assert_eq!(keys.made.load(Ordering::SeqCst), 1, "the same store's key");
}

#[test]
fn the_book_is_a_folder_of_its_own_in_the_apps_directory() {
    assert_eq!(
        book_folder(Path::new("/c/agency")),
        PathBuf::from("/c/agency/keys")
    );
}

#[gpui::test]
fn a_key_the_store_lost_says_so_and_the_page_offers_a_new_key(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let keys = Keys::default();
    // A book that keeps key 1, which the store no longer holds (`NumberedStore` opens none).
    let state = Arc::new(Mutex::new(NodeState::default()));
    let mut first = starting(&keys, &state, &Holds::default());
    assert!(matches!(
        first.ask(&Screen::start("Desk app"), "Desk app"),
        Screen::Waiting { .. }
    ));
    drop(first);
    let backend: Box<dyn Backend> = Box::new(starting(&keys, &state, &Holds::default()));
    let mut view = None;
    let (_, visual) = cx.add_window_view(|window, cx| {
        let page = cx.new(|cx| {
            PairView::new(
                only(backend),
                PairingSystem::Windows,
                Words::English,
                window,
                cx,
            )
        });
        view = Some(page.clone());
        Root::new(page, window, cx)
    });
    visual.run_until_parked();
    let bounds = visual.debug_bounds("pair-ask").unwrap();
    visual.simulate_click(bounds.center(), Modifiers::default());
    visual.run_until_parked();
    let page = view.unwrap();
    let said = page.read_with(visual, |page, _| page.state_line());
    assert_eq!(said, Words::English.pairing_key_lost());
    let bounds = visual
        .debug_bounds("pair-new-key")
        .expect("the page offers a new key");
    assert_eq!(keys.made.load(Ordering::SeqCst), 1);
    visual.simulate_click(bounds.center(), Modifiers::default());
    visual.run_until_parked();
    assert_eq!(
        keys.made.load(Ordering::SeqCst),
        2,
        "the press made a new key"
    );
    assert!(
        visual.debug_bounds("pair-ask").is_some(),
        "the page starts again at the name, to ask with the new key"
    );
}

/// A token store with at most one token, for one key, and one that cannot be read.
struct OneToken(Option<(TokenKey, String)>, bool);

impl TokenStore for OneToken {
    fn account_of(&self, _: &NodeOrigin) -> Result<Option<String>, StoreError> {
        Ok(None)
    }

    fn check(&self) -> Result<(), StoreError> {
        Ok(())
    }

    fn load(&self, key: &TokenKey) -> Result<Option<Token>, StoreError> {
        if self.1 {
            return Err(StoreError::Failed);
        }
        Ok(self
            .0
            .as_ref()
            .filter(|(kept, _)| kept == key)
            .map(|(_, token)| Token::new(token).unwrap()))
    }

    fn save(&self, _: &TokenKey, _: &Token) -> Result<(), StoreError> {
        Ok(())
    }

    fn discard(&self, _: &TokenKey) -> Result<(), StoreError> {
        Ok(())
    }
}

#[test]
fn the_node_is_the_kept_sign_ins_and_none_when_it_is_not_kept() {
    let origin = NodeOrigin::new("https://node.example").unwrap();
    let alice = kept_for("https://node.example", "alice");
    let kept: Arc<dyn TokenStore> =
        Arc::new(OneToken(Some((alice.clone(), "t0ken".into())), false));
    let node = node_of_sign_in(&origin, &kept, &alice)().expect("the sign-in is kept");
    assert_eq!(*node.scope(), scope(), "the pair is the token's");
    let bob = kept_for("https://node.example", "bob");
    assert!(
        node_of_sign_in(&origin, &kept, &bob)().is_none(),
        "no token for bob"
    );
    let elsewhere = NodeOrigin::new("https://other.example").unwrap();
    assert!(
        node_of_sign_in(&elsewhere, &kept, &alice)().is_none(),
        "a token goes only to the node it was kept for"
    );
    let unreadable: Arc<dyn TokenStore> = Arc::new(OneToken(None, true));
    assert!(node_of_sign_in(&origin, &unreadable, &alice)().is_none());
}

/// The app gave its key up to sign with, and the store lost it while the app ran: the page the person asks for again is a new
/// one, whose press finds the key lost and offers a new key, with no restart. A page that is not done goes on as it is.
#[gpui::test]
fn a_page_whose_key_was_given_up_starts_again_and_finds_the_key_lost(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let keys = Keys::default();
    let state = Arc::new(Mutex::new(NodeState::default()));
    let made = Arc::new(AtomicUsize::new(0));
    let new_backend: NewBackend = {
        let (keys, state, made) = (keys.clone(), state.clone(), made.clone());
        let holds = Holds::default();
        Box::new(move || {
            made.fetch_add(1, Ordering::SeqCst);
            Box::new(starting(&keys, &state, &holds))
        })
    };
    let mut view = None;
    let (_, visual) = cx.add_window_view(|window, cx| {
        let page = cx.new(|cx| {
            PairView::new(
                new_backend,
                PairingSystem::Windows,
                Words::English,
                window,
                cx,
            )
        });
        view = Some(page.clone());
        Root::new(page, window, cx)
    });
    let page = view.unwrap();
    let press = |visual: &mut VisualTestContext, selector: &'static str| {
        visual.run_until_parked();
        let bounds = visual.debug_bounds(selector).expect(selector);
        visual.simulate_click(bounds.center(), Modifiers::default());
        visual.run_until_parked();
    };
    let start_again = |visual: &mut VisualTestContext| {
        page.update(visual, |page, cx| page.start_again(Awaited::AnyOrg, cx));
        visual.run_until_parked();
    };
    start_again(visual);
    press(visual, "pair-ask");
    start_again(visual);
    assert_eq!(made.load(Ordering::SeqCst), 1, "a page that waits goes on");
    page.update(visual, |page, cx| {
        page.stepped(
            Screen::Added {
                device_id: "d-1".to_owned(),
                listing: Listing::default(),
            },
            None,
            cx,
        );
        assert!(page.take_signing().is_some());
        assert!(!page.holds_key());
    });
    start_again(visual);
    assert_eq!(made.load(Ordering::SeqCst), 2);
    page.read_with(visual, |page, _| {
        assert!(page.holds_key());
        assert_eq!(page.state_line(), Words::English.pairing_not_added());
    });
    // `NumberedStore` opens no key again: the one the book names is lost.
    press(visual, "pair-ask");
    let said = page.read_with(visual, |page, _| page.state_line());
    assert_eq!(said, Words::English.pairing_key_lost());
    assert!(visual.debug_bounds("pair-new-key").is_some());
}
