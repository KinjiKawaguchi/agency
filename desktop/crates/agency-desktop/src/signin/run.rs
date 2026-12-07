//! One sign-in, run on a thread of its own: it waits for the browser and talks to the node, which the main thread
//! must not do. What happens on the way comes back as events on a channel the view reads.
use super::Bridge;
use desktop_client::{
    ClientIdentity, NodeOrigin,
    signin::{Cancel, SignInError, SignInSettings, TokenKey, TokenStore, sign_in},
};
use desktop_words::Words;
use futures::channel::mpsc::UnboundedSender;
use std::{sync::Arc, thread, time::Duration};

/// How long the person has to finish in the browser.
const BROWSER_WITHIN: Duration = Duration::from_secs(300);

pub enum Event {
    /// The port the browser is to come back to, for the person to compare with the node's page.
    Waiting(u16),
    Ended(Result<TokenKey, SignInError>),
}

/// Starts the sign-in and returns the handle that stops it while it waits for the browser.
pub fn begin(
    origin: NodeOrigin,
    words: Words,
    bridge: Bridge,
    store: Arc<dyn TokenStore>,
    events: UnboundedSender<Event>,
) -> Cancel {
    let cancel = Cancel::default();
    let asked = cancel.clone();
    thread::spawn(move || {
        let ended = run(&origin, words, &bridge, store.as_ref(), &asked, &events);
        events.unbounded_send(Event::Ended(ended)).ok();
    });
    cancel
}

fn run(
    origin: &NodeOrigin,
    words: Words,
    bridge: &Bridge,
    store: &dyn TokenStore,
    cancel: &Cancel,
    events: &UnboundedSender<Event>,
) -> Result<TokenKey, SignInError> {
    let identity = ClientIdentity::current(env!("CARGO_PKG_VERSION"), None)
        .map_err(|_| SignInError::BadAnswer)?;
    let settings = SignInSettings {
        identity: &identity,
        wait: BROWSER_WITHIN,
        page: words.sign_in_page(),
        cancel,
    };
    sign_in(origin, &settings, bridge, store, &|port| {
        events.unbounded_send(Event::Waiting(port)).ok();
    })
}
