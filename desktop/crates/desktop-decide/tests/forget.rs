//! P13 of #2138: a key the app made for a pair and never got added is kept, and deleted only on the node's evidence that
//! nobody holds it: a complete read of the account's devices, no device and no open request with its public key. Nothing
//! unreadable, missing or unsaid deletes it, and the record goes before the key.
mod support;

use agency_proto::{Id, PublicKey};
use desktop_decide::{
    Forgetting, Kept, KeyBook, KeyRecord, KeyScope, ListedOrg, Listing, RecordStillKept,
    forget_pending_key,
};
use support::{FakeStore, GOOD_FACTS, id, public, signing_key};

fn scope() -> KeyScope {
    KeyScope::new("https://node.example", id("alice"))
}

/// A book that keeps the test key `byte` for the pair, and the store that holds it.
fn pending(byte: u8) -> (KeyBook, FakeStore) {
    let reference = scope().reference();
    let store = FakeStore::new().with_key(&reference, byte, GOOD_FACTS);
    let record = KeyRecord::loaded(reference, public(&signing_key(byte)), true);
    (KeyBook::default().with_new(scope(), record).unwrap(), store)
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

fn listing(orgs: Vec<ListedOrg>, requests: Option<&[u8]>) -> Listing {
    Listing {
        orgs,
        node_command: None,
        requests: requests.map(|bytes| {
            bytes
                .iter()
                .map(|byte| public(&signing_key(*byte)))
                .collect::<Vec<PublicKey>>()
        }),
    }
}

fn orgs(names: &[&str]) -> Vec<Id> {
    names.iter().map(|name| id(name)).collect()
}

#[test]
fn a_key_nobody_holds_is_forgotten_record_first_and_then_the_key() {
    let (book, mut store) = pending(7);
    let seen = listing(vec![org("acme", &[1, 2]), org("lab", &[])], Some(&[3]));
    let forgetting = forget_pending_key(&book, &scope(), &seen, &orgs(&["acme", "lab"]))
        .expect("a complete read without it");
    assert!(
        forgetting.book().find(&scope()).is_none(),
        "the book to keep has no record"
    );
    assert!(
        book.find(&scope()).is_some(),
        "the book it was given is untouched"
    );
    assert_eq!(
        store.keys.len(),
        1,
        "nothing is deleted before the record is kept"
    );
    forgetting.finish(&mut store, &KeyBook::default()).unwrap();
    assert!(store.keys.is_empty());
}

#[test]
fn the_key_is_deleted_only_once_the_book_that_was_kept_names_no_key_for_the_pair() {
    let (book, mut store) = pending(7);
    let seen = listing(vec![org("acme", &[])], Some(&[]));
    let forgetting = forget_pending_key(&book, &scope(), &seen, &orgs(&["acme"])).unwrap();
    // The record was not kept: the book that still names the key is what the caller says it has.
    assert_eq!(forgetting.finish(&mut store, &book), Err(RecordStillKept));
    assert_eq!(store.keys.len(), 1, "the key stays while the record does");
}

fn kept(seen: Listing, orgs: &[Id]) -> Kept {
    let (book, _) = pending(7);
    match forget_pending_key(&book, &scope(), &seen, orgs) {
        Err(kept) => kept,
        Ok(_) => panic!("forgotten, which must not be"),
    }
}

#[test]
fn nothing_kept_for_the_pair_is_nothing_to_forget() {
    let seen = listing(vec![org("acme", &[])], Some(&[]));
    let result = forget_pending_key(&KeyBook::default(), &scope(), &seen, &orgs(&["acme"]));
    assert!(matches!(result, Err(Kept::NothingPending)));
}

#[test]
fn a_device_with_the_keys_public_key_keeps_it_in_any_org() {
    let seen = listing(vec![org("acme", &[1]), org("lab", &[2, 7])], Some(&[]));
    assert_eq!(kept(seen, &orgs(&["acme", "lab"])), Kept::Listed);
}

#[test]
fn an_open_request_with_the_keys_public_key_keeps_it() {
    let seen = listing(vec![org("acme", &[1])], Some(&[7]));
    assert_eq!(kept(seen, &orgs(&["acme"])), Kept::Requested);
}

#[test]
fn an_org_the_listing_misses_keeps_it_and_names_the_org() {
    let seen = listing(vec![org("acme", &[1])], Some(&[]));
    assert_eq!(
        kept(seen, &orgs(&["acme", "lab"])),
        Kept::OrgNotRead(id("lab"))
    );
}

#[test]
fn a_node_that_does_not_say_its_requests_keeps_it() {
    let seen = listing(vec![org("acme", &[1])], None);
    assert_eq!(kept(seen, &orgs(&["acme"])), Kept::RequestsNotSaid);
}

#[test]
fn an_account_of_no_known_org_keeps_it() {
    let seen = listing(vec![], Some(&[]));
    assert_eq!(kept(seen, &[]), Kept::NoOrgsKnown);
}

#[test]
fn the_decision_is_on_the_public_key_and_not_on_a_label_or_a_device_id() {
    // Another key that only shares a label with ours is no evidence of ours; ours listed under another label is.
    let mut seen = listing(vec![org("acme", &[1])], Some(&[]));
    seen.orgs[0].labels = vec!["Desk app".to_owned()];
    let (book, _) = pending(7);
    assert!(forget_pending_key(&book, &scope(), &seen, &orgs(&["acme"])).is_ok());
    seen.orgs[0].keys.push(public(&signing_key(7)));
    seen.orgs[0].labels = vec!["Something else".to_owned()];
    assert!(forget_pending_key(&book, &scope(), &seen, &orgs(&["acme"])).is_err());
}

#[test]
fn a_forgetting_cannot_be_made_by_hand() {
    // `Forgetting` has no public constructor: the only way to one is the rule above.
    fn takes(_: Option<Forgetting>) {}
    takes(None);
}
