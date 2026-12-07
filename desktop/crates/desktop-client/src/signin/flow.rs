//! One sign-in from start to a kept token: the store is asked first, the node is asked whether it signs the app in,
//! the system browser is sent to the node's page, the callback is waited for, the code is redeemed, the token is
//! read once for the account it belongs to, and then kept. Only the key of the kept token comes back.
use super::{
    Cancel, Loopback, SignInError, SignInStart, TokenKey, TokenStore,
    redeem::{client, redeem},
};
use crate::{ClientIdentity, NodeOrigin, ReadClient, SignedInTransport};
use std::{io::Read, time::Duration};
use url::Url;

/// The text the node's handoff gives when the desktop app's loopback callback is off (protocol, "App sign-in").
const LOOPBACK_OFF: &str = "access.allowLoopbackSignIn";
const MAX_PROBE_BYTES: u64 = 8 * 1024;

/// The system browser, behind a port so a test drives its step.
pub trait Browser: Send + Sync {
    fn open(&self, url: &Url) -> Result<(), SignInError>;
}

/// What a sign-in is given besides the node and the two ports.
pub struct SignInSettings<'a> {
    pub identity: &'a ClientIdentity,
    /// How long the callback is waited for.
    pub wait: Duration,
    /// The words of the page the browser is answered with.
    pub page: &'a str,
    /// Asked by the person to stop waiting for the browser; nothing is redeemed or kept after it.
    pub cancel: &'a Cancel,
}

/// Signs in to `origin` and keeps the token. `waiting` is told the port before the browser opens, for the person to
/// compare it with the node's page. No token is returned, shown or logged.
pub fn sign_in(
    origin: &NodeOrigin,
    settings: &SignInSettings<'_>,
    browser: &dyn Browser,
    store: &dyn TokenStore,
    waiting: &dyn Fn(u16),
) -> Result<TokenKey, SignInError> {
    store.check().map_err(|_| SignInError::NoSecretStore)?;
    let start = SignInStart::new()?;
    let listener = Loopback::bind()?;
    let port = listener.local_addr()?.port();
    let handoff = start.handoff(origin.url(), port);
    if refuses_loopback(origin, &handoff) {
        return Err(SignInError::NotSetUp);
    }
    waiting(port);
    browser.open(&handoff)?;
    let code = listener.wait(&start.state, settings.wait, settings.page, settings.cancel)?;
    let token = redeem(origin, &code, &start.verifier)?;
    let transport = SignedInTransport::new(origin.clone(), token.clone())
        .map_err(|_| SignInError::BadAnswer)?;
    let me = ReadClient::new(transport, settings.identity.clone())
        .me()
        .map_err(|error| match error {
            crate::Error::Redirect => SignInError::Redirected,
            crate::Error::Transport => SignInError::Unreachable,
            _ => SignInError::BadAnswer,
        })?;
    let key = TokenKey::new(origin, &me.account.id).map_err(|_| SignInError::BadAnswer)?;
    store
        .save(&key, &token)
        .map_err(|_| SignInError::NoSecretStore)?;
    Ok(key)
}

/// Whether the node itself says it does not sign the desktop app in. The handoff is asked once from here, with no
/// redirect followed: a node that answers with anything else, or not at all, is left to the browser.
fn refuses_loopback(origin: &NodeOrigin, handoff: &Url) -> bool {
    let Ok(client) = client(origin) else {
        return false;
    };
    let Ok(response) = client.get(handoff.clone()).send() else {
        return false;
    };
    if response.status().as_u16() != 400 {
        return false;
    }
    let mut body = String::new();
    response
        .take(MAX_PROBE_BYTES)
        .read_to_string(&mut body)
        .is_ok()
        && body.contains(LOOPBACK_OFF)
}
