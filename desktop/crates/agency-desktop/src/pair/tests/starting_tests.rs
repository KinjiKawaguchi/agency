//! The page whose key is started by its first press (`StartsOnAsk`): nothing is made before a press that asks, a failed start
//! asks nothing and says why, and a key that was started is the one the page asks with.
use super::super::starting::{NodeOf, StartsOnAsk, keys_not_started_line};
use super::*;
use desktop_decide::{Holds, NotStarted, Refusal, Unavailable};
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
pub(super) fn starting(
    keys: &Keys,
    state: &Arc<Mutex<NodeState>>,
    holds: &Holds,
) -> StartsOnAsk<NumberedStore, MemoryBook, Node> {
    StartsOnAsk::new(
        NumberedStore(keys.clone()),
        MemoryBook(keys.book.clone()),
        qualified(),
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
        qualified(),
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
    assert_eq!(failure_of(&refused), Some(Failure::PairInUse));
    assert_eq!(keys.made.load(Ordering::SeqCst), 0);
    assert!(state.lock().unwrap().asked.is_empty());
    drop(held);
    assert!(matches!(
        backend.ask(&start, "Desk app"),
        Screen::Waiting { .. }
    ));
}

/// A book that keeps the pair's key 1, which the store no longer holds (`NumberedStore` opens no key): the first backend made
/// it and asked with it, and is gone.
fn book_with_a_lost_key(keys: &Keys) {
    let state = Arc::new(Mutex::new(NodeState::default()));
    let mut first = starting(keys, &state, &Holds::default());
    assert!(matches!(
        first.ask(&Screen::start("Desk app"), "Desk app"),
        Screen::Waiting { .. }
    ));
    assert_eq!(keys.made.load(Ordering::SeqCst), 1);
}

fn kept_public(keys: &Keys) -> PublicKey {
    keys.book
        .lock()
        .unwrap()
        .find(&scope())
        .unwrap()
        .public()
        .clone()
}

#[test]
fn a_key_the_book_keeps_and_the_store_lost_is_said_lost_and_replaced_only_on_the_persons_press() {
    let keys = Keys::default();
    book_with_a_lost_key(&keys);
    let state = Arc::new(Mutex::new(NodeState::default()));
    let mut backend = starting(&keys, &state, &Holds::default());
    let start = Screen::start("Desk app");
    for _ in 0..2 {
        let lost = backend.ask(&start, "Desk app");
        assert_eq!(
            failure_of(&lost),
            Some(Failure::KeysNotStarted(NotStarted::Key(Unavailable::Gone)))
        );
        assert!(failure_of(&lost).is_some_and(Failure::offers_new_key));
        assert_eq!(
            keys.made.load(Ordering::SeqCst),
            1,
            "a press that asks never replaces the key"
        );
        assert_eq!(kept_public(&keys), numbered(1));
    }
    assert!(state.lock().unwrap().asked.is_empty());
    assert!(backend.replace_key(), "the press for a new key makes one");
    assert_eq!(keys.made.load(Ordering::SeqCst), 2);
    assert_eq!(kept_public(&keys), numbered(2));
    let book = keys.book.lock().unwrap().clone();
    assert!(
        book.retired(&scope())
            .iter()
            .any(|record| *record.public() == numbered(1)),
        "the lost key is kept as retired, for the run that forgets it"
    );
    assert!(matches!(
        backend.ask(&start, "Desk app"),
        Screen::Waiting { .. }
    ));
    let asked = state.lock().unwrap().asked.clone();
    assert_eq!(asked.len(), 1);
    assert_eq!(
        asked[0].public_key,
        numbered(2),
        "the request is the new key's"
    );
}

#[test]
fn no_new_key_is_made_unless_the_last_start_found_the_key_lost() {
    let keys = Keys::default();
    let state = Arc::new(Mutex::new(NodeState::default()));
    let mut unstarted = starting(&keys, &state, &Holds::default());
    assert!(!unstarted.replace_key());
    assert_eq!(keys.made.load(Ordering::SeqCst), 0);
    book_with_a_lost_key(&keys);
    // A start that ended otherwise (the pair held) takes the offer back.
    let holds = Holds::default();
    let mut backend = starting(&keys, &state, &holds);
    let start = Screen::start("Desk app");
    assert!(failure_of(&backend.ask(&start, "Desk app")).is_some_and(Failure::offers_new_key));
    let held = holds.claim(&scope()).unwrap();
    assert_eq!(
        failure_of(&backend.ask(&start, "Desk app")),
        Some(Failure::PairInUse)
    );
    drop(held);
    assert!(!backend.replace_key());
    assert_eq!(keys.made.load(Ordering::SeqCst), 1);
    assert_eq!(kept_public(&keys), numbered(1));
}

#[test]
fn a_press_for_a_new_key_that_makes_none_keeps_the_offer_and_can_be_pressed_again() {
    let keys = Keys::default();
    book_with_a_lost_key(&keys);
    let state = Arc::new(Mutex::new(NodeState::default()));
    let mut backend = starting(&keys, &state, &Holds::default());
    let start = Screen::start("Desk app");
    assert!(failure_of(&backend.ask(&start, "Desk app")).is_some_and(Failure::offers_new_key));
    keys.fails.store(true, Ordering::SeqCst);
    assert!(!backend.replace_key());
    assert_eq!(kept_public(&keys), numbered(1), "the book is as it was");
    keys.fails.store(false, Ordering::SeqCst);
    assert!(backend.replace_key());
    assert_eq!(kept_public(&keys), numbered(2));
}

/// A store of numbered keys whose every open but the machine's key's answers what the test says.
struct OpenAnswers(NumberedStore, Arc<Mutex<StoreFailure>>);

impl KeyStore for OpenAnswers {
    type Key = Counted;

    fn open(&mut self, reference: &str) -> Result<HeldKey<Counted>, StoreFailure> {
        machine_key_at(reference, &Arc::default()).ok_or(*self.1.lock().unwrap())
    }

    fn create(&mut self, reference: &str) -> Result<HeldKey<Counted>, StoreFailure> {
        self.0.create(reference)
    }

    fn delete(&mut self, reference: &str) {
        self.0.delete(reference);
    }
}

#[test]
fn a_press_for_a_new_key_replaces_only_a_key_found_lost_again_and_not_one_that_failed_to_open() {
    let keys = Keys::default();
    book_with_a_lost_key(&keys);
    let answer = Arc::new(Mutex::new(StoreFailure::Missing));
    let state = Arc::new(Mutex::new(NodeState::default()));
    let mut backend = StartsOnAsk::new(
        OpenAnswers(NumberedStore(keys.clone()), answer.clone()),
        MemoryBook(keys.book.clone()),
        qualified(),
        node_of(&state),
        Holds::default(),
    );
    let start = Screen::start("Desk app");
    assert!(failure_of(&backend.ask(&start, "Desk app")).is_some_and(Failure::offers_new_key));
    // The key is there again, and the platform failed to open it this time: it is not lost, and nothing is made in its place.
    *answer.lock().unwrap() = StoreFailure::Failed;
    assert!(!backend.replace_key());
    assert_eq!(keys.made.load(Ordering::SeqCst), 1);
    assert_eq!(kept_public(&keys), numbered(1));
    // Gone again: the next press makes the new key.
    *answer.lock().unwrap() = StoreFailure::Missing;
    assert!(backend.replace_key());
    assert_eq!(kept_public(&keys), numbered(2));
}

/// A page whose pair an earlier page still holds says the key is in use, in its own words.
#[gpui::test]
fn the_page_says_the_key_is_in_use_while_another_holds_the_pair(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (keys, state) = (Keys::default(), Arc::new(Mutex::new(NodeState::default())));
    let holds = Holds::default();
    let _held = holds.claim(&scope()).unwrap();
    let backend: Box<dyn Backend> = Box::new(starting(&keys, &state, &holds));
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
    let said = view.unwrap().read_with(visual, |page, _| page.state_line());
    assert_eq!(said, Words::English.pairing_key_in_use());
    assert!(visual.debug_bounds("pair-new-key").is_none());
}

#[test]
fn a_page_whose_pair_is_held_says_the_key_is_in_use_and_starts_once_it_is_let_go() {
    let keys = Keys::default();
    let state = Arc::new(Mutex::new(NodeState::default()));
    let holds = Holds::default();
    let mut first = starting(&keys, &state, &holds);
    let start = Screen::start("Desk app");
    assert!(matches!(
        first.ask(&start, "Desk app"),
        Screen::Waiting { .. }
    ));
    let mut second = starting(&keys, &state, &holds);
    let in_use = second.ask(&start, "Desk app");
    assert_eq!(failure_of(&in_use), Some(Failure::PairInUse));
    assert!(!failure_of(&in_use).is_some_and(Failure::offers_new_key));
    for words in [Words::English, Words::Japanese] {
        assert_ne!(words.pairing_key_in_use(), words.pairing_key_unusable());
    }
    drop(first);
    // Let go, the second page starts: it reads the book and opens the key the first one made (this store opens none, so it
    // finds it gone), and makes none of its own.
    assert_eq!(
        failure_of(&second.ask(&start, "Desk app")),
        Some(Failure::KeysNotStarted(NotStarted::Key(Unavailable::Gone)))
    );
    assert_eq!(keys.made.load(Ordering::SeqCst), 1);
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
        NotStarted::MachineNotQualified | NotStarted::Key(_) => {
            unreachable!("not a failure of the book")
        }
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
            qualified(),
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
            keys_not_started_line(words, NotStarted::MachineNotQualified),
            words.pairing_machine_not_qualified()
        );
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
            Unavailable::Refused(Refusal::NotHardware),
        ] {
            assert_eq!(
                keys_not_started_line(words, NotStarted::Key(unavailable)),
                words.pairing_key_lost()
            );
        }
        for unavailable in [
            Unavailable::Changed,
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

/// On a machine with no record that qualifies it, no press makes a key, asks the node or offers a new key, though the store
/// would make one that qualifies and the book keeps one.
#[test]
fn a_machine_with_no_record_makes_no_key_asks_nothing_and_offers_none() {
    let keys = Keys::default();
    for is_a_key_kept in [false, true] {
        if is_a_key_kept {
            book_with_a_lost_key(&keys);
        }
        let made = keys.made.load(Ordering::SeqCst);
        let state = Arc::new(Mutex::new(NodeState::default()));
        let mut backend = StartsOnAsk::new(
            NumberedStore(keys.clone()),
            MemoryBook(keys.book.clone()),
            Box::new(MachineRecord(None)),
            node_of(&state),
            Holds::default(),
        );
        let screen = backend.ask(&Screen::start("Desk app"), "Desk app");
        let failure = failure_of(&screen);
        assert_eq!(
            failure,
            Some(Failure::KeysNotStarted(NotStarted::MachineNotQualified))
        );
        assert!(!failure.is_some_and(Failure::offers_new_key));
        assert!(!backend.replace_key());
        assert!(Box::new(backend).into_signing().is_none());
        assert_eq!(keys.made.load(Ordering::SeqCst), made);
        assert!(state.lock().unwrap().asked.is_empty());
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
            qualified(),
            node_of(&state),
            Holds::default(),
        ));
        let words = Words::English;
        let mut view = None;
        let (_, visual) = cx.add_window_view(|window, cx| {
            let page = cx
                .new(|cx| PairView::new(only(backend), PairingSystem::Windows, words, window, cx));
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
