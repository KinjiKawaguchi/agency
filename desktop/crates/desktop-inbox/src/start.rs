//! What the app shows first for a node, and how a signed-in read is made. Both ask the secret store, which may be
//! slow (a locked keyring asks the person), so neither is called on the main thread.
use crate::SignInScreen;
use desktop_client::{
    ClientIdentity, Error, NodeOrigin, ReadClient, Result,
    inbox::{InboxSnapshot, Me},
    signin::{StoredTransport, TokenKey, TokenStore},
    talk::{Conversation, ConversationList, MessageAnswer, TalkWith},
};
use std::sync::Arc;

/// Where a start from the store ends.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Start {
    /// The sign-in screen, in this state.
    Screen(SignInScreen),
    /// A kept token for this account: read the inbox with it.
    Token(TokenKey),
}

/// The state of the store for `origin`: a store that cannot be used at all is told first, before anything is asked
/// of it (a machine with no secret store has nothing kept, which is not an unreadable sign-in); nothing kept is the invitation; an account whose token is gone is an
/// expired sign-in; a store that cannot be used or read is told as such, and a pointer that is not an account is
/// told as a store that cannot be read.
pub fn start(store: &dyn TokenStore, origin: &NodeOrigin) -> Start {
    if let Err(error) = store.check() {
        return Start::Screen(error.into());
    }
    let account = match store.account_of(origin) {
        Ok(Some(account)) => account,
        Ok(None) => return Start::Screen(SignInScreen::Fresh),
        Err(error) => return Start::Screen(error.into()),
    };
    let Ok(key) = TokenKey::new(origin, &account) else {
        return Start::Screen(SignInScreen::StoreUnreadable);
    };
    match store.load(&key) {
        Ok(Some(_)) => Start::Token(key),
        Ok(None) => Start::Screen(SignInScreen::Expired),
        Err(error) => Start::Screen(error.into()),
    }
}

/// One read of the signed-in account's node with `read`. A token that is gone reads as the node's redirect to sign in
/// does, and a store that cannot give it is a read that cannot be made (`Error::InvalidIdentity`, told as any other
/// failure), never an unreachable node.
fn with_client<T>(
    origin: &NodeOrigin,
    store: Arc<dyn TokenStore>,
    key: &TokenKey,
    identity: ClientIdentity,
    read: impl FnOnce(ReadClient<StoredTransport>) -> Result<T>,
) -> Result<T> {
    match StoredTransport::open(origin, store, key.clone()) {
        Ok(Some(transport)) => read(ReadClient::new(transport, identity)),
        Ok(None) => Err(Error::Redirect),
        Err(_) => Err(Error::InvalidIdentity),
    }
}

/// One read of the signed-in account's inbox.
pub fn read(
    origin: &NodeOrigin,
    store: Arc<dyn TokenStore>,
    key: &TokenKey,
    identity: ClientIdentity,
) -> Result<InboxSnapshot> {
    with_client(origin, store, key, identity, |client| client.inbox())
}

/// One read of the signed-in account's `/api/me`: what the node says of the account and of itself.
pub fn read_me(
    origin: &NodeOrigin,
    store: Arc<dyn TokenStore>,
    key: &TokenKey,
    identity: ClientIdentity,
) -> Result<Me> {
    with_client(origin, store, key, identity, |client| client.me())
}

/// One read of the agents the signed-in account may talk to; `None` is a node that has no talk.
pub fn read_talk(
    origin: &NodeOrigin,
    store: Arc<dyn TokenStore>,
    key: &TokenKey,
    identity: ClientIdentity,
) -> Result<Option<ConversationList>> {
    with_client(origin, store, key, identity, |client| {
        client.conversations()
    })
}

/// One read of the signed-in account's conversation with one agent; `None` is a node that has no talk. An answer for
/// another conversation than the one asked for is refused.
pub fn read_conversation(
    origin: &NodeOrigin,
    store: Arc<dyn TokenStore>,
    key: &TokenKey,
    identity: ClientIdentity,
    (org, team, talk_with): (&str, &str, &TalkWith),
) -> Result<Option<Conversation>> {
    with_client(origin, store, key, identity, |client| {
        client.conversation(org, team, talk_with)
    })
}

/// The post of a signed message by the signed-in account, from the very bytes that were signed. A token that is gone is
/// a sign-in that is gone (the message was not taken), which is not an error of the read: nothing was sent.
pub fn post_message(
    origin: &NodeOrigin,
    store: Arc<dyn TokenStore>,
    key: &TokenKey,
    identity: ClientIdentity,
    (org, team): (&str, &str),
    body: &[u8],
) -> Result<MessageAnswer> {
    match StoredTransport::open(origin, store, key.clone()) {
        Ok(Some(transport)) => ReadClient::new(transport, identity).post_message(org, team, body),
        Ok(None) => Ok(MessageAnswer::SignInGone),
        Err(_) => Err(Error::InvalidIdentity),
    }
}
