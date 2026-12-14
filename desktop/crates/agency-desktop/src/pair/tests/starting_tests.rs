//! The page whose key is started by its first press (`StartsOnAsk`): nothing is made before a press that asks, a failed start
//! asks nothing and says why, and a key that was started is the one the page asks with.
use super::super::starting::{NodeOf, StartsOnAsk, keys_not_started_line};
use super::*;
use desktop_decide::{Holds, NotStarted, Unavailable};
use std::collections::VecDeque;

/// A book that answers what the test scripted, one answer for each read, and one answer for the write.
struct ScriptedBook {
    loads: VecDeque<Result<KeyBook, BookFailure>>,
    swap: Result<(), BookFailure>,
}

impl BookStore for ScriptedBook {
    fn load(&mut self) -> Result<KeyBook, BookFailure> {
        self.loads.pop_front().unwrap_or(Err(BookFailure::Failed))
    }

    fn swap(&mut self, _: &KeyBook, _: &KeyBook) -> Result<(), BookFailure> {
        self.swap
    }
}

fn node_of(state: &Arc<Mutex<NodeState>>) -> NodeOf<Node> {
    let state = state.clone();
    Box::new(move || {
        Some(Node {
            state: state.clone(),
            scope: scope(),
            kept: kept_for("https://node.example", "alice"),
        })
    })
}

/// A backend over a store of numbered keys and a book in memory, and the pairs in use it claims from.
fn starting(
    keys: &Keys,
    state: &Arc<Mutex<NodeState>>,
    holds: &Holds,
) -> StartsOnAsk<NumberedStore, MemoryBook, Node> {
    StartsOnAsk::new(
        NumberedStore(keys.clone()),
        MemoryBook(keys.book.clone()),
        node_of(state),
        holds.clone(),
    )
}

fn failure_of(screen: &Screen) -> Option<Failure> {
    match screen {
        Screen::NotAdded { failure, .. } => *failure,
        Screen::Waiting { .. } | Screen::Added { .. } => None,
    }
}

#[test]
fn nothing_is_made_before_a_press_that_asks() {
    let (keys, state) = (Keys::default(), Arc::new(Mutex::new(NodeState::default())));
    let mut backend = starting(&keys, &state, &Holds::default());
    let screen = Screen::start("Desk app");
    assert_eq!(backend.read(&screen), screen);
    assert!(!backend.replace_key());
    assert!(Box::new(backend).into_signing().is_none());
    assert_eq!(keys.made.load(Ordering::SeqCst), 0);
    assert!(keys.book.lock().unwrap().find(&scope()).is_none());
}

#[test]
fn a_name_that_is_a_problem_makes_no_key_and_asks_nothing() {
    let (keys, state) = (Keys::default(), Arc::new(Mutex::new(NodeState::default())));
    let mut backend = starting(&keys, &state, &Holds::default());
    let screen = backend.ask(&Screen::start(""), "");
    assert!(matches!(
        screen,
        Screen::NotAdded {
            problem: Some(_),
            failure: None,
            ..
        }
    ));
    assert_eq!(keys.made.load(Ordering::SeqCst), 0);
    assert!(state.lock().unwrap().asked.is_empty());
}

#[test]
fn the_first_press_that_asks_makes_the_key_the_book_names_and_asks_with_it() {
    let (keys, state) = (Keys::default(), Arc::new(Mutex::new(NodeState::default())));
    let holds = Holds::default();
    let mut backend = starting(&keys, &state, &holds);
    let screen = backend.ask(&Screen::start("Desk app"), "Desk app");
    assert!(matches!(screen, Screen::Waiting { .. }));
    assert_eq!(keys.made.load(Ordering::SeqCst), 1);
    let book = keys.book.lock().unwrap().clone();
    let named = book.find(&scope()).expect("the book names the key made");
    assert_eq!(named.public(), &numbered(1));
    let asked = state.lock().unwrap().asked.clone();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].public_key, numbered(1));
    // The pair is held for as long as the backend lives, and let go with it.
    assert!(holds.is_held(&scope()));
    drop(backend);
    assert!(!holds.is_held(&scope()));
}

#[test]
fn a_second_press_asks_with_the_key_already_started_and_makes_none() {
    let (keys, state) = (Keys::default(), Arc::new(Mutex::new(NodeState::default())));
    let mut backend = starting(&keys, &state, &Holds::default());
    let start = Screen::start("Desk app");
    backend.ask(&start, "Desk app");
    backend.ask(&start, "Desk app");
    assert_eq!(keys.made.load(Ordering::SeqCst), 1);
    assert_eq!(state.lock().unwrap().asked.len(), 2);
}

/// The started key is replaced through the same store and book it was started with: once the node says it was removed,
/// a new key is made and the book names it.
#[test]
fn a_started_key_the_node_removed_is_replaced_through_the_store_and_book_it_was_started_with() {
    let (keys, state) = (Keys::default(), Arc::new(Mutex::new(NodeState::default())));
    let mut backend = starting(&keys, &state, &Holds::default());
    state.lock().unwrap().ask_failure = Some(NodeFailure::KeyRevoked);
    backend.ask(&Screen::start("Desk app"), "Desk app");
    assert_eq!(keys.made.load(Ordering::SeqCst), 1);
    assert!(backend.replace_key(), "a removed key is replaced");
    assert_eq!(keys.made.load(Ordering::SeqCst), 2);
    let named = keys.book.lock().unwrap().find(&scope()).cloned();
    assert_eq!(
        named.expect("the book names the new key").public(),
        &numbered(2)
    );
}

#[test]
fn a_key_that_could_not_be_made_asks_nothing_and_the_next_press_starts_again() {
    let (keys, state) = (Keys::default(), Arc::new(Mutex::new(NodeState::default())));
    let holds = Holds::default();
    let mut backend = starting(&keys, &state, &holds);
    keys.fails.store(true, Ordering::SeqCst);
    let start = Screen::start("Desk app");
    let failed = backend.ask(&start, "Desk app");
    assert_eq!(
        failure_of(&failed),
        Some(Failure::KeysNotStarted(NotStarted::Key(
            Unavailable::Failed
        )))
    );
    assert!(state.lock().unwrap().asked.is_empty());
    assert!(
        !holds.is_held(&scope()),
        "a start that made nothing holds nothing"
    );
    keys.fails.store(false, Ordering::SeqCst);
    assert!(matches!(
        backend.ask(&start, "Desk app"),
        Screen::Waiting { .. }
    ));
}

#[test]
fn a_sign_in_that_is_gone_makes_no_key_and_asks_nothing() {
    let keys = Keys::default();
    let holds = Holds::default();
    let mut backend = StartsOnAsk::new(
        NumberedStore(keys.clone()),
        MemoryBook(keys.book.clone()),
        Box::new(|| None::<Node>),
        holds.clone(),
    );
    let screen = backend.ask(&Screen::start("Desk app"), "Desk app");
    assert_eq!(failure_of(&screen), Some(Failure::SignedOut));
    assert_eq!(keys.made.load(Ordering::SeqCst), 0);
    assert!(keys.book.lock().unwrap().find(&scope()).is_none());
    assert!(!holds.is_held(&scope()));
}

#[test]
fn a_pair_that_something_holds_is_not_started() {
    let (keys, state) = (Keys::default(), Arc::new(Mutex::new(NodeState::default())));
    let holds = Holds::default();
    let held = holds.claim(&scope()).expect("nothing holds the pair yet");
    let mut backend = starting(&keys, &state, &holds);
    let start = Screen::start("Desk app");
    let refused = backend.ask(&start, "Desk app");
    assert!(matches!(
        failure_of(&refused),
        Some(Failure::KeysNotStarted(_))
    ));
    assert_eq!(keys.made.load(Ordering::SeqCst), 0);
    assert!(state.lock().unwrap().asked.is_empty());
    drop(held);
    assert!(matches!(
        backend.ask(&start, "Desk app"),
        Screen::Waiting { .. }
    ));
}

/// The ways the book fails a start, each with what the page says: the book that cannot be read, another writer, a write that
/// left the book naming nothing (the key made was deleted), and one whose book cannot be read again (the key was kept).
fn failing_book(kind: NotStarted) -> ScriptedBook {
    let empty = || Ok(KeyBook::default());
    match kind {
        NotStarted::BookUnread => ScriptedBook {
            loads: VecDeque::from([Err(BookFailure::Failed)]),
            swap: Ok(()),
        },
        NotStarted::BookChanged => ScriptedBook {
            loads: VecDeque::from([empty()]),
            swap: Err(BookFailure::Changed),
        },
        NotStarted::BookNotWritten => ScriptedBook {
            loads: VecDeque::from([empty(), empty()]),
            swap: Err(BookFailure::Failed),
        },
        NotStarted::BookNotConfirmed => ScriptedBook {
            loads: VecDeque::from([empty(), Err(BookFailure::Failed)]),
            swap: Err(BookFailure::Failed),
        },
        NotStarted::Key(_) => unreachable!("not a failure of the book"),
    }
}

const BOOK_FAILURES: [NotStarted; 4] = [
    NotStarted::BookUnread,
    NotStarted::BookChanged,
    NotStarted::BookNotWritten,
    NotStarted::BookNotConfirmed,
];

#[test]
fn each_way_the_book_fails_a_start_is_the_failure_the_screen_carries() {
    for why in BOOK_FAILURES {
        let (keys, state) = (Keys::default(), Arc::new(Mutex::new(NodeState::default())));
        let mut backend = StartsOnAsk::new(
            NumberedStore(keys.clone()),
            failing_book(why),
            node_of(&state),
            Holds::default(),
        );
        let screen = backend.ask(&Screen::start("Desk app"), "Desk app");
        assert_eq!(failure_of(&screen), Some(Failure::KeysNotStarted(why)));
        assert!(
            state.lock().unwrap().asked.is_empty(),
            "{why:?} asks nothing"
        );
    }
}

#[test]
fn each_failure_of_the_start_has_its_own_sentence_in_both_languages() {
    for words in [Words::English, Words::Japanese] {
        assert_eq!(
            keys_not_started_line(words, NotStarted::BookUnread),
            words.pairing_keys_unread()
        );
        assert_eq!(
            keys_not_started_line(words, NotStarted::BookChanged),
            words.pairing_keys_changed()
        );
        assert_eq!(
            keys_not_started_line(words, NotStarted::BookNotWritten),
            words.pairing_keys_not_written()
        );
        assert_eq!(
            keys_not_started_line(words, NotStarted::BookNotConfirmed),
            words.pairing_keys_not_confirmed()
        );
        for unavailable in [
            Unavailable::Gone,
            Unavailable::NameTaken,
            Unavailable::Failed,
        ] {
            assert_eq!(
                keys_not_started_line(words, NotStarted::Key(unavailable)),
                words.pairing_key_unusable()
            );
        }
    }
}

/// A page over a backend that starts its key: the line it shows under a failed start is the sentence of that failure.
#[gpui::test]
fn the_page_says_the_sentence_of_the_failure_of_the_start(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    for why in BOOK_FAILURES {
        let state = Arc::new(Mutex::new(NodeState::default()));
        let backend: Box<dyn Backend> = Box::new(StartsOnAsk::new(
            NumberedStore(Keys::default()),
            failing_book(why),
            node_of(&state),
            Holds::default(),
        ));
        let words = Words::English;
        let mut view = None;
        let (_, visual) = cx.add_window_view(|window, cx| {
            let page =
                cx.new(|cx| PairView::new(backend, PairingSystem::Windows, words, window, cx));
            view = Some(page.clone());
            Root::new(page, window, cx)
        });
        visual.run_until_parked();
        let bounds = visual
            .debug_bounds("pair-ask")
            .expect("the button is drawn");
        visual.simulate_click(bounds.center(), Modifiers::default());
        visual.run_until_parked();
        let said = view.unwrap().read_with(visual, |page, _| page.state_line());
        assert_eq!(said, keys_not_started_line(words, why), "{why:?}");
        assert!(state.lock().unwrap().asked.is_empty());
    }
}

/// A second press while the first one's start and request have not ended yet (the step waits off the window's thread, so
/// both presses come before it runs) starts no second key and asks nothing more: the page waits on the one step.
#[gpui::test]
fn a_press_while_the_first_one_waits_makes_no_second_key_and_asks_once(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (keys, state) = (Keys::default(), Arc::new(Mutex::new(NodeState::default())));
    let backend: Box<dyn Backend> = Box::new(starting(&keys, &state, &Holds::default()));
    let mut view = None;
    let (_, visual) = cx.add_window_view(|window, cx| {
        let page =
            cx.new(|cx| PairView::new(backend, PairingSystem::Windows, Words::English, window, cx));
        view = Some(page.clone());
        Root::new(page, window, cx)
    });
    visual.run_until_parked();
    let view = view.unwrap();
    view.update(visual, |page, cx| {
        page.press_ask(cx);
        page.press_ask(cx);
    });
    assert_eq!(keys.made.load(Ordering::SeqCst), 0, "no step has run yet");
    visual.run_until_parked();
    assert_eq!(keys.made.load(Ordering::SeqCst), 1);
    assert_eq!(state.lock().unwrap().asked.len(), 1);
    assert!(matches!(
        view.read_with(visual, |page, _| page.screen().clone()),
        Screen::Waiting { .. }
    ));
}
