//! The token store over the platform's credentials: what it keeps, under which name, and when it keeps nothing.
mod support;

use desktop_client::{
    ClientIdentity, NodeOrigin, Token,
    signin::{
        Cancel, CredentialStore, Credentials, CredentialsError, SignInSettings, StoreError,
        StoredTransport, TokenKey, TokenStore, sign_in,
    },
};
use proptest::prelude::*;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};
use support::flow::{FakeBrowser, Node, TOKEN};

/// What the platform keeps under a name: the user name and the secret.
type Entry = (String, Vec<u8>);
type Calls = Arc<Mutex<Vec<(&'static str, String, String, Vec<u8>)>>>;

/// The platform's store, in memory. `fails` makes every call fail; `calls` keeps each as (op, name, user, secret).
#[derive(Clone, Default)]
struct Fake {
    kept: Arc<Mutex<HashMap<String, Entry>>>,
    calls: Calls,
    fails: bool,
}

impl Fake {
    fn log(&self, op: &'static str, name: &str, user: &str, secret: &[u8]) {
        self.calls
            .lock()
            .unwrap()
            .push((op, name.to_owned(), user.to_owned(), secret.to_vec()));
    }

    fn outcome<T>(&self, value: T) -> Result<T, CredentialsError> {
        if self.fails {
            Err(CredentialsError)
        } else {
            Ok(value)
        }
    }
}

impl Credentials for Fake {
    fn read(&self, name: &str) -> Result<Option<(String, Vec<u8>)>, CredentialsError> {
        self.log("read", name, "", b"");
        self.outcome(self.kept.lock().unwrap().get(name).cloned())
    }

    fn write(&self, name: &str, user: &str, secret: &[u8]) -> Result<(), CredentialsError> {
        self.log("write", name, user, secret);
        self.outcome(())?;
        self.kept
            .lock()
            .unwrap()
            .insert(name.to_owned(), (user.to_owned(), secret.to_vec()));
        Ok(())
    }

    fn delete(&self, name: &str) -> Result<(), CredentialsError> {
        self.log("delete", name, "", b"");
        self.outcome(())?;
        self.kept.lock().unwrap().remove(name);
        Ok(())
    }
}

fn key(origin: &str, account: &str) -> TokenKey {
    TokenKey::new(&NodeOrigin::new(origin).unwrap(), account).unwrap()
}

fn token(text: &str) -> Token {
    Token::new(text).unwrap()
}

#[test]
fn a_token_is_kept_and_read_back_and_forgotten() {
    let fake = Fake::default();
    let store = CredentialStore::with_sandbox(fake.clone(), false);
    let alice = key("https://home.example.com", "alice");
    assert!(store.load(&alice).unwrap().is_none());
    store.save(&alice, &token(TOKEN)).unwrap();
    assert_eq!(store.load(&alice).unwrap().unwrap().expose(), TOKEN);
    store.discard(&alice).unwrap();
    assert!(store.load(&alice).unwrap().is_none());
}

#[test]
fn a_node_and_an_account_each_have_their_own_entry() {
    let store = CredentialStore::with_sandbox(Fake::default(), false);
    let (alice, bob) = (
        key("https://home.example.com", "alice"),
        key("https://home.example.com", "bob"),
    );
    let elsewhere = key("https://other.example.com", "alice");
    store.save(&alice, &token("aaaaaaaaaaaaaaaaaaaa")).unwrap();
    store.save(&bob, &token("bbbbbbbbbbbbbbbbbbbb")).unwrap();
    store
        .save(&elsewhere, &token("cccccccccccccccccccc"))
        .unwrap();
    store.discard(&bob).unwrap();
    assert_eq!(
        store.load(&alice).unwrap().unwrap().expose(),
        "aaaaaaaaaaaaaaaaaaaa"
    );
    assert!(store.load(&bob).unwrap().is_none());
    assert_eq!(
        store.load(&elsewhere).unwrap().unwrap().expose(),
        "cccccccccccccccccccc"
    );
}

#[test]
fn an_entry_that_is_not_this_accounts_or_not_a_token_is_not_handed_out() {
    let fake = Fake::default();
    let store = CredentialStore::with_sandbox(fake.clone(), false);
    let alice = key("https://home.example.com", "alice");
    store.save(&alice, &token(TOKEN)).unwrap();
    let name = fake.calls.lock().unwrap()[0].1.clone();
    for (user, secret) in [
        ("mallory", TOKEN.as_bytes().to_vec()),
        ("alice", vec![0xff, 0xfe]),
        ("alice", b"has a space".to_vec()),
        ("alice", Vec::new()),
    ] {
        fake.kept
            .lock()
            .unwrap()
            .insert(name.clone(), (user.to_owned(), secret));
        assert_eq!(store.load(&alice).err(), Some(StoreError::Failed), "{user}");
    }
}

#[test]
fn the_check_only_reads_a_name_nothing_is_kept_under() {
    let fake = Fake::default();
    let store = CredentialStore::with_sandbox(fake.clone(), false);
    store
        .save(&key("https://home.example.com", "alice"), &token(TOKEN))
        .unwrap();
    fake.calls.lock().unwrap().clear();
    assert_eq!(store.check(), Ok(()));
    let calls = fake.calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, "read");
    assert!(
        !calls[0].1.starts_with("agency-desktop-token:"),
        "{}",
        calls[0].1
    );
}

#[test]
fn a_platform_that_fails_is_unavailable_for_the_check_and_failed_for_the_rest() {
    let store = CredentialStore::with_sandbox(
        Fake {
            fails: true,
            ..Fake::default()
        },
        false,
    );
    let alice = key("https://home.example.com", "alice");
    assert_eq!(store.check(), Err(StoreError::Unavailable));
    assert_eq!(store.load(&alice).err(), Some(StoreError::Failed));
    assert_eq!(store.save(&alice, &token(TOKEN)), Err(StoreError::Failed));
    assert_eq!(store.discard(&alice), Err(StoreError::Failed));
}

#[test]
fn a_sandboxed_process_has_no_store_and_the_platform_is_never_asked() {
    let fake = Fake::default();
    let store = CredentialStore::with_sandbox(fake.clone(), true);
    let alice = key("https://home.example.com", "alice");
    assert_eq!(store.check(), Err(StoreError::Unavailable));
    assert_eq!(store.load(&alice).err(), Some(StoreError::Unavailable));
    assert_eq!(
        store.save(&alice, &token(TOKEN)),
        Err(StoreError::Unavailable)
    );
    assert_eq!(store.discard(&alice), Err(StoreError::Unavailable));
    assert!(fake.calls.lock().unwrap().is_empty());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    /// Whatever the token, it reaches the platform only as the secret: never in a name or a user name.
    #[test]
    fn the_token_is_only_ever_the_secret(token_text in "[A-Za-z0-9._-]{20,300}", account in "[a-z]{1,12}") {
        let fake = Fake::default();
        let store = CredentialStore::with_sandbox(fake.clone(), false);
        let key = key("https://home.example.com", &account);
        store.save(&key, &token(&token_text)).unwrap();
        store.load(&key).unwrap();
        store.discard(&key).unwrap();
        for (op, name, user, secret) in fake.calls.lock().unwrap().iter() {
            prop_assert!(!name.contains(&token_text) && !user.contains(&token_text), "{op}");
            prop_assert!(*op != "write" || !name.starts_with("agency-desktop-token:") || secret == token_text.as_bytes());
            prop_assert!(*op == "write" || secret.is_empty());
        }
    }
}

#[test]
fn a_sign_in_keeps_its_token_in_the_platforms_store_and_a_later_read_uses_it() {
    let server = Node::signing_in(TOKEN).start();
    let origin = NodeOrigin::new(&server.address).unwrap();
    let fake = Fake::default();
    let store = Arc::new(CredentialStore::with_sandbox(fake.clone(), false));
    let identity = ClientIdentity::current("0.1.0", Some(7)).unwrap();
    let settings = SignInSettings {
        identity: &identity,
        wait: Duration::from_secs(10),
        page: "Done.",
        cancel: &Cancel::default(),
    };
    let key = sign_in(
        &origin,
        &settings,
        &FakeBrowser::new(true),
        store.as_ref(),
        &|_| (),
    )
    .unwrap();
    assert_eq!(
        fake.kept.lock().unwrap().len(),
        2,
        "the token and the pointer to its account"
    );
    assert_eq!(
        store.account_of(&origin).unwrap().as_deref(),
        Some(key.account())
    );
    let transport = StoredTransport::open(&origin, store, key).unwrap().unwrap();
    let me = desktop_client::ReadClient::new(transport, identity)
        .me()
        .unwrap();
    assert_eq!(me.account.id, "alice");
    let requests = server.finish();
    assert!(
        requests
            .last()
            .unwrap()
            .contains(&format!("\r\ncf-access-token: {TOKEN}\r\n"))
    );
}

#[test]
fn the_account_last_kept_for_a_node_is_found_by_the_node_alone() {
    let fake = Fake::default();
    let store = CredentialStore::with_sandbox(fake.clone(), false);
    let origin = NodeOrigin::new("https://home.example.com").unwrap();
    assert_eq!(store.account_of(&origin).unwrap(), None);
    store
        .save(&key("https://home.example.com", "alice"), &token(TOKEN))
        .unwrap();
    assert_eq!(store.account_of(&origin).unwrap().as_deref(), Some("alice"));
    store
        .save(&key("https://home.example.com", "bob"), &token(TOKEN))
        .unwrap();
    assert_eq!(
        store.account_of(&origin).unwrap().as_deref(),
        Some("bob"),
        "the last one kept"
    );
    let other = NodeOrigin::new("https://other.example.com").unwrap();
    assert_eq!(
        store.account_of(&other).unwrap(),
        None,
        "another node has its own"
    );
    for (_, name, user, secret) in fake.calls.lock().unwrap().iter() {
        if name.starts_with("agency-desktop-account:") {
            assert!(!secret.starts_with(b"eyJ"), "the pointer holds no token");
            assert!(user.is_empty() || user == "agency-desktop");
        }
    }
}

#[test]
fn forgetting_a_token_forgets_the_pointer_only_when_it_points_at_that_account() {
    let store = CredentialStore::with_sandbox(Fake::default(), false);
    let origin = NodeOrigin::new("https://home.example.com").unwrap();
    let (alice, bob) = (
        key("https://home.example.com", "alice"),
        key("https://home.example.com", "bob"),
    );
    store.save(&alice, &token(TOKEN)).unwrap();
    store.save(&bob, &token(TOKEN)).unwrap();
    store.discard(&alice).unwrap();
    assert_eq!(
        store.account_of(&origin).unwrap().as_deref(),
        Some("bob"),
        "bob's pointer stays"
    );
    store.discard(&bob).unwrap();
    assert_eq!(store.account_of(&origin).unwrap(), None);
}

#[test]
fn a_token_whose_pointer_could_not_be_kept_is_taken_back() {
    /// Writes the token and refuses the pointer.
    struct NoPointer(Fake);
    impl Credentials for NoPointer {
        fn read(&self, name: &str) -> Result<Option<(String, Vec<u8>)>, CredentialsError> {
            self.0.read(name)
        }
        fn write(&self, name: &str, user: &str, secret: &[u8]) -> Result<(), CredentialsError> {
            if name.starts_with("agency-desktop-account:") {
                Err(CredentialsError)
            } else {
                self.0.write(name, user, secret)
            }
        }
        fn delete(&self, name: &str) -> Result<(), CredentialsError> {
            self.0.delete(name)
        }
    }
    let fake = Fake::default();
    let store = CredentialStore::with_sandbox(NoPointer(fake.clone()), false);
    let alice = key("https://home.example.com", "alice");
    assert_eq!(store.save(&alice, &token(TOKEN)), Err(StoreError::Failed));
    assert!(
        fake.kept.lock().unwrap().is_empty(),
        "no token that nothing would find"
    );
}

#[test]
fn a_pointer_that_is_not_an_account_is_not_handed_out_and_a_sandbox_has_none() {
    let fake = Fake::default();
    let store = CredentialStore::with_sandbox(fake.clone(), false);
    let origin = NodeOrigin::new("https://home.example.com").unwrap();
    let name = "agency-desktop-account:https://home.example.com";
    for bytes in [
        vec![0xff, 0xfe],
        b"has a space".to_vec(),
        Vec::new(),
        "a".repeat(129).into_bytes(),
    ] {
        fake.kept
            .lock()
            .unwrap()
            .insert(name.to_owned(), ("agency-desktop".to_owned(), bytes));
        assert_eq!(store.account_of(&origin).err(), Some(StoreError::Failed));
    }
    let sandboxed = CredentialStore::with_sandbox(Fake::default(), true);
    assert_eq!(
        sandboxed.account_of(&origin).err(),
        Some(StoreError::Unavailable)
    );
}
