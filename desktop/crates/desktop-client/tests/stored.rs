//! Reads with a kept token: for one node and one account, and never past either.
mod support;

use desktop_client::{
    ClientIdentity, Error, NodeOrigin, ReadClient,
    signin::{KeptFor, StoreError, StoredTransport, TokenKey, TokenStore},
};
use proptest::prelude::*;
use std::sync::Arc;
use support::{
    ME,
    flow::{MemoryStore, Node, TOKEN},
    server::{Server, response},
};

fn identity() -> ClientIdentity {
    ClientIdentity::current("0.1.0", Some(7)).unwrap()
}

fn kept(origin: &NodeOrigin, account: &str, store: &MemoryStore) -> TokenKey {
    let key = TokenKey::new(origin, account).unwrap();
    store
        .save(&key, &desktop_client::Token::new(TOKEN).unwrap())
        .unwrap();
    key
}

fn me_for(account: &str) -> String {
    ME.replace("\"id\": \"alice\"", &format!("\"id\": \"{account}\""))
}

#[test]
fn a_kept_token_reads_for_its_own_account() {
    let server = Node::signing_in(TOKEN).start();
    let origin = NodeOrigin::new(&server.address).unwrap();
    let store = Arc::new(MemoryStore::default());
    let key = kept(&origin, "alice", &store);
    let transport = StoredTransport::open(&origin, store.clone(), key)
        .unwrap()
        .unwrap();
    let me = ReadClient::new(transport, identity()).me().unwrap();
    assert_eq!(me.account.id, "alice");
    assert!(store.kept.lock().unwrap().len() == 1);
    let requests = server.finish();
    assert!(requests[0].contains(&format!("\r\ncf-access-token: {TOKEN}\r\n")));
}

/// What the transport says it was kept for is the key it was opened with, which is what a device request is scoped by:
/// the pair is the token's, and no caller gives another.
#[test]
fn a_stored_transport_says_whom_its_token_was_kept_for() {
    let server = Node::signing_in(TOKEN).start();
    let origin = NodeOrigin::new(&server.address).unwrap();
    let store = Arc::new(MemoryStore::default());
    let key = kept(&origin, "alice", &store);
    let transport = StoredTransport::open(&origin, store, key.clone())
        .unwrap()
        .unwrap();
    assert_eq!(transport.kept_for(), &key);
    assert_eq!(transport.kept_for().origin(), origin.text());
    assert_eq!(transport.kept_for().account(), "alice");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]
    /// Whatever the pair of the account the token was kept for and the account the node answers for, the token is
    /// kept exactly when they are the same, and an answer for another account is never handed on.
    #[test]
    fn the_token_stays_only_while_the_node_answers_for_its_account(
        kept_for in "[a-z]{1,8}",
        answers_for in "[a-z]{1,8}",
    ) {
        let mut node = Node::signing_in(TOKEN);
        node.me = me_for(&answers_for);
        let server = node.start();
        let origin = NodeOrigin::new(&server.address).unwrap();
        let store = Arc::new(MemoryStore::default());
        let key = kept(&origin, &kept_for, &store);
        let transport = StoredTransport::open(&origin, store.clone(), key).unwrap().unwrap();
        let read = ReadClient::new(transport, identity()).me();
        if kept_for == answers_for {
            prop_assert_eq!(read.unwrap().account.id, answers_for);
            prop_assert_eq!(store.kept.lock().unwrap().len(), 1);
        } else {
            prop_assert_eq!(read.err(), Some(Error::WrongAccount));
            prop_assert!(store.kept.lock().unwrap().is_empty());
        }
    }
}

#[test]
fn a_token_that_cannot_be_forgotten_is_still_not_handed_on() {
    struct Stuck(MemoryStore);
    impl TokenStore for Stuck {
        fn account_of(
            &self,
            origin: &desktop_client::NodeOrigin,
        ) -> Result<Option<String>, StoreError> {
            self.0.account_of(origin)
        }
        fn check(&self) -> Result<(), StoreError> {
            Ok(())
        }
        fn load(&self, key: &TokenKey) -> Result<Option<desktop_client::Token>, StoreError> {
            self.0.load(key)
        }
        fn save(&self, key: &TokenKey, token: &desktop_client::Token) -> Result<(), StoreError> {
            self.0.save(key, token)
        }
        fn discard(&self, _: &TokenKey) -> Result<(), StoreError> {
            Err(StoreError::Failed)
        }
    }
    let mut node = Node::signing_in(TOKEN);
    node.me = me_for("bob");
    let server = node.start();
    let origin = NodeOrigin::new(&server.address).unwrap();
    let store = Arc::new(Stuck(MemoryStore::default()));
    let key = TokenKey::new(&origin, "alice").unwrap();
    store
        .save(&key, &desktop_client::Token::new(TOKEN).unwrap())
        .unwrap();
    let transport = StoredTransport::open(&origin, store, key).unwrap().unwrap();
    assert_eq!(
        ReadClient::new(transport, identity()).me().err(),
        Some(Error::WrongAccount)
    );
}

#[test]
fn a_token_kept_for_one_node_is_never_sent_to_another() {
    let (first, second) = (
        Node::signing_in(TOKEN).start(),
        Server::start(|_| response(200, b"{}")),
    );
    let (first_origin, second_origin) = (
        NodeOrigin::new(&first.address).unwrap(),
        NodeOrigin::new(&second.address).unwrap(),
    );
    let store = Arc::new(MemoryStore::default());
    let key = kept(&first_origin, "alice", &store);
    let moved = StoredTransport::open(&second_origin, store.clone(), key).unwrap();
    assert!(moved.is_none(), "a changed node address has no token");
    assert!(
        !store.calls.lock().unwrap().contains(&"load"),
        "not even loaded"
    );
    assert!(second.finish().is_empty() && first.finish().is_empty());
}

#[test]
fn no_token_kept_is_signed_out_and_a_store_that_fails_is_its_own_error() {
    let origin = NodeOrigin::new("https://home.example.com").unwrap();
    let key = TokenKey::new(&origin, "alice").unwrap();
    let empty = Arc::new(MemoryStore::default());
    assert!(
        StoredTransport::open(&origin, empty, key.clone())
            .unwrap()
            .is_none()
    );
    for error in [StoreError::Unavailable, StoreError::Failed] {
        let store = Arc::new(MemoryStore::failing(error));
        assert_eq!(
            StoredTransport::open(&origin, store, key.clone()).err(),
            Some(error)
        );
    }
}

#[test]
fn a_key_is_the_nodes_own_identifier_and_nothing_else() {
    let origin = NodeOrigin::new("https://home.example.com").unwrap();
    for good in ["alice", "a", &"a".repeat(128), "u-1_2.3@x"] {
        assert!(TokenKey::new(&origin, good).is_ok(), "{good}");
    }
    for bad in ["", " ", "a b", "a\nb", "é", &"a".repeat(129)] {
        assert_eq!(
            TokenKey::new(&origin, bad).err(),
            Some(Error::InvalidIdentity),
            "{bad:?}"
        );
    }
    let one = TokenKey::new(&origin, "alice").unwrap();
    let other = TokenKey::new(
        &NodeOrigin::new("https://other.example.com").unwrap(),
        "alice",
    )
    .unwrap();
    assert_ne!(
        one, other,
        "the same account on another node is another key"
    );
}
