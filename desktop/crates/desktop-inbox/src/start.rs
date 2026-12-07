//! What the app shows first for a node, and how a signed-in read is made. Both ask the secret store, which may be
//! slow (a locked keyring asks the person), so neither is called on the main thread.
use crate::SignInScreen;
use desktop_client::{
    ClientIdentity, Error, NodeOrigin, ReadClient, Result,
    inbox::InboxSnapshot,
    signin::{StoredTransport, TokenKey, TokenStore},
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

/// One read of the signed-in account's inbox. A token that is gone reads as the node's redirect to sign in does,
/// and a store that cannot give it is a read that cannot be made (`Error::InvalidIdentity`, told as any other
/// failure), never an unreachable node.
pub fn read(
    origin: &NodeOrigin,
    store: Arc<dyn TokenStore>,
    key: &TokenKey,
    identity: ClientIdentity,
) -> Result<InboxSnapshot> {
    match StoredTransport::open(origin, store, key.clone()) {
        Ok(Some(transport)) => ReadClient::new(transport, identity).inbox(),
        Ok(None) => Err(Error::Redirect),
        Err(_) => Err(Error::InvalidIdentity),
    }
}
