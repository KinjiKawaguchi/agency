//! The backend of the page that has no key yet: the key of the pair is opened, or made, when the person first asks to be
//! added, and not when the page opens, so that a person who only looks at the page leaves nothing in the platform's store
//! or in the book. The start is `start_device_key`: it reads the book, opens the key the book keeps and makes one only when
//! the book keeps none, and none of it on a machine with no qualification record that holds there. The node is made at the start too, from the kept sign-in, and a sign-in that is gone makes no key.
//! When a start fails, nothing is asked of the node, the page says why, and the next press starts again.
//!
//! A key the book keeps that the platform no longer holds, or holds so that it may not sign, is never replaced by a start:
//! the page says so and offers a new key, and only the person's press makes one (`replace_key`). That press starts again
//! from the book as it is then, and replaces the key it keeps only when that key is found gone or refused again, through
//! `replace_device_key`; a press that makes nothing can be pressed again.
use super::{Backend, KeyAndNode, Posts, Signers};
use agency_proto::PublicKey;
use desktop_client::signin::KeptFor;
use desktop_decide::{
    BookStore, DeviceKey, DeviceNode, Hold, Holds, KeyScope, KeyStore, NotStarted,
    QualificationRecords, RawKey, Unavailable, replace_device_key, start_device_key,
};
use desktop_pairing::{Failure, Screen};
use desktop_words::Words;

/// The node of the kept sign-in, or none when no sign-in is kept any more. It reads the sign-in's store, so a start calls it
/// off the window's thread.
pub type NodeOf<N> = Box<dyn FnMut() -> Option<N> + Send>;

/// The machine's qualification record, read at each start.
pub type Records = Box<dyn QualificationRecords + Send>;

/// What the page needs to start its key: the platform's store, the book that names the keys, the machine's record, the node of the sign-in, and
/// the pairs in use, which a start claims for as long as the backend it makes lives.
struct Parts<S, B, N> {
    store: S,
    books: B,
    records: Records,
    node_of: NodeOf<N>,
    holds: Holds,
    /// The last start found the key the book keeps gone or refused, and no start since has opened or made a key: the page
    /// offers a new key, and only then does the person's press for one make it.
    is_key_lost: bool,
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
    pub fn new(store: S, books: B, records: Records, node_of: NodeOf<N>, holds: Holds) -> Self {
        Self {
            state: State::Starting(Parts {
                store,
                books,
                records,
                node_of,
                holds,
                is_key_lost: false,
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
    /// something else holds (an earlier page still finishing a step, or a run that forgets pending keys) is not started now.
    /// `key` opens or makes the key of the pair.
    fn begin(
        parts: &mut Parts<S, B, N>,
        key: impl FnOnce(
            &mut S,
            &mut B,
            &mut dyn QualificationRecords,
            &KeyScope,
        ) -> Result<DeviceKey<S::Key>, Failure>,
    ) -> Result<(DeviceKey<S::Key>, N, Hold), Failure> {
        let node = (parts.node_of)().ok_or(Failure::SignedOut)?;
        let scope = node.scope().clone();
        let hold = parts.holds.claim(&scope).ok_or(Failure::PairInUse)?;
        let key = key(
            &mut parts.store,
            &mut parts.books,
            parts.records.as_mut(),
            &scope,
        )?;
        Ok((key, node, hold))
    }

    /// The key the book keeps for `scope`, when `why` says the platform lost it or refuses it: the key a new one may replace.
    fn lost_key(books: &mut B, scope: &KeyScope, why: NotStarted) -> Option<PublicKey> {
        let NotStarted::Key(Unavailable::Gone | Unavailable::Refused(_)) = why else {
            return None;
        };
        Some(books.load().ok()?.find(scope)?.public().clone())
    }

    /// The pair's key, opened from the book or made when the book keeps none. A key kept that is gone or refused is not
    /// replaced here: the page offers a new one.
    fn start(parts: &mut Parts<S, B, N>) -> Result<(DeviceKey<S::Key>, N, Hold), Failure> {
        let started = Self::begin(parts, |store, books, records, scope| {
            start_device_key(store, books, records, scope).map_err(Failure::KeysNotStarted)
        });
        parts.is_key_lost = matches!(&started, Err(failure) if failure.offers_new_key());
        started
    }

    /// The person asked for a new key, which the page offers only after a start found the key lost: a start from the book as it
    /// is now, and when the key it keeps is gone or refused, a new key in its place. A key that opens (another window made one
    /// since) is the pair's key, and nothing is made. A press that makes nothing leaves the offer, so the person may press again.
    fn start_over(parts: &mut Parts<S, B, N>) -> Result<(DeviceKey<S::Key>, N, Hold), Failure> {
        if !parts.is_key_lost {
            return Err(Failure::NotAsked);
        }
        Self::begin(parts, |store, books, records, scope| {
            let why = match start_device_key(store, books, records, scope) {
                Ok(key) => return Ok(key),
                Err(why) => why,
            };
            let lost = Self::lost_key(books, scope, why).ok_or(Failure::KeysNotStarted(why))?;
            replace_device_key(store, books, scope, &lost).map_err(|_| Failure::KeysNotStarted(why))
        })
    }

    /// The backend of a key that was opened or made: the store and the book go into it, for the key the node may remove later.
    fn become_started(&mut self, (key, node, hold): (DeviceKey<S::Key>, N, Hold)) {
        let State::Starting(Parts { store, books, .. }) =
            std::mem::replace(&mut self.state, State::Moving)
        else {
            unreachable!("only a backend that is starting starts a key");
        };
        let started = KeyAndNode::new(key, node)
            .holding(hold)
            .replacing(store, books);
        self.state = State::Started(Box::new(started));
    }

    /// The started backend, starting it now when it is not: the failure that says why it is not.
    fn started(&mut self) -> Result<&mut KeyAndNode<S::Key, N>, Failure> {
        if let State::Starting(parts) = &mut self.state {
            let started = Self::start(parts)?;
            self.become_started(started);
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
            State::Starting(parts) => match Self::start_over(parts) {
                Ok(started) => {
                    self.become_started(started);
                    true
                }
                Err(_) => false,
            },
            State::Moving => false,
        }
    }

    fn into_signing(self: Box<Self>) -> Option<Signers> {
        match self.state {
            State::Started(started) => started.into_signing(),
            State::Starting(_) | State::Moving => None,
        }
    }
}

/// The words of a key that was not started, as the page says them.
pub fn keys_not_started_line(words: Words, why: NotStarted) -> &'static str {
    match why {
        NotStarted::MachineNotQualified => words.pairing_machine_not_qualified(),
        NotStarted::BookUnread => words.pairing_keys_unread(),
        NotStarted::BookChanged => words.pairing_keys_changed(),
        NotStarted::BookNotWritten => words.pairing_keys_not_written(),
        NotStarted::BookNotConfirmed => words.pairing_keys_not_confirmed(),
        NotStarted::Key(Unavailable::Gone | Unavailable::Refused(_)) => words.pairing_key_lost(),
        NotStarted::Key(_) => words.pairing_key_unusable(),
    }
}
