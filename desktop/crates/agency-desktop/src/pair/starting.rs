//! The backend of the page that has no key yet: the key of the pair is opened, or made, when the person first asks to be
//! added, and not when the page opens, so that a person who only looks at the page leaves nothing in the platform's store
//! or in the book. The start is `start_device_key`: it reads the book, opens the key the book keeps and makes one only when
//! the book keeps none. The node is made at the start too, from the kept sign-in, and a sign-in that is gone makes no key.
//! When a start fails, nothing is asked of the node, the page says why, and the next press starts again.
use super::{Backend, KeyAndNode, Posts, TalkSigners};
use desktop_client::signin::KeptFor;
use desktop_decide::{
    BookStore, DeviceKey, DeviceNode, Hold, Holds, KeyStore, NotStarted, RawKey, Unavailable,
    start_device_key,
};
use desktop_pairing::{Failure, Screen};
use desktop_words::Words;

/// The node of the kept sign-in, or none when no sign-in is kept any more. It reads the sign-in's store, so a start calls it
/// off the window's thread.
pub type NodeOf<N> = Box<dyn FnMut() -> Option<N> + Send>;

/// What the page needs to start its key: the platform's store, the book that names the keys, the node of the sign-in, and
/// the pairs in use, which a start claims for as long as the backend it makes lives.
struct Parts<S, B, N> {
    store: S,
    books: B,
    node_of: NodeOf<N>,
    holds: Holds,
}

enum State<S: KeyStore, B, N> {
    Starting(Parts<S, B, N>),
    Started(Box<KeyAndNode<S::Key, N>>),
    /// Only while a start moves the parts into the backend it made.
    Moving,
}

/// A backend that starts its key on the first press that asks, and is the backend of that key from then on.
pub struct StartsOnAsk<S: KeyStore, B, N> {
    state: State<S, B, N>,
}

impl<S: KeyStore, B, N> StartsOnAsk<S, B, N> {
    #[must_use]
    pub fn new(store: S, books: B, node_of: NodeOf<N>, holds: Holds) -> Self {
        Self {
            state: State::Starting(Parts {
                store,
                books,
                node_of,
                holds,
            }),
        }
    }
}

impl<S, B, N> StartsOnAsk<S, B, N>
where
    S: KeyStore + Send + 'static,
    S::Key: RawKey + Send + 'static,
    B: BookStore + Send + 'static,
    N: DeviceNode + KeptFor + Posts + Send + 'static,
{
    /// The key, the node and the hold of the pair, or why there are none. The node is made first, so that a sign-in that is
    /// gone makes no key; the pair is claimed before the book is read, and let go again when nothing is made of it. A pair that
    /// something else holds (a run that forgets pending keys) is not started now: it is said as a key that could not be made.
    fn start(parts: &mut Parts<S, B, N>) -> Result<(DeviceKey<S::Key>, N, Hold), Failure> {
        let node = (parts.node_of)().ok_or(Failure::SignedOut)?;
        let scope = node.scope().clone();
        let unusable = Failure::KeysNotStarted(NotStarted::Key(Unavailable::Failed));
        let hold = parts.holds.claim(&scope).ok_or(unusable)?;
        let key = start_device_key(&mut parts.store, &mut parts.books, &scope)
            .map_err(Failure::KeysNotStarted)?;
        Ok((key, node, hold))
    }

    /// The started backend, starting it now when it is not: the failure that says why it is not.
    fn started(&mut self) -> Result<&mut KeyAndNode<S::Key, N>, Failure> {
        if let State::Starting(parts) = &mut self.state {
            let (key, node, hold) = Self::start(parts)?;
            let State::Starting(Parts { store, books, .. }) =
                std::mem::replace(&mut self.state, State::Moving)
            else {
                unreachable!("the state was seen starting just above");
            };
            let started = KeyAndNode::new(key, node)
                .holding(hold)
                .replacing(store, books);
            self.state = State::Started(Box::new(started));
        }
        match &mut self.state {
            State::Started(started) => Ok(started),
            State::Starting(_) | State::Moving => {
                unreachable!("a start either made the backend or returned its failure")
            }
        }
    }
}

impl<S, B, N> Backend for StartsOnAsk<S, B, N>
where
    S: KeyStore + Send + 'static,
    S::Key: RawKey + Send + 'static,
    B: BookStore + Send + 'static,
    N: DeviceNode + KeptFor + Posts + Send + 'static,
{
    fn ask(&mut self, screen: &Screen, name: &str) -> Screen {
        // A press that asks nothing starts nothing: no key is made for a name the node would refuse.
        if let Some(unasked) = screen.unasked(name) {
            return unasked;
        }
        match self.started() {
            Ok(started) => started.ask(screen, name),
            Err(failure) => Screen::not_asked(name, failure),
        }
    }

    fn read(&mut self, screen: &Screen) -> Screen {
        match &mut self.state {
            State::Started(started) => started.read(screen),
            State::Starting(_) | State::Moving => screen.clone(),
        }
    }

    fn replace_key(&mut self) -> bool {
        match &mut self.state {
            State::Started(started) => started.replace_key(),
            State::Starting(_) | State::Moving => false,
        }
    }

    fn into_signing(self: Box<Self>) -> Option<TalkSigners> {
        match self.state {
            State::Started(started) => started.into_signing(),
            State::Starting(_) | State::Moving => None,
        }
    }
}

/// The words of a key that was not started, as the page says them.
pub fn keys_not_started_line(words: Words, why: NotStarted) -> &'static str {
    match why {
        NotStarted::BookUnread => words.pairing_keys_unread(),
        NotStarted::BookChanged => words.pairing_keys_changed(),
        NotStarted::BookNotWritten => words.pairing_keys_not_written(),
        NotStarted::BookNotConfirmed => words.pairing_keys_not_confirmed(),
        NotStarted::Key(_) => words.pairing_key_unusable(),
    }
}
