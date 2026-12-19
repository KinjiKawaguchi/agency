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
use crate::talk::{PostMessage, PostOpener, TalkReady, TalkSigning};
use agency_proto::PublicKey;
use desktop_client::{ReadTransport, WriteTransport, signin::KeptFor};
use desktop_components::Prose;
use desktop_decide::{
    BookStore, DeviceKey, DeviceNode, Hold, KeyStore, RawKey, replace_device_key,
};
use desktop_pairing::HttpDeviceNode;
use desktop_pairing::{Failure, NameProblem, Screen, name_problem};
use desktop_talk::Place;
use desktop_words::{PairingSystem, Words};
use gpui::{Context, Entity, EventEmitter, Subscription, Task, Window, div, prelude::*, px};
use gpui_component::{
    ActiveTheme, Disableable,
    button::*,
    input::{Input, InputEvent, InputState},
};
use std::sync::{Arc, Mutex};
use std::time::Duration;

mod approval;
pub(crate) mod starting;
#[cfg(test)]
mod tests;
pub(crate) mod wiring;

/// How long the page waits before it reads the node's list again while a request waits to be approved.
const READ_EVERY: Duration = Duration::from_secs(5);

/// The key and the node the page asks with: the request for the key, and the read of the list that says whether it was
/// added. Both are blocking, and run off the window's thread.
pub trait Backend: Send {
    /// Asks the node to add the key under `name`, from a screen that is not added.
    fn ask(&mut self, screen: &Screen, name: &str) -> Screen;
    /// Reads the node's list for a request that waits.
    fn read(&mut self, screen: &Screen) -> Screen;
    /// Gives the key up to sign with, once the app is added: the key moves into the signing state, and the post goes
    /// through the node's own client, which says the pair the key signs for. Consumes the backend, so nothing of the key
    /// stays behind. Only a page that says it is added calls it (`PairView::take_signing`).
    #[cfg_attr(
        all(windows, feature = "windows-device-key", not(test)),
        expect(
            dead_code,
            reason = "the app takes the key for signing only once the page says it is added, the next step of #2138"
        )
    )]
    fn into_signing(self: Box<Self>) -> Option<TalkSigners>;
    /// Makes the app a new key, in place of the one the node said was removed, and holds it from then on: the old key is
    /// dropped in the same step and never signs again. Only a backend whose own last request for its pair ended in the
    /// node saying the key was removed makes one; any other, and one that could not, leaves everything as it was and says
    /// `false`.
    fn replace_key(&mut self) -> bool;
}

/// What the app writes to agents with, once the app is added: the key's signing state and the post of the client that
/// the key's pair came from. They are made together, from one node, so the signer of a message and the client that posts
/// it are one sign-in's.
#[cfg_attr(
    all(windows, feature = "windows-device-key", not(test)),
    expect(
        dead_code,
        reason = "the app takes the key for signing only once the page says it is added, the next step of #2138"
    )
)]
pub struct TalkSigners {
    pub signing: TalkSigning,
    pub post: PostOpener,
}

/// A node whose own client posts what the key signs, and which gives its client up for that.
pub trait Posts {
    /// The post of the node's client, for the place of each conversation. Consumes the node.
    #[cfg_attr(
        all(windows, feature = "windows-device-key", not(test)),
        expect(
            dead_code,
            reason = "the app takes the key for signing only once the page says it is added, the next step of #2138"
        )
    )]
    fn post_opener(self) -> PostOpener;
}

/// The app's own key and the node of its sign-in, as pairing sees them: the key is borrowed for each step.
pub struct KeyAndNode<K, N> {
    key: DeviceKey<K>,
    node: N,
    /// The public key of the key that signed the request the node last answered with "removed": set only from the key this
    /// backend holds, never from what the node said, and cleared by any other answer.
    refused: Option<PublicKey>,
    replacement: Option<Replacement<K>>,
    /// The pair's hold, taken before the key was opened or made and kept for as long as this backend lives, so that a run
    /// that forgets pending keys finds the pair held while a page may ask with the key, an ask is in flight, or a request
    /// of this key is yet to be read.
    hold: Option<Hold>,
}

/// What makes the new key of a pair: given the public key that was refused, the key that takes its place, or `None`.
type Replacement<K> = Box<dyn FnMut(&PublicKey) -> Option<DeviceKey<K>> + Send>;

impl<K, N> KeyAndNode<K, N> {
    pub fn new(key: DeviceKey<K>, node: N) -> Self {
        Self {
            key,
            node,
            refused: None,
            replacement: None,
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

    /// The backend that makes a new key through `store`, kept in `books`, for the pair of its key.
    #[must_use]
    pub fn replacing<S, B>(mut self, mut store: S, mut books: B) -> Self
    where
        S: KeyStore<Key = K> + Send + 'static,
        B: BookStore + Send + 'static,
    {
        let scope = self.key.scope().clone();
        self.replacement = Some(Box::new(move |removed| {
            replace_device_key(&mut store, &mut books, &scope, removed).ok()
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
        let (Some(removed), Some(replacement)) = (self.refused.as_ref(), self.replacement.as_mut())
        else {
            return false;
        };
        let Some(new) = replacement(removed) else {
            return false;
        };
        // The old key is dropped by this assignment: it can sign nothing again, and what was refused is no longer asked about.
        self.key = new;
        self.refused = None;
        true
    }

    fn into_signing(self: Box<Self>) -> Option<TalkSigners> {
        let Self { key, node, .. } = *self;
        // The pair is the node's (`KeptFor`), and a key of another pair is refused.
        let ready = TalkReady::of(key, &node).ok()?;
        Some(TalkSigners {
            signing: TalkSigning::Ready(Box::new(ready)),
            post: node.post_opener(),
        })
    }
}

impl<T> Posts for HttpDeviceNode<T>
where
    T: ReadTransport + WriteTransport + Send + Sync + 'static,
{
    fn post_opener(self) -> PostOpener {
        let client = Arc::new(self.into_client());
        Arc::new(move |place: &Place| {
            let (client, org, team) = (client.clone(), place.org.clone(), place.team.clone());
            let post: PostMessage =
                Arc::new(move |body: &[u8]| client.post_message(&org, &team, body));
            post
        })
    }
}

/// The person pressed the button of a notice that says the app is not added: the page where it asks to be added is wanted.
pub struct AddThisApp;

/// The person went back to where they came from.
pub struct Back;

/// The node lists the app's key: it is added.
pub struct Added;

/// The sign-in is gone and the person asked to sign in again.
pub struct SignInAgain;

pub struct PairView {
    words: Words,
    screen: Screen,
    input: Entity<InputState>,
    /// The key and the node: the page's steps lock it, and `take_signing` takes it out for good.
    backend: Arc<Mutex<Option<Box<dyn Backend>>>>,
    /// A step waits on the node.
    is_working: bool,
    /// The explanation of how the request gets approved is open, under the code.
    is_approval_open: bool,
    /// The person asked for a new key and the app has not answered yet.
    is_making_key: bool,
    /// The new key could not be made: the old one is as it was.
    is_new_key_failed: bool,
    task: Option<Task<()>>,
    _changes: Subscription,
}

impl EventEmitter<Back> for PairView {}
impl EventEmitter<Added> for PairView {}
impl EventEmitter<SignInAgain> for PairView {}

impl PairView {
    /// The page for the app on `system`, asking with `backend`. The name starts as the system's, which the person may
    /// change.
    pub fn new(
        backend: Box<dyn Backend>,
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
        Self {
            words,
            screen: Screen::start(first),
            input,
            backend: Arc::new(Mutex::new(Some(backend))),
            is_working: false,
            is_approval_open: false,
            is_making_key: false,
            is_new_key_failed: false,
            task: None,
            _changes: changes,
        }
    }

    /// The key and the node, handed to the app for signing: only once the node lists the key, and once. The page keeps
    /// nothing of the key afterwards (its backend is empty), so a later step asks nothing.
    #[cfg_attr(
        all(windows, feature = "windows-device-key", not(test)),
        expect(
            dead_code,
            reason = "the app takes the key for signing only once the page says it is added, the next step of #2138"
        )
    )]
    pub fn take_signing(&mut self) -> Option<TalkSigners> {
        let Screen::Added { .. } = self.screen else {
            return None;
        };
        // Never waits on the window's thread: a step that holds the backend (none does once the page is added, as none is
        // started) leaves the key where it is, and the app asks again.
        let backend = self.backend.try_lock().ok()?.take()?;
        backend.into_signing()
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
        let Screen::NotAdded { .. } = self.screen else {
            return;
        };
        if self.is_working || self.is_making_key || name_problem(&name).is_some() {
            return;
        }
        self.is_working = true;
        let (backend, screen) = (self.backend.clone(), self.screen.clone());
        let next = cx.background_executor().spawn(async move {
            match backend.lock().as_deref_mut() {
                Ok(Some(backend)) => backend.ask(&screen, &name),
                // Taken out for signing, or poisoned: nothing is asked.
                Ok(None) | Err(_) => screen,
            }
        });
        self.task = Some(cx.spawn(async move |this, cx| {
            let screen = next.await;
            this.update(cx, |this, cx| this.stepped(screen, cx)).ok();
        }));
        cx.notify();
    }

    /// A step ended: the screen is what it said, and a request that waits is read again after a while.
    fn stepped(&mut self, screen: Screen, cx: &mut Context<Self>) {
        self.is_working = false;
        self.is_approval_open = self.is_approval_open && matches!(screen, Screen::Waiting { .. });
        let was_added = matches!(self.screen, Screen::Added { .. });
        self.screen = screen;
        match self.screen {
            Screen::Waiting { .. } => self.wait_and_read(cx),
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
        let text = approval::approval_text(words, self.screen.approval());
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
        let timer = cx.background_executor().timer(READ_EVERY);
        let read = cx.background_executor().spawn(async move {
            timer.await;
            match backend.lock().as_deref_mut() {
                Ok(Some(backend)) => backend.read(&screen),
                Ok(None) | Err(_) => screen,
            }
        });
        self.task = Some(cx.spawn(async move |this, cx| {
            let screen = read.await;
            this.update(cx, |this, cx| this.stepped(screen, cx)).ok();
        }));
    }

    fn state_line(&self) -> &'static str {
        let words = self.words;
        match &self.screen {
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
            Screen::Waiting { .. } => words.pairing_waiting(),
            Screen::Added { .. } => words.pairing_added(),
        }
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
            Screen::Waiting { .. } | Screen::Added { .. } => None,
        }
    }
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
            Screen::Added { device_id } => div()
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
            .child(
                div()
                    .debug_selector(|| "pair-state".into())
                    .max_w(px(560.))
                    .child(Prose::new(self.state_line())),
            )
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
