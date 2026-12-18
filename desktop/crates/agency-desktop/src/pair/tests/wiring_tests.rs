//! The page as the app wires it: making it (the store, the book in its folder, the node) opens and writes nothing, the book is
//! in the app's own directory, a key the book keeps and the store lost offers a new key on the page, and no release builds the
//! Windows key store.
use super::super::starting::NodeOf;
use super::super::wiring::{book_folder, node_of_sign_in, starting_backend};
use super::starting_tests::starting;
use super::*;
use desktop_client::Token;
use desktop_client::signin::{StoreError, TokenStore};
use desktop_decide::Holds;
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
        let page =
            cx.new(|cx| PairView::new(backend, PairingSystem::Windows, Words::English, window, cx));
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
        let page =
            cx.new(|cx| PairView::new(backend, PairingSystem::Windows, Words::English, window, cx));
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

/// The files that build the app a release ships.
fn release_sources() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let release = root.join("desktop/release");
    let mut sources = vec![root.join(".github/workflows/release-desktop.yml")];
    sources.extend(
        std::fs::read_dir(&release)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.is_file()),
    );
    sources
}

#[test]
fn no_release_builds_the_windows_key_store() {
    let sources = release_sources();
    assert!(sources.len() > 1, "the release's files are found");
    for path in sources {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            !text.contains("windows-device-key") && !text.contains("--all-features"),
            "{} builds the Windows key store, which signs only once a machine's qualification is recorded",
            path.display()
        );
    }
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
