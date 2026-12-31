//! The page where this app asks to be added as a device of the account (agency#2138, 4c): the name it asks under, the
//! request, the wait with the code to compare, and why a request did not go. What the page says is `desktop-pairing`'s
//! `Screen`; this draws it, and runs the two steps that wait on the node (the request and the read of the list) off the
//! window's thread. The key is the backend's: the page borrows it for each step and never holds it. A backend made with
//! a key in hand (`KeyAndNode`) asks with it; one made before the pair has a key (`StartsOnAsk`, in `starting`) opens or
//! makes the key at the first press that asks, and nothing before.
#![cfg_attr(
    not(any(test, all(windows, feature = "windows-device-key"))),
    expect(
        dead_code,
        reason = "a build opens the page only with a key store it may sign with (`wiring`), and no release has one yet (#2138)"
    )
)]
use agency_proto::{Id, PublicKey};
use desktop_client::signin::KeptFor;
use desktop_components::Prose;
use desktop_decide::{
    Awaited, BookStore, DeviceKey, DeviceNode, Hold, KeyScope, KeyStore, Listing, RawKey,
    open_old_key, replace_device_key,
};
use desktop_pairing::{Failure, NameProblem, Screen, name_problem};
use desktop_words::{PairingSystem, Words};
use gpui::{Context, Entity, EventEmitter, Subscription, Task, Window, div, prelude::*, px};
use gpui_component::{
    ActiveTheme, Disableable,
    button::*,
    input::{Input, InputEvent, InputState},
};
use starting::NodeOf;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

mod approval;
#[cfg(feature = "capture-fixtures")]
pub(crate) mod capture;
mod ended;
mod signers;
pub(crate) mod starting;
#[cfg(test)]
mod tests;
pub(crate) mod wiring;

#[cfg(test)]
pub(crate) use signers::NodePosts;
pub use signers::{Posts, Signers, SignsFor};

/// How long the page waits before it reads the node's list again while a request waits to be approved.
const READ_EVERY: Duration = Duration::from_secs(5);

/// The key and the node the page asks with: the request for the key, and the read of the list that says whether it was
/// added. Both are blocking, and run off the window's thread.
pub trait Backend: Send {
    /// Asks the node to add the key under `name`, from a screen that is not added.
    fn ask(&mut self, screen: &Screen, name: &str) -> Screen;
    /// Reads the node's list for a request that waits.
    fn read(&mut self, screen: &Screen) -> Screen;
    /// Gives the key up to sign with, once the app is added: the key moves into the signing state, and the posts go
    /// through the node's own client, which says the pair the key signs for. Consumes the backend, so nothing of the key
    /// stays behind. Only a page that says it is added calls it (`PairView::take_signing`).
    fn into_signing(self: Box<Self>) -> Option<Signers>;
    /// Makes the app a new key, in place of the one the node said was removed, and holds it from then on: the old key is
    /// dropped in the same step and never signs again. Only a backend whose own last request for its pair ended in the
    /// node saying the key was removed makes one; any other, and one that could not, leaves everything as it was and says
    /// `false`.
    fn replace_key(&mut self) -> bool;
    /// What signs with the old key, for the orgs that `screen`'s list says list it and not the key that waits; none where there is
    /// no such key, or it does not open, and from a backend that keeps no old keys.
    fn old_signing(&mut self, _screen: &Screen) -> Option<Signers> {
        None
    }
}

/// Makes the page a backend: at its start, and each time it starts again after its key was given up. Making one opens and
/// asks nothing.
pub type NewBackend = Box<dyn Fn() -> Box<dyn Backend>>;

/// The app's own key and the node of its sign-in, as pairing sees them: the key is borrowed for each step.
pub struct KeyAndNode<K, N> {
    key: DeviceKey<K>,
    node: N,
    /// The public key of the key that signed the request the node last answered with "removed": set only from the key this
    /// backend holds, never from what the node said, and cleared by any other answer.
    refused: Option<PublicKey>,
    kept: Option<Box<dyn KeptKeys<K>>>,
    /// Makes the node of the sign-in once more: the one an old key signs through, while `node` goes on asking.
    node_of: Option<NodeOf<N>>,
    /// The pair's hold, taken before the key was opened or made and kept for as long as this backend lives, so that a run
    /// that forgets pending keys finds the pair held while a page may ask with the key, an ask is in flight, or a request
    /// of this key is yet to be read.
    hold: Option<Hold>,
}

/// The keys of one pair, as the platform's store and the book keep them.
trait KeptKeys<K>: Send {
    /// The new key that takes the place of the one that was refused, whose public key is `removed`.
    fn replace(&mut self, removed: &PublicKey) -> Option<DeviceKey<K>>;
    /// The old key that `listing` says is still in use.
    fn old(&mut self, listing: &Listing) -> Option<DeviceKey<K>>;
}

struct StoreAndBook<S, B> {
    store: S,
    books: B,
    scope: KeyScope,
}

impl<S, B> KeptKeys<S::Key> for StoreAndBook<S, B>
where
    S: KeyStore + Send,
    B: BookStore + Send,
{
    fn replace(&mut self, removed: &PublicKey) -> Option<DeviceKey<S::Key>> {
        replace_device_key(&mut self.store, &mut self.books, &self.scope, removed).ok()
    }

    fn old(&mut self, listing: &Listing) -> Option<DeviceKey<S::Key>> {
        open_old_key(&mut self.store, &mut self.books, &self.scope, listing)
    }
}

impl<K, N> KeyAndNode<K, N> {
    pub fn new(key: DeviceKey<K>, node: N) -> Self {
        Self {
            key,
            node,
            refused: None,
            kept: None,
            node_of: None,
            hold: None,
        }
    }

    /// The backend that holds the pair of its key until it is dropped: when the page closes, the backend goes with it and
    /// the pair is let go.
    #[must_use]
    pub fn holding(mut self, hold: Hold) -> Self {
        self.hold = Some(hold);
        self
    }

    /// The backend that signs with an old key through a node of its own, which `node_of` makes.
    #[must_use]
    pub fn signing_through(mut self, node_of: NodeOf<N>) -> Self {
        self.node_of = Some(node_of);
        self
    }

    /// The backend that makes a new key through `store`, kept in `books`, for the pair of its key, and opens an old one there.
    #[must_use]
    pub fn replacing<S, B>(mut self, store: S, books: B) -> Self
    where
        S: KeyStore<Key = K> + Send + 'static,
        B: BookStore + Send + 'static,
    {
        let scope = self.key.scope().clone();
        self.kept = Some(Box::new(StoreAndBook {
            store,
            books,
            scope,
        }));
        self
    }

    /// What the node answered: the key that signed the request is the one refused only when the answer says it was removed.
    fn answered(&mut self, screen: &Screen) {
        self.refused = matches!(
            screen,
            Screen::NotAdded {
                failure: Some(Failure::KeyRemoved),
                ..
            }
        )
        .then(|| self.key.public().clone());
    }
}

impl<K, N> Backend for KeyAndNode<K, N>
where
    K: RawKey + Send + 'static,
    N: DeviceNode + KeptFor + Posts + Send,
{
    fn ask(&mut self, screen: &Screen, name: &str) -> Screen {
        let answer = screen.ask(&mut self.node, &self.key, name);
        self.answered(&answer);
        answer
    }

    fn read(&mut self, screen: &Screen) -> Screen {
        let answer = screen.read(&mut self.node);
        self.answered(&answer);
        answer
    }

    fn replace_key(&mut self) -> bool {
        let (Some(removed), Some(kept)) = (self.refused.as_ref(), self.kept.as_mut()) else {
            return false;
        };
        let Some(new) = kept.replace(removed) else {
            return false;
        };
        // The old key is dropped by this assignment: it can sign nothing again, and what was refused is no longer asked about.
        self.key = new;
        self.refused = None;
        true
    }

    fn into_signing(self: Box<Self>) -> Option<Signers> {
        let Self { key, node, .. } = *self;
        Signers::of(key, node)
    }

    fn old_signing(&mut self, screen: &Screen) -> Option<Signers> {
        let key = self.kept.as_mut()?.old(screen.listing()?)?;
        let node = self.node_of.as_mut()?()?;
        Signers::of(key, node)
    }
}

/// The person pressed the button of a notice that says the app is not added: the page where it asks to be added is wanted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddThisApp {
    /// The org of the box, when it does not take the device the app signs with: the one the page is wanted for. None is meant
    /// by it where the app signs with no key.
    pub refused_by: Option<Id>,
}

/// The key of `device` signs nothing more: the key store no longer gives it. The boxes that signed with it offer the page
/// that adds the app. An org that does not take the device is not this: the key still signs for the others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SigningLost {
    pub device: Id,
}

/// The app signs with the old key `device` for the orgs that list it, which are `orgs`, while the page's new key waits: told at
/// each read of the node's list. What signs is given once (`PairView::take_old_signing`), where the boxes sign with no key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OldKeyInUse {
    pub device: Id,
    pub orgs: BTreeSet<Id>,
    /// The list that was read.
    pub listing: Listing,
}

/// The person went back to where they came from.
pub struct Back;

/// The node lists the app's key in the orgs the page waited for: it is added.
pub struct Added;

/// The sign-in is gone and the person asked to sign in again.
pub struct SignInAgain;

pub struct PairView {
    words: Words,
    screen: Screen,
    /// The orgs a request of this page waits for, as the page was last wanted.
    awaited: Awaited,
    input: Entity<InputState>,
    new_backend: NewBackend,
    /// The key and the node: the page's steps lock it, and `take_signing` takes it out. `start_again` puts a new one in.
    backend: Arc<Mutex<Option<Box<dyn Backend>>>>,
    /// What signs with the old key, until the app takes it.
    old_signing: Option<Signers>,
    /// A step waits on the node.
    is_working: bool,
    /// The explanation of how the request gets approved is open, under the code.
    is_approval_open: bool,
    /// The reason why the request ended is open, under its line.
    is_why_open: bool,
    /// The person asked for a new key and the app has not answered yet.
    is_making_key: bool,
    /// The new key could not be made: the old one is as it was.
    is_new_key_failed: bool,
    task: Option<Task<()>>,
    _changes: Subscription,
}

impl EventEmitter<Back> for PairView {}
impl EventEmitter<Added> for PairView {}
impl EventEmitter<OldKeyInUse> for PairView {}
impl EventEmitter<SignInAgain> for PairView {}

impl PairView {
    /// The page for the app on `system`, asking with what `new_backend` makes. The name starts as the system's, which the
    /// person may change.
    pub fn new(
        new_backend: NewBackend,
        system: PairingSystem,
        words: Words,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let first = words.pairing_first_name(system);
        let input = cx.new(|cx| InputState::new(window, cx).default_value(first));
        let changes = cx.subscribe_in(&input, window, |_, _, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let backend = Arc::new(Mutex::new(Some(new_backend())));
        Self {
            words,
            screen: Screen::start(first),
            awaited: Awaited::default(),
            input,
            new_backend,
            backend,
            old_signing: None,
            is_working: false,
            is_approval_open: false,
            is_why_open: false,
            is_making_key: false,
            is_new_key_failed: false,
            task: None,
            _changes: changes,
        }
    }

    /// The key and the node, handed to the app for signing: only once the node lists the key, and once. The page keeps
    /// nothing of the key afterwards (its backend is empty), so a later step asks nothing.
    pub fn take_signing(&mut self) -> Option<Signers> {
        let Screen::Added { .. } = self.screen else {
            return None;
        };
        // Never waits on the window's thread: a step that holds the backend (none does once the page is added, as none is
        // started) leaves the key where it is, and the app asks again.
        let backend = self.backend.try_lock().ok()?.take()?;
        backend.into_signing()
    }

    /// The node's list that said the key is added; none while it is not.
    pub fn added_listing(&self) -> Option<&Listing> {
        match &self.screen {
            Screen::Added { listing, .. } => Some(listing),
            Screen::Waiting { .. } | Screen::Ended { .. } | Screen::NotAdded { .. } => None,
        }
    }

    /// What signs with the old key, handed to the app once, when a read found one that is still in use.
    pub fn take_old_signing(&mut self) -> Option<Signers> {
        self.old_signing.take()
    }

    /// The person wants the page, to be added in the orgs of `awaited`. One that has said the app is added has no key to ask
    /// with, so it starts again as a new page does, with a backend of its own: the next press opens the kept key, or finds it
    /// lost or removed and offers a new one. A page that waits asks again with the same key, so that a key an org has removed
    /// since is found, and waits for `awaited` from now on; a read under way is dropped, since it would answer for the orgs
    /// awaited before. One whose request ended drops its read for the same reason and starts it anew for `awaited`, but asks only
    /// at a press. A page that asks, for the first time or again, goes on as it is, and what it asked for waits for
    /// `awaited`: two asks at a time could leave the page with the answer of one and its backend with that of the other.
    pub fn start_again(&mut self, awaited: Awaited, cx: &mut Context<Self>) {
        self.awaited = awaited;
        match self.screen {
            Screen::Added { .. } => {
                let name = self.name(cx);
                self.backend = Arc::new(Mutex::new(Some((self.new_backend)())));
                self.screen = Screen::start(&name);
                cx.notify();
            }
            Screen::Waiting { .. } if !self.is_working => {
                let name = self.name(cx);
                self.ask(Screen::start(&name), name, cx);
            }
            Screen::Ended { .. } if !self.is_working => {
                self.screen = self.screen.clone().awaiting(&self.awaited);
                self.wait_and_read(cx);
            }
            Screen::Waiting { .. } | Screen::Ended { .. } | Screen::NotAdded { .. } => {}
        }
    }

    /// Whether the page still holds a key.
    #[cfg(test)]
    pub(crate) fn holds_key(&self) -> bool {
        self.backend.lock().is_ok_and(|backend| backend.is_some())
    }

    /// What the page shows now.
    #[cfg(test)]
    pub(crate) fn screen(&self) -> &Screen {
        &self.screen
    }

    /// Whether a new key was asked for and not yet answered.
    #[cfg(test)]
    pub(crate) fn is_making_key(&self) -> bool {
        self.is_making_key
    }

    /// Whether the explanation of how the request gets approved is open.
    #[cfg(test)]
    pub(crate) fn is_approval_open(&self) -> bool {
        self.is_approval_open
    }

    fn name(&self, cx: &gpui::App) -> String {
        self.input.read(cx).value().to_string()
    }

    /// The person pressed the button: a request is asked for, unless the name is a problem or a step waits.
    fn press_ask(&mut self, cx: &mut Context<Self>) {
        let name = self.name(cx);
        let screen = match &self.screen {
            Screen::NotAdded { .. } => self.screen.clone(),
            // Asked again as a first request is, with the key the backend holds.
            Screen::Ended { .. } => Screen::start(&name),
            Screen::Waiting { .. } | Screen::Added { .. } => return,
        };
        if self.is_working || self.is_making_key || name_problem(&name).is_some() {
            return;
        }
        self.ask(screen, name, cx);
    }

    /// Asks from `screen` under `name`, off the window's thread, and goes on from what came of it.
    fn ask(&mut self, screen: Screen, name: String, cx: &mut Context<Self>) {
        self.is_working = true;
        let backend = self.backend.clone();
        let signs_with_none = self.signs_with_none();
        let next = cx.background_executor().spawn(async move {
            match backend.lock().as_deref_mut() {
                Ok(Some(backend)) => {
                    let answer = backend.ask(&screen, &name);
                    with_old_signing(backend.as_mut(), answer, signs_with_none)
                }
                // Taken out for signing, or poisoned: nothing is asked.
                Ok(None) | Err(_) => (screen, None),
            }
        });
        self.task = Some(cx.spawn(async move |this, cx| {
            let (answer, old_signing) = next.await;
            this.update(cx, |this, cx| {
                let screen = this.screen.clone().after_asking(answer);
                this.stepped(screen, old_signing, cx);
            })
            .ok();
        }));
        cx.notify();
    }

    /// Whether the app signs with no key while this page's waits, so that an old one is looked for.
    fn signs_with_none(&self) -> bool {
        self.awaited.signing().is_none()
    }

    /// The app signs with the old key from now on, and the page's key takes its place once no org is lost by it. An app that
    /// signs by now keeps the key it has.
    fn keep_old_signing(&mut self, old_signing: Signers) {
        if let (true, Some(device)) = (self.signs_with_none(), old_signing.device()) {
            self.awaited = Awaited::Replacing {
                signing: device.clone(),
            };
            self.old_signing = Some(old_signing);
        }
    }

    /// A step ended: the screen is what it said, and the list is read again after a while where a request waits or ended. An old key
    /// that the step found in use signs until the app is added, for the orgs that list it.
    fn stepped(&mut self, screen: Screen, old_signing: Option<Signers>, cx: &mut Context<Self>) {
        if let Some(old_signing) = old_signing {
            self.keep_old_signing(old_signing);
        }
        self.is_working = false;
        self.is_approval_open = self.is_approval_open && matches!(screen, Screen::Waiting { .. });
        self.is_why_open = self.is_why_open && matches!(screen, Screen::Ended { .. });
        let was_added = matches!(self.screen, Screen::Added { .. });
        self.screen = screen.awaiting(&self.awaited);
        if let (Some((device, orgs)), Some(listing)) =
            (self.screen.old_key(), self.screen.listing().cloned())
        {
            cx.emit(OldKeyInUse {
                device,
                orgs,
                listing,
            });
        }
        match self.screen {
            Screen::Waiting { .. } | Screen::Ended { .. } => self.wait_and_read(cx),
            Screen::Added { .. } if !was_added => {
                self.task = None;
                cx.emit(Added);
            }
            Screen::Added { .. } | Screen::NotAdded { .. } => self.task = None,
        }
        cx.notify();
    }

    /// The person pressed the button that opens or closes the explanation.
    fn press_how(&mut self, cx: &mut Context<Self>) {
        self.is_approval_open = !self.is_approval_open;
        cx.notify();
    }

    /// The explanation, under the code: why the codes are compared, where each org's request is approved, and the command
    /// that approves on the node's machine, which is drawn as it is.
    fn approval_block(&self, cx: &mut Context<Self>) -> gpui::Div {
        let words = self.words;
        let muted = cx.theme().muted_foreground;
        let text = approval::approval_text(words, self.screen.approval().as_ref());
        div()
            .debug_selector(|| "pair-approval".into())
            .max_w(px(560.))
            .flex()
            .flex_col()
            .gap_2()
            .child(Prose::new(text.why))
            .children(text.orgs.into_iter().map(|(org, sentence)| {
                div()
                    .flex()
                    .flex_col()
                    .child(div().font_weight(gpui::FontWeight::BOLD).child(org))
                    .child(Prose::new(sentence))
            }))
            .child(
                div()
                    .debug_selector(|| "pair-command".into())
                    .p_2()
                    .rounded_md()
                    .bg(cx.theme().muted)
                    .font_family("monospace")
                    .child(text.command),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(Prose::new(text.note)),
            )
    }

    fn wait_and_read(&mut self, cx: &mut Context<Self>) {
        let (backend, screen) = (self.backend.clone(), self.screen.clone());
        let signs_with_none = self.signs_with_none();
        let timer = cx.background_executor().timer(READ_EVERY);
        let read = cx.background_executor().spawn(async move {
            timer.await;
            match backend.lock().as_deref_mut() {
                Ok(Some(backend)) => {
                    let answer = backend.read(&screen);
                    with_old_signing(backend.as_mut(), answer, signs_with_none)
                }
                Ok(None) | Err(_) => (screen, None),
            }
        });
        self.task = Some(cx.spawn(async move |this, cx| {
            let (screen, old_signing) = read.await;
            this.update(cx, |this, cx| this.stepped(screen, old_signing, cx))
                .ok();
        }));
    }

    pub(crate) fn state_line(&self) -> String {
        let words = self.words;
        let line = match &self.screen {
            Screen::NotAdded {
                failure: Some(failure),
                ..
            } => match failure {
                Failure::Unreachable => words.pairing_unreachable(),
                Failure::SignedOut => words.pairing_signed_out(),
                Failure::Refused => words.pairing_refused(),
                Failure::KeyRemoved => words.pairing_key_removed(),
                Failure::NotAsked => words.pairing_ask_failed(),
                Failure::KeysNotStarted(why) => starting::keys_not_started_line(words, *why),
                Failure::PairInUse => words.pairing_key_in_use(),
            },
            Screen::NotAdded { failure: None, .. } => words.pairing_not_added(),
            Screen::Waiting { .. } => {
                let orgs = self.screen.awaited_orgs();
                let names: Vec<String> = orgs.iter().map(ToString::to_string).collect();
                return words.pairing_waiting_for(&names);
            }
            Screen::Ended { .. } => words.pairing_request_ended(),
            Screen::Added { .. } => words.pairing_added(),
        };
        line.to_owned()
    }

    /// Whether the page offers a new key: the node said the app's key was removed, or the key kept is gone or refused.
    fn offers_new_key(&self) -> bool {
        matches!(
            self.screen,
            Screen::NotAdded {
                failure: Some(failure),
                ..
            } if failure.offers_new_key()
        )
    }

    /// The person pressed the button for a new key: the backend makes one, off the window's thread, once for each press that is
    /// not yet answered. No request and no read goes while it is made, and the page starts again with the new key.
    fn press_new_key(&mut self, cx: &mut Context<Self>) {
        if !self.offers_new_key() || self.is_making_key {
            return;
        }
        self.is_making_key = true;
        self.is_new_key_failed = false;
        let backend = self.backend.clone();
        let made = cx.background_executor().spawn(async move {
            match backend.lock().as_deref_mut() {
                Ok(Some(backend)) => backend.replace_key(),
                Ok(None) | Err(_) => false,
            }
        });
        self.task = Some(cx.spawn(async move |this, cx| {
            let is_made = made.await;
            this.update(cx, |this, cx| this.new_key_made(is_made, cx))
                .ok();
        }));
        cx.notify();
    }

    /// The backend answered: with a new key the page starts again at the name (the next request is a fresh one for the new
    /// key, and nothing of the refused one is shown again); without, it says so and the person may press again.
    fn new_key_made(&mut self, is_made: bool, cx: &mut Context<Self>) {
        self.is_making_key = false;
        self.task = None;
        if is_made {
            self.is_new_key_failed = false;
            self.screen = Screen::start(&self.name(cx));
        } else {
            self.is_new_key_failed = self.offers_new_key();
        }
        cx.notify();
    }

    fn problem_line(&self, name: &str) -> Option<&'static str> {
        name_problem(name).map(|problem| match problem {
            NameProblem::Empty => self.words.pairing_name_empty(),
            NameProblem::TooLong => self.words.pairing_name_long(),
        })
    }

    /// The button under the state line: to ask, or after a sign-in that is gone, to sign in.
    fn control(&self, name: &str, cx: &mut Context<Self>) -> Option<Button> {
        let words = self.words;
        match &self.screen {
            Screen::NotAdded {
                failure: Some(Failure::SignedOut),
                ..
            } => Some(
                Button::new("pair-sign-in")
                    .debug_selector(|| "pair-sign-in".into())
                    .primary()
                    .label(words.sign_in_button())
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(SignInAgain))),
            ),
            Screen::NotAdded {
                failure: Some(failure),
                ..
            } if failure.offers_new_key() => Some(
                Button::new("pair-new-key")
                    .debug_selector(|| "pair-new-key".into())
                    .primary()
                    .label(if self.is_making_key {
                        words.pairing_making_new_key()
                    } else {
                        words.pairing_make_new_key()
                    })
                    .disabled(self.is_making_key)
                    .on_click(cx.listener(|this, _, _, cx| this.press_new_key(cx))),
            ),
            Screen::NotAdded { .. } => Some(
                Button::new("pair-ask")
                    .debug_selector(|| "pair-ask".into())
                    .primary()
                    .label(if self.is_working {
                        words.pairing_asking()
                    } else {
                        words.pairing_ask()
                    })
                    .disabled(self.is_working || name_problem(name).is_some())
                    .on_click(cx.listener(|this, _, _, cx| this.press_ask(cx))),
            ),
            Screen::Ended { .. } => Some(self.ask_again_button(cx)),
            Screen::Waiting { .. } | Screen::Added { .. } => None,
        }
    }
}

/// What a step of `backend` came to, with what signs with the old key where the app `signs_with_none`.
fn with_old_signing(
    backend: &mut dyn Backend,
    answer: Screen,
    signs_with_none: bool,
) -> (Screen, Option<Signers>) {
    let old_signing = signs_with_none
        .then(|| backend.old_signing(&answer))
        .flatten();
    (answer, old_signing)
}

impl Render for PairView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let words = self.words;
        let name = self.name(cx);
        let muted = cx.theme().muted_foreground;
        let fields = match &self.screen {
            Screen::NotAdded {
                failure: Some(failure),
                ..
            } if failure.offers_new_key() => div()
                .debug_selector(|| "pair-key-removed".into())
                .max_w(px(560.))
                .flex()
                .flex_col()
                .gap_1()
                .child(Prose::new(words.pairing_key_removed_every_org()))
                .children(self.is_new_key_failed.then(|| {
                    div()
                        .debug_selector(|| "pair-new-key-failed".into())
                        .text_color(crate::colors::attention_text(cx.theme()))
                        .child(Prose::new(words.pairing_new_key_failed()))
                })),
            Screen::NotAdded { .. } => {
                let problem = self.problem_line(&name);
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .child(words.pairing_name_label()),
                    )
                    .child(
                        div()
                            .max_w(px(420.))
                            .child(Input::new(&self.input).disabled(self.is_working)),
                    )
                    .child(match problem {
                        Some(problem) => div()
                            .debug_selector(|| "pair-problem".into())
                            .text_sm()
                            .text_color(crate::colors::attention_text(cx.theme()))
                            .child(problem),
                        None => div()
                            .debug_selector(|| "pair-help".into())
                            .text_sm()
                            .text_color(muted)
                            .child(words.pairing_name_help()),
                    })
            }
            Screen::Waiting { .. } => div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(words.pairing_code_label()),
                )
                .child(
                    div()
                        .debug_selector(|| "pair-code".into())
                        .text_2xl()
                        .child(self.screen.code().unwrap_or_default()),
                )
                .child(
                    Button::new("pair-how")
                        .debug_selector(|| "pair-how".into())
                        .ghost()
                        .label(words.pairing_how_approved())
                        .on_click(cx.listener(|this, _, _, cx| this.press_how(cx))),
                )
                .when(self.is_approval_open, |fields| {
                    fields.child(self.approval_block(cx))
                }),
            Screen::Ended { .. } => self.why_block(cx),
            Screen::Added { device_id, .. } => div()
                .debug_selector(|| "pair-id".into())
                .text_sm()
                .text_color(muted)
                .child(words.pairing_added_as(device_id)),
        };
        div()
            .debug_selector(|| "pair".into())
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .p_5()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                Button::new("pair-back")
                    .debug_selector(|| "pair-back".into())
                    .ghost()
                    .label(format!("‹ {}", words.nav_inbox()))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Back))),
            )
            .child(div().text_xl().child(words.pairing_ask()))
            .child(self.state_block(cx))
            .child(fields)
            .child(
                div()
                    .debug_selector(|| "pair-key-place".into())
                    .max_w(px(560.))
                    .text_sm()
                    .text_color(muted)
                    .child(Prose::new(words.pairing_key_place())),
            )
            .children(self.control(&name, cx))
    }
}
