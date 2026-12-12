//! The pair of a page's key is held for as long as its backend lives: a run that forgets pending keys finds the pair held
//! while a page may ask, and an ask is in flight, and forgets only once the page is gone (P13 of #2138).
use super::*;
use desktop_decide::{AccountOrgs, Holds, Kept, NotForgotten, forget_unheld_pending_key};

impl AccountOrgs for Node {
    fn orgs(&mut self) -> Result<Vec<Id>, NodeFailure> {
        Ok(vec![Id::parse("acme").unwrap()])
    }
}

/// The book that keeps the key a page was opened with, in memory, and the backend that holds the pair of that key.
fn held_backend(holds: &Holds, node: Node) -> (KeyAndNode<Raw, Node>, Arc<Mutex<KeyBook>>) {
    let (book, key) = make_device_key(&mut Store, &KeyBook::default(), &scope())
        .unwrap_or_else(|refused| panic!("a key is made: {refused:?}"));
    let hold = holds.claim(&scope()).expect("nothing holds the pair yet");
    (
        KeyAndNode::new(key, node).holding(hold),
        Arc::new(Mutex::new(book)),
    )
}

fn node_of(state: &Arc<Mutex<NodeState>>) -> Node {
    Node {
        state: state.clone(),
        scope: scope(),
        kept: kept_for("https://node.example", "alice"),
    }
}

fn forget(
    book: &Arc<Mutex<KeyBook>>,
    state: &Arc<Mutex<NodeState>>,
    holds: &Holds,
) -> Result<(), NotForgotten> {
    forget_unheld_pending_key(
        &mut Store,
        &mut MemoryBook(book.clone()),
        &mut node_of(state),
        holds,
    )
}

#[test]
fn a_pending_key_is_kept_while_a_page_holds_its_backend_and_forgotten_once_the_page_is_gone() {
    let state = Arc::new(Mutex::new(NodeState::default()));
    let holds = Holds::default();
    let (backend, book) = held_backend(&holds, node_of(&state));
    let page: Box<dyn Backend> = Box::new(backend);
    assert_eq!(forget(&book, &state, &holds), Err(NotForgotten::Held));
    assert!(
        book.lock().unwrap().find(&scope()).is_some(),
        "the record stays while the page holds the key"
    );
    assert_eq!(state.lock().unwrap().reads, 0, "the node is not even read");
    drop(page);
    assert_eq!(forget(&book, &state, &holds), Ok(()));
    assert!(book.lock().unwrap().find(&scope()).is_none());
}

#[test]
fn a_page_that_asked_keeps_the_pair_and_its_request_keeps_the_key_after_the_page_is_gone() {
    let state = Arc::new(Mutex::new(NodeState::default()));
    let holds = Holds::default();
    let (backend, book) = held_backend(&holds, node_of(&state));
    let mut page: Box<dyn Backend> = Box::new(backend);
    // The page's steps run on a thread of their own and lock the backend, and the backend is what holds the pair: whatever
    // the step is doing, the run meets the pair held.
    let asked = page.ask(&Screen::start("Work laptop"), "Work laptop");
    assert!(matches!(asked, Screen::Waiting { .. }));
    assert_eq!(forget(&book, &state, &holds), Err(NotForgotten::Held));
    drop(page);
    // The node holds the request this key made: that is its evidence, and the key is kept.
    assert_eq!(
        forget(&book, &state, &holds),
        Err(NotForgotten::Kept(Kept::Requested))
    );
    assert!(book.lock().unwrap().find(&scope()).is_some());
}

#[test]
fn the_pair_is_let_go_when_the_key_is_given_up_for_signing() {
    let state = Arc::new(Mutex::new(NodeState::default()));
    let holds = Holds::default();
    let (backend, _) = held_backend(&holds, node_of(&state));
    assert!(holds.is_held(&scope()));
    let signers = Box::new(backend).into_signing();
    assert!(signers.is_some(), "the pair the client says");
    assert!(!holds.is_held(&scope()), "nothing of the backend stays");
}
