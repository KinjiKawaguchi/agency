//! P13 of #2138, the run: a pending key is forgotten only for a pair that nothing holds, on orgs the node names apart from
//! its device listing, with the record removed first and the key deleted after a book read again that no longer names it.
//! A page or an ask that holds the pair keeps its key, and every other way the evidence falls short keeps it too.
mod support;

use agency_proto::client::DeviceRequestInput;
use agency_proto::{Id, PublicKey};
use desktop_decide::{
    AccountOrgs, AskedFor, BookFailure, BookStore, DeviceNode, Holds, Kept, KeyBook, KeyRecord,
    KeyScope, ListedOrg, Listing, NodeFailure, NotForgotten, forget_unheld_pending_key,
    forget_unheld_retired_key,
};
use support::{Call, FakeStore, GOOD_FACTS, id, public, signing_key};

fn scope() -> KeyScope {
    KeyScope::new("https://node.example", id("alice"))
}

/// A book that keeps the test key 7 for the pair, and the store that holds it.
fn pending() -> (KeyBook, FakeStore) {
    let reference = scope().reference();
    let store = FakeStore::new().with_key(&reference, 7, GOOD_FACTS);
    let record = KeyRecord::loaded(reference, public(&signing_key(7)), true);
    (KeyBook::default().with_new(scope(), record).unwrap(), store)
}

/// The book in memory, written only when it is still what the writer read. `rival` is another writer that wins the moment
/// after the book is read; `is_stale` makes every later read give the book that was first read.
struct Books {
    book: KeyBook,
    rival: Option<KeyBook>,
    fails: Option<BookFailure>,
    is_stale: bool,
    first_read: Option<KeyBook>,
    swaps: usize,
}

impl Books {
    fn of(book: KeyBook) -> Self {
        Self {
            book,
            rival: None,
            fails: None,
            is_stale: false,
            first_read: None,
            swaps: 0,
        }
    }
}

impl BookStore for Books {
    fn load(&mut self) -> Result<KeyBook, BookFailure> {
        if let Some(failure) = self.fails {
            return Err(failure);
        }
        if self.is_stale
            && let Some(first) = &self.first_read
        {
            return Ok(first.clone());
        }
        let read = self.book.clone();
        self.first_read.get_or_insert_with(|| read.clone());
        if let Some(rival) = self.rival.take() {
            self.book = rival;
        }
        Ok(read)
    }

    fn swap(&mut self, expected: &KeyBook, new: &KeyBook) -> Result<(), BookFailure> {
        if *expected != self.book {
            return Err(BookFailure::Changed);
        }
        self.book = new.clone();
        self.swaps += 1;
        Ok(())
    }
}

/// The node: what it lists, the orgs it names for the account apart from the listing, and what it was asked.
struct Node {
    scope: KeyScope,
    listed: Vec<ListedOrg>,
    requests: Option<Vec<PublicKey>>,
    account_orgs: Result<Vec<Id>, NodeFailure>,
    list_failure: Option<NodeFailure>,
    holds: Holds,
    reads: usize,
    /// Whether the pair was held at each read of the listing.
    was_held_when_listed: Vec<bool>,
}

impl Node {
    fn new(holds: &Holds) -> Self {
        Self {
            scope: scope(),
            listed: vec![org("acme", &[1])],
            requests: Some(Vec::new()),
            account_orgs: Ok(vec![id("acme")]),
            list_failure: None,
            holds: holds.clone(),
            reads: 0,
            was_held_when_listed: Vec::new(),
        }
    }
}

fn org(name: &str, bytes: &[u8]) -> ListedOrg {
    ListedOrg {
        org: id(name),
        keys: bytes
            .iter()
            .map(|byte| public(&signing_key(*byte)))
            .collect(),
        labels: Vec::new(),
    }
}

impl DeviceNode for Node {
    fn scope(&self) -> &KeyScope {
        &self.scope
    }

    fn ask(&mut self, _: &DeviceRequestInput) -> Result<AskedFor, NodeFailure> {
        panic!("forgetting never asks the node to add a device");
    }

    fn devices(&mut self) -> Result<Listing, NodeFailure> {
        self.reads += 1;
        self.was_held_when_listed
            .push(self.holds.is_held(&self.scope));
        if let Some(failure) = self.list_failure {
            return Err(failure);
        }
        Ok(Listing {
            orgs: self.listed.clone(),
            node_command: None,
            requests: self.requests.clone(),
        })
    }
}

impl AccountOrgs for Node {
    fn orgs(&mut self) -> Result<Vec<Id>, NodeFailure> {
        self.reads += 1;
        self.account_orgs.clone()
    }
}

fn deletes(store: &FakeStore) -> usize {
    store
        .calls
        .iter()
        .filter(|call| matches!(call, Call::Delete(_)))
        .count()
}

#[test]
fn a_key_nobody_holds_is_forgotten_record_first_and_then_the_key() {
    let (book, mut store) = pending();
    let mut books = Books::of(book);
    let holds = Holds::default();
    let mut node = Node::new(&holds);
    assert_eq!(
        forget_unheld_pending_key(&mut store, &mut books, &mut node, &holds),
        Ok(())
    );
    assert!(books.book.find(&scope()).is_none(), "the record is gone");
    assert_eq!(books.swaps, 1);
    assert!(store.keys.is_empty(), "the key is deleted");
    assert_eq!(
        store.calls,
        vec![Call::Delete(scope().reference())],
        "the key is deleted once and nothing else is asked of the store"
    );
}

#[test]
fn a_pair_that_a_page_or_an_ask_holds_keeps_its_key_and_nothing_is_read() {
    let (book, mut store) = pending();
    let mut books = Books::of(book.clone());
    let holds = Holds::default();
    let mut node = Node::new(&holds);
    let page = holds.claim(&scope()).expect("the page takes the pair");
    assert_eq!(
        forget_unheld_pending_key(&mut store, &mut books, &mut node, &holds),
        Err(NotForgotten::Held)
    );
    assert_eq!(
        node.reads, 0,
        "the node is not read for a pair that is held"
    );
    assert_eq!(books.book, book, "the book is as it was");
    assert_eq!(books.swaps, 0);
    assert_eq!(deletes(&store), 0);
    assert!(holds.is_held(&scope()), "the page still holds the pair");
    drop(page);
    assert_eq!(
        forget_unheld_pending_key(&mut store, &mut books, &mut node, &holds),
        Ok(()),
        "once the page is gone and the node shows nobody holds it, the key goes"
    );
}

#[test]
fn the_run_holds_the_pair_while_it_reads_and_lets_go_after_it_ends_however_it_ends() {
    let (book, mut store) = pending();
    let holds = Holds::default();
    let mut books = Books::of(book);
    let mut node = Node::new(&holds);
    forget_unheld_pending_key(&mut store, &mut books, &mut node, &holds).unwrap();
    assert_eq!(
        node.was_held_when_listed,
        vec![true],
        "held during the read"
    );
    assert!(!holds.is_held(&scope()), "let go after a forgetting");
    // A run that keeps the key lets go too, and a page may then take the pair.
    let (book, mut store) = pending();
    let mut books = Books::of(book);
    let mut node = Node::new(&holds);
    node.listed = vec![org("acme", &[7])];
    assert!(forget_unheld_pending_key(&mut store, &mut books, &mut node, &holds).is_err());
    assert!(holds.claim(&scope()).is_some());
}

#[test]
fn the_orgs_are_the_nodes_own_and_an_org_the_listing_misses_keeps_the_key() {
    let (book, mut store) = pending();
    let mut books = Books::of(book);
    let holds = Holds::default();
    let mut node = Node::new(&holds);
    // The node names two orgs for the account and lists devices of one: the listing is not where the orgs come from.
    node.account_orgs = Ok(vec![id("acme"), id("lab")]);
    assert_eq!(
        forget_unheld_pending_key(&mut store, &mut books, &mut node, &holds),
        Err(NotForgotten::Kept(Kept::OrgNotRead(id("lab"))))
    );
    assert_eq!(deletes(&store), 0);
    assert!(books.book.find(&scope()).is_some());
}

#[test]
fn a_node_that_does_not_answer_for_the_orgs_or_the_devices_keeps_the_key() {
    for (is_orgs, failure) in [
        (true, NodeFailure::Unreachable),
        (false, NodeFailure::SignInGone),
    ] {
        let (book, mut store) = pending();
        let mut books = Books::of(book);
        let holds = Holds::default();
        let mut node = Node::new(&holds);
        if is_orgs {
            node.account_orgs = Err(failure);
        } else {
            node.list_failure = Some(failure);
        }
        assert_eq!(
            forget_unheld_pending_key(&mut store, &mut books, &mut node, &holds),
            Err(NotForgotten::Node(failure))
        );
        assert_eq!(deletes(&store), 0);
        assert!(books.book.find(&scope()).is_some());
        assert_eq!(books.swaps, 0);
    }
}

#[test]
fn a_key_a_device_or_an_open_request_names_is_kept() {
    let holds = Holds::default();
    for (listed, requests, kept) in [
        (vec![org("acme", &[7])], Some(vec![]), Kept::Listed),
        (
            vec![org("acme", &[1])],
            Some(vec![public(&signing_key(7))]),
            Kept::Requested,
        ),
        (vec![org("acme", &[1])], None, Kept::RequestsNotSaid),
    ] {
        let (book, mut store) = pending();
        let mut books = Books::of(book);
        let mut node = Node::new(&holds);
        node.listed = listed;
        node.requests = requests;
        assert_eq!(
            forget_unheld_pending_key(&mut store, &mut books, &mut node, &holds),
            Err(NotForgotten::Kept(kept))
        );
        assert_eq!(deletes(&store), 0);
        assert!(books.book.find(&scope()).is_some());
    }
}

#[test]
fn nothing_kept_for_the_pair_reads_nothing_from_the_node() {
    let holds = Holds::default();
    let mut books = Books::of(KeyBook::default());
    let mut store = FakeStore::new();
    let mut node = Node::new(&holds);
    assert_eq!(
        forget_unheld_pending_key(&mut store, &mut books, &mut node, &holds),
        Err(NotForgotten::Kept(Kept::NothingPending))
    );
    assert_eq!(node.reads, 0);
}

#[test]
fn a_book_another_writer_changed_first_keeps_the_key() {
    let (book, mut store) = pending();
    let mut books = Books::of(book);
    // The rival's book names the same pair with another key: the swap finds a book that is not the one that was read.
    let other = KeyRecord::loaded(scope().reference(), public(&signing_key(8)), true);
    books.rival = Some(KeyBook::default().with_new(scope(), other).unwrap());
    let holds = Holds::default();
    let mut node = Node::new(&holds);
    assert_eq!(
        forget_unheld_pending_key(&mut store, &mut books, &mut node, &holds),
        Err(NotForgotten::Book(BookFailure::Changed))
    );
    assert_eq!(deletes(&store), 0);
    assert_eq!(books.swaps, 0);
}

#[test]
fn a_book_that_cannot_be_read_keeps_the_key_and_reads_nothing_from_the_node() {
    let (book, mut store) = pending();
    let mut books = Books::of(book);
    books.fails = Some(BookFailure::Failed);
    let holds = Holds::default();
    let mut node = Node::new(&holds);
    assert_eq!(
        forget_unheld_pending_key(&mut store, &mut books, &mut node, &holds),
        Err(NotForgotten::Book(BookFailure::Failed))
    );
    assert_eq!((node.reads, deletes(&store)), (0, 0));
}

#[test]
fn the_key_is_deleted_only_on_a_book_read_again_that_names_no_key_for_the_pair() {
    let (book, mut store) = pending();
    let mut books = Books::of(book);
    // The book was written, but what is read afterwards is the book as it was: the record is not known to be gone.
    books.is_stale = true;
    let holds = Holds::default();
    let mut node = Node::new(&holds);
    assert_eq!(
        forget_unheld_pending_key(&mut store, &mut books, &mut node, &holds),
        Err(NotForgotten::RecordStillKept)
    );
    assert_eq!(
        deletes(&store),
        0,
        "a record that may still name it keeps it"
    );
}

#[test]
fn a_pair_has_one_holder_at_a_time_and_each_pair_is_its_own() {
    let holds = Holds::default();
    let first = holds.claim(&scope()).expect("nobody holds it");
    assert!(
        holds.claim(&scope()).is_none(),
        "a second holder is refused"
    );
    assert!(
        holds.clone().claim(&scope()).is_none(),
        "a clone shares the same holds"
    );
    let other = KeyScope::new("https://node.example", id("bob"));
    assert!(holds.claim(&other).is_some(), "another pair is free");
    drop(first);
    assert!(!holds.is_held(&scope()));
    assert!(holds.claim(&scope()).is_some());
}

/// A book whose pair was given the test key 8 in place of the key 7, which is kept as retired, and the store that holds both.
fn replaced() -> (KeyBook, FakeStore) {
    let (book, store) = pending();
    let new = KeyRecord::loaded(scope().reference_at(1), public(&signing_key(8)), true);
    let book = book
        .replace(&scope(), &public(&signing_key(7)), new, 1)
        .expect("the key 7 is the pair's key");
    (
        book,
        store.with_key(&scope().reference_at(1), 8, GOOD_FACTS),
    )
}

fn old() -> PublicKey {
    public(&signing_key(7))
}

#[test]
fn a_retired_key_nobody_holds_is_forgotten_record_first_and_the_current_key_is_not_touched() {
    let (book, mut store) = replaced();
    let mut books = Books::of(book);
    let holds = Holds::default();
    let mut node = Node::new(&holds);
    assert_eq!(
        forget_unheld_retired_key(&mut store, &mut books, &mut node, &holds, &old()),
        Ok(())
    );
    assert!(
        books.book.retired(&scope()).is_empty(),
        "the record is gone"
    );
    assert_eq!(
        books
            .book
            .find(&scope())
            .map(|record| record.public().clone()),
        Some(public(&signing_key(8))),
        "the pair keeps its current key"
    );
    assert_eq!(books.swaps, 1);
    assert_eq!(
        store.calls,
        vec![Call::Delete(scope().reference())],
        "only the retired key is deleted"
    );
    assert!(store.keys.contains_key(&scope().reference_at(1)));
}

#[test]
fn a_pair_that_a_page_holds_keeps_its_retired_key_and_nothing_is_read() {
    let (book, mut store) = replaced();
    let mut books = Books::of(book.clone());
    let holds = Holds::default();
    let mut node = Node::new(&holds);
    let _page = holds.claim(&scope()).expect("the page takes the pair");
    assert_eq!(
        forget_unheld_retired_key(&mut store, &mut books, &mut node, &holds, &old()),
        Err(NotForgotten::Held)
    );
    assert_eq!(node.reads, 0);
    assert_eq!(books.book, book);
    assert_eq!(deletes(&store), 0);
}

#[test]
fn a_retired_key_a_device_or_an_open_request_names_is_kept() {
    for (listed, requests, why) in [
        (vec![org("acme", &[7])], Some(Vec::new()), Kept::Listed),
        (vec![org("acme", &[1])], Some(vec![old()]), Kept::Requested),
        (vec![org("acme", &[1])], None, Kept::RequestsNotSaid),
    ] {
        let (book, mut store) = replaced();
        let mut books = Books::of(book.clone());
        let holds = Holds::default();
        let mut node = Node::new(&holds);
        node.listed = listed;
        node.requests = requests;
        assert_eq!(
            forget_unheld_retired_key(&mut store, &mut books, &mut node, &holds, &old()),
            Err(NotForgotten::Kept(why))
        );
        assert_eq!(books.book, book, "the book is as it was");
        assert_eq!(deletes(&store), 0);
    }
}

#[test]
fn an_org_the_listing_misses_keeps_the_retired_key() {
    let (book, mut store) = replaced();
    let mut books = Books::of(book);
    let holds = Holds::default();
    let mut node = Node::new(&holds);
    node.account_orgs = Ok(vec![id("acme"), id("lab")]);
    assert_eq!(
        forget_unheld_retired_key(&mut store, &mut books, &mut node, &holds, &old()),
        Err(NotForgotten::Kept(Kept::OrgNotRead(id("lab"))))
    );
    assert_eq!(deletes(&store), 0);
}

#[test]
fn a_key_that_is_not_retired_is_never_forgotten_here_and_the_node_is_not_read() {
    for public_key in [public(&signing_key(8)), public(&signing_key(9))] {
        let (book, mut store) = replaced();
        let mut books = Books::of(book.clone());
        let holds = Holds::default();
        let mut node = Node::new(&holds);
        assert_eq!(
            forget_unheld_retired_key(&mut store, &mut books, &mut node, &holds, &public_key),
            Err(NotForgotten::Kept(Kept::NothingPending)),
            "the current key and a key the book never kept are not retired"
        );
        assert_eq!(node.reads, 0);
        assert_eq!(books.book, book);
        assert_eq!(deletes(&store), 0);
    }
}

#[test]
fn a_book_another_writer_changed_first_keeps_the_retired_key() {
    let (book, mut store) = replaced();
    let mut books = Books::of(book);
    books.rival = Some(KeyBook::default());
    let holds = Holds::default();
    let mut node = Node::new(&holds);
    assert_eq!(
        forget_unheld_retired_key(&mut store, &mut books, &mut node, &holds, &old()),
        Err(NotForgotten::Book(BookFailure::Changed))
    );
    assert_eq!(deletes(&store), 0);
}

#[test]
fn the_retired_key_is_deleted_only_on_a_book_read_again_that_no_longer_names_it() {
    let (book, mut store) = replaced();
    let mut books = Books::of(book);
    books.is_stale = true;
    let holds = Holds::default();
    let mut node = Node::new(&holds);
    assert_eq!(
        forget_unheld_retired_key(&mut store, &mut books, &mut node, &holds, &old()),
        Err(NotForgotten::RecordStillKept)
    );
    assert_eq!(
        deletes(&store),
        0,
        "a book that still names the key keeps it"
    );
}
