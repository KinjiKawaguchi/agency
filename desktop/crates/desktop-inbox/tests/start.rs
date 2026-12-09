//! What the app shows first for a node, and what a signed-in read does without a token.
use desktop_client::{
    ClientIdentity, Error, NodeOrigin, Token,
    signin::{StoreError, TokenKey, TokenStore},
    talk::{MessageAnswer, TalkWith},
};
use desktop_inbox::{
    SignInScreen, Start, post_message_signed_in, read_conversation_signed_in, read_signed_in,
    read_talk_signed_in, start,
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

const TOKEN: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

/// A store that keeps tokens and the pointer, and can be made to fail one call.
#[derive(Default)]
struct Store {
    pointer: Mutex<Option<String>>,
    tokens: Mutex<HashMap<TokenKey, String>>,
    fails: Mutex<HashMap<&'static str, StoreError>>,
    /// What was asked after the check.
    asked: Mutex<Vec<&'static str>>,
}

impl Store {
    fn failing(call: &'static str, error: StoreError) -> Self {
        let store = Self::default();
        store.fails.lock().unwrap().insert(call, error);
        store
    }

    fn call(&self, name: &'static str) -> Result<(), StoreError> {
        self.fails
            .lock()
            .unwrap()
            .get(name)
            .map_or(Ok(()), |error| Err(*error))
    }
}

impl TokenStore for Store {
    fn check(&self) -> Result<(), StoreError> {
        self.call("check")
    }
    fn account_of(&self, _: &NodeOrigin) -> Result<Option<String>, StoreError> {
        self.asked.lock().unwrap().push("account_of");
        self.call("account_of")?;
        Ok(self.pointer.lock().unwrap().clone())
    }
    fn load(&self, key: &TokenKey) -> Result<Option<Token>, StoreError> {
        self.asked.lock().unwrap().push("load");
        self.call("load")?;
        Ok(self
            .tokens
            .lock()
            .unwrap()
            .get(key)
            .map(|text| Token::new(text).unwrap()))
    }
    fn save(&self, key: &TokenKey, token: &Token) -> Result<(), StoreError> {
        self.tokens
            .lock()
            .unwrap()
            .insert(key.clone(), token.expose().to_owned());
        *self.pointer.lock().unwrap() = Some(key.account().to_owned());
        Ok(())
    }
    fn discard(&self, key: &TokenKey) -> Result<(), StoreError> {
        self.tokens.lock().unwrap().remove(key);
        Ok(())
    }
}

fn origin() -> NodeOrigin {
    NodeOrigin::new("https://home.example.com").unwrap()
}

fn key(account: &str) -> TokenKey {
    TokenKey::new(&origin(), account).unwrap()
}

#[test]
fn a_store_with_nothing_kept_starts_at_the_invitation() {
    assert_eq!(
        start(&Store::default(), &origin()),
        Start::Screen(SignInScreen::Fresh)
    );
}

#[test]
fn a_kept_token_starts_the_inbox_of_its_account() {
    let store = Store::default();
    store
        .save(&key("alice"), &Token::new(TOKEN).unwrap())
        .unwrap();
    assert_eq!(start(&store, &origin()), Start::Token(key("alice")));
}

#[test]
fn an_account_whose_token_is_gone_starts_at_an_expired_sign_in() {
    let store = Store::default();
    store
        .save(&key("alice"), &Token::new(TOKEN).unwrap())
        .unwrap();
    store.discard(&key("alice")).unwrap();
    assert_eq!(
        start(&store, &origin()),
        Start::Screen(SignInScreen::Expired)
    );
}

#[test]
fn a_store_that_cannot_be_used_or_read_is_told_as_such_at_each_call() {
    for call in ["account_of", "load"] {
        let store = Store::failing(call, StoreError::Unavailable);
        store
            .save(&key("alice"), &Token::new(TOKEN).unwrap())
            .unwrap();
        assert_eq!(
            start(&store, &origin()),
            Start::Screen(SignInScreen::NoSecretStore),
            "{call}"
        );
        let store = Store::failing(call, StoreError::Failed);
        store
            .save(&key("alice"), &Token::new(TOKEN).unwrap())
            .unwrap();
        assert_eq!(
            start(&store, &origin()),
            Start::Screen(SignInScreen::StoreUnreadable),
            "{call}"
        );
    }
}

#[test]
fn a_store_that_cannot_be_used_is_told_before_anything_is_asked_of_it() {
    for (error, screen) in [
        (StoreError::Unavailable, SignInScreen::NoSecretStore),
        (StoreError::Failed, SignInScreen::StoreUnreadable),
    ] {
        let store = Store::failing("check", error);
        assert_eq!(start(&store, &origin()), Start::Screen(screen));
        assert!(
            store.asked.lock().unwrap().is_empty(),
            "nothing else is asked of it"
        );
    }
}

#[test]
fn a_pointer_that_is_not_an_account_is_an_unreadable_store() {
    let store = Store::default();
    *store.pointer.lock().unwrap() = Some("has a space".into());
    assert_eq!(
        start(&store, &origin()),
        Start::Screen(SignInScreen::StoreUnreadable)
    );
}

#[test]
fn a_read_without_a_token_is_the_nodes_redirect_and_one_the_store_cannot_give_is_no_unreachable_node()
 {
    let identity = ClientIdentity::current("0.1.0", None).unwrap();
    let empty: Arc<dyn TokenStore> = Arc::new(Store::default());
    assert_eq!(
        read_signed_in(&origin(), empty, &key("alice"), identity.clone()).unwrap_err(),
        Error::Redirect
    );
    let broken: Arc<dyn TokenStore> = Arc::new(Store::failing("load", StoreError::Failed));
    let error = read_signed_in(&origin(), broken, &key("alice"), identity).unwrap_err();
    assert_ne!(error, Error::Transport);
    assert_ne!(error, Error::Redirect);
}

#[test]
fn a_talk_read_without_a_token_is_the_nodes_redirect_and_one_the_store_cannot_give_is_no_unreachable_node()
 {
    let identity = ClientIdentity::current("0.1.0", None).unwrap();
    let empty: Arc<dyn TokenStore> = Arc::new(Store::default());
    assert_eq!(
        read_talk_signed_in(&origin(), empty, &key("alice"), identity.clone()).unwrap_err(),
        Error::Redirect
    );
    let broken: Arc<dyn TokenStore> = Arc::new(Store::failing("load", StoreError::Failed));
    let error = read_talk_signed_in(&origin(), broken, &key("alice"), identity).unwrap_err();
    assert_ne!(error, Error::Transport);
    assert_ne!(error, Error::Redirect);
}

#[test]
fn a_conversation_read_without_a_token_is_the_nodes_redirect_and_one_the_store_cannot_give_is_no_unreachable_node()
 {
    let identity = ClientIdentity::current("0.1.0", None).unwrap();
    let with = TalkWith::new("lead").unwrap();
    let place = ("acme", "app", &with);
    let empty: Arc<dyn TokenStore> = Arc::new(Store::default());
    assert_eq!(
        read_conversation_signed_in(&origin(), empty, &key("alice"), identity.clone(), place)
            .unwrap_err(),
        Error::Redirect
    );
    let broken: Arc<dyn TokenStore> = Arc::new(Store::failing("load", StoreError::Failed));
    let error =
        read_conversation_signed_in(&origin(), broken, &key("alice"), identity, place).unwrap_err();
    assert_ne!(error, Error::Transport);
    assert_ne!(error, Error::Redirect);
}

#[test]
fn a_post_without_a_token_is_a_sign_in_that_is_gone_and_one_the_store_cannot_give_is_no_answer_of_the_node()
 {
    let identity = ClientIdentity::current("0.1.0", None).unwrap();
    let empty: Arc<dyn TokenStore> = Arc::new(Store::default());
    assert_eq!(
        post_message_signed_in(
            &origin(),
            empty,
            &key("alice"),
            identity.clone(),
            ("acme", "app"),
            b"{}"
        ),
        Ok(MessageAnswer::SignInGone)
    );
    let broken: Arc<dyn TokenStore> = Arc::new(Store::failing("load", StoreError::Failed));
    let error = post_message_signed_in(
        &origin(),
        broken,
        &key("alice"),
        identity,
        ("acme", "app"),
        b"{}",
    )
    .unwrap_err();
    assert_eq!(error, Error::InvalidIdentity);
}
