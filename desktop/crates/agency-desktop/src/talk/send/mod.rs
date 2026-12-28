//! The box under a conversation where the person writes to the agent: it checks the words, asks the key to sign the
//! message once, posts the signed bytes, and says in the app's own words what became of it. The steps are the state
//! machine's (`desktop-talk`'s `Sending`); this draws them and runs the two that wait, the key's answer and the node's,
//! off the window's thread.
#[cfg(feature = "capture-fixtures")]
mod capture;
mod drafts;
mod ended;
mod flow;
mod lines;
mod signing;
#[cfg(test)]
mod stays_tests;
#[cfg(test)]
mod tests;
mod voice;
#[cfg(test)]
pub(super) mod voice_tests;

use agency_proto::Id;
use desktop_client::talk::Entry;
use desktop_components::Prose;
use desktop_decide::{Listing, MessageTarget};
use desktop_talk::{
    CustodyNote, Draft, Failure, MOST_CHARACTERS, Place, Sending, SentMessages, Unposted,
};
use desktop_words::{Words, integer};
pub use drafts::Drafts;
use gpui::{App, Context, Entity, EventEmitter, Subscription, Task, Window, div, prelude::*};
use gpui_component::{
    ActiveTheme, Disableable,
    button::*,
    input::{Input, InputEvent, InputState},
};
use lines::{custody_line, draft_line, failure_line};
pub use signing::{PostMessage, TalkReady, TalkSigning};
pub use voice::Speech;

use crate::inbox::SignInGone;
use crate::pair::{AddThisApp, SigningLost, SignsFor};

/// From this many characters on, the box says how many it holds of the most a message may.
const COUNT_FROM: usize = 3_600;

/// The key that sends with Enter on these machines.
const SEND_KEY: &str = "Ctrl";

/// A message the node took: the conversation is read again to show where it stands.
pub struct Sent;

/// What the box needs from the app: the clock, and the source of a message's id.
#[derive(Clone, Copy)]
pub struct Sources {
    pub millis: fn() -> i64,
    pub random: fn() -> Option<[u8; 16]>,
}

impl Sources {
    /// The system's clock and randomness.
    pub fn system() -> Self {
        Self {
            millis: flow::system_millis,
            random: flow::system_random,
        }
    }
}

pub struct ComposerView {
    place: Place,
    target: Option<MessageTarget>,
    words: Words,
    input: Entity<InputState>,
    signing: TalkSigning,
    post: PostMessage,
    custody: Option<CustodyNote>,
    sending: Sending,
    /// The messages the node took, kept on the page until the conversation read holds their copies.
    sent: SentMessages,
    /// When the message of the send under way was made, in the clock's milliseconds.
    started: i64,
    /// The device whose key the send under way was given to, which may not be the one the box signs with by the time of the
    /// answer; none before the first send.
    signing_device: Option<Id>,
    /// Whether the box's org lists that device, in the node's list read for the key the box signs with now; none before one is read.
    is_signer_listed: Option<bool>,
    /// Whether the reason of a message that cannot be sent again is open.
    is_why_open: bool,
    /// The words of the send under way, as they were when it began: what leaves the field when the node takes it.
    sent_words: String,
    sources: Sources,
    task: Option<Task<()>>,
    drafts: Drafts,
    voice: voice::Voice,
    _changes: Subscription,
}

impl EventEmitter<Sent> for ComposerView {}
impl EventEmitter<SignInGone> for ComposerView {}
impl EventEmitter<AddThisApp> for ComposerView {}
impl EventEmitter<SigningLost> for ComposerView {}

/// What a box is made of: where it writes, how it signs and posts, and what the list said of the team's custody.
pub struct Parts {
    pub place: Place,
    pub label: String,
    pub signing: TalkSigning,
    pub post: PostMessage,
    pub custody: Option<CustodyNote>,
    pub sources: Sources,
    pub drafts: Drafts,
    /// The system's recognizer, for voice input; none where the system has none.
    pub speech: Option<Speech>,
}

impl ComposerView {
    pub fn new(parts: Parts, words: Words, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let target = target_of(&parts.place);
        let placeholder = words.composer_placeholder(&parts.label);
        let kept = parts.drafts.of(&parts.place);
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .multi_line(true)
                .rows(2)
                .placeholder(placeholder)
                .default_value(kept)
        });
        let changes = cx.subscribe_in(
            &input,
            window,
            |this, input, event, window, cx| match event {
                InputEvent::Change => {
                    this.drafts
                        .keep(&this.place, input.read(cx).value().as_ref());
                    cx.notify();
                }
                InputEvent::PressEnter { secondary: true } => this.on_send_key(window, cx),
                _ => {}
            },
        );
        Self {
            place: parts.place,
            target,
            words,
            input,
            signing: parts.signing,
            post: parts.post,
            custody: parts.custody,
            sending: Sending::new(),
            sent: SentMessages::new(),
            started: 0,
            signing_device: None,
            is_signer_listed: None,
            is_why_open: false,
            sent_words: String::new(),
            sources: parts.sources,
            task: None,
            drafts: parts.drafts,
            voice: voice::Voice::new(parts.speech),
            _changes: changes,
        }
    }

    /// What the box signs and posts with from now on. The words in the field stay. With a key, a send that failed for good is
    /// over: what stopped it is mended, and the next press is a new message. What the key of another device was asked to sign is
    /// not waited for. A message the node may have is still sent again as it was signed, where `may_send_again` says so.
    pub(in crate::talk) fn set_signing(
        &mut self,
        signing: TalkSigning,
        post: PostMessage,
        cx: &mut Context<Self>,
    ) {
        if let TalkSigning::Ready(ready) = &signing {
            if self.signing_device.as_ref() != Some(&ready.signer.device) {
                self.stop_asking();
            }
            if !self.sending.can_retry() {
                self.sending = self.sending.write_again().0;
            }
        }
        self.signing = signing;
        self.is_signer_listed = None;
        self.post = post;
        cx.notify();
    }

    /// The node's list, read for the key that the box signs with: whether the box's org lists the key that signed the last send.
    pub(in crate::talk) fn resend_where_listed(
        &mut self,
        listing: &Listing,
        cx: &mut Context<Self>,
    ) {
        self.is_signer_listed = self
            .signing_device
            .as_ref()
            .map(|device| SignsFor::Only(listing.orgs_with(device)).includes(&self.place.org));
        cx.notify();
    }

    /// The words in the field now.
    pub(in crate::talk) fn text(&self, cx: &App) -> String {
        self.input.read(cx).value().to_string()
    }

    /// The messages the node took whose copies the conversation has not been read with yet.
    pub(in crate::talk) fn sent(&self) -> &SentMessages {
        &self.sent
    }

    /// The conversation was read: the messages it holds are the node's now, and are no longer drawn from here.
    pub(in crate::talk) fn settle(&mut self, entries: &[Entry], cx: &mut Context<Self>) {
        let awaiting = self.sent.awaiting(entries);
        if awaiting != self.sent {
            self.sent = awaiting;
            cx.notify();
        }
    }

    /// What the box signs with now.
    #[cfg(test)]
    pub(crate) fn signing(&self) -> &TalkSigning {
        &self.signing
    }

    /// Whether the box's org lists the key that signed the last send, as far as a list was read.
    #[cfg(test)]
    pub(crate) fn is_signer_listed(&self) -> Option<bool> {
        self.is_signer_listed
    }

    /// Whether the box says why its last send did not go.
    #[cfg(test)]
    pub(crate) fn has_failure(&self) -> bool {
        self.sending.failure().is_some()
    }

    #[cfg(test)]
    pub(in crate::talk) fn write(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = text.to_owned();
        self.input
            .update(cx, |input, cx| input.set_value(text, window, cx));
    }
}

/// Where a message to `place` goes, or nothing for a place the protocol does not take.
fn target_of(place: &Place) -> Option<MessageTarget> {
    Some(MessageTarget {
        org: Id::parse(&place.org).ok()?,
        team: Id::parse(&place.team).ok()?,
        talk_with: place.talk_with.as_str().to_owned(),
    })
}

impl Render for ComposerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let words = self.words;
        let text = self.text(cx);
        let refusal = Draft::check(&text).err();
        let muted = cx.theme().muted_foreground;
        let used = text.chars().count();
        div()
            .debug_selector(|| "composer".into())
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .border_t_1()
            .border_color(cx.theme().border)
            .children(self.custody.as_ref().map(|note| {
                div()
                    .debug_selector(|| "composer-custody".into())
                    .text_color(muted)
                    .child(Prose::new(custody_line(words, note)))
            }))
            .child(Input::new(&self.input).disabled(self.holds_signed_message()))
            .children(self.voice_parts(cx))
            .children(
                refusal
                    .and_then(|refusal| draft_line(words, refusal))
                    .map(|line| {
                        div()
                            .debug_selector(|| "composer-problem".into())
                            .text_color(crate::colors::attention_text(cx.theme()))
                            .child(Prose::new(line))
                    }),
            )
            .when(used >= COUNT_FROM, |el| {
                el.child(
                    div()
                        .debug_selector(|| "composer-count".into())
                        .text_color(muted)
                        .child(Prose::new(
                            words.composer_count(&integer(used), &integer(MOST_CHARACTERS)),
                        )),
                )
            })
            .children(if self.is_ended() {
                Some(self.ended_note(cx))
            } else {
                self.failure_note(window)
            })
            .child(self.buttons(refusal.is_none(), cx))
    }
}

impl ComposerView {
    fn failure_note(&self, _: &Window) -> Option<gpui::Div> {
        let failure = self.sending.failure()?;
        Some(
            div()
                .debug_selector(|| "composer-failure".into())
                .child(Prose::new(failure_line(
                    self.words,
                    failure,
                    &self.place.org,
                ))),
        )
    }

    /// What can be pressed now: nothing while the key or the node is asked; to write again alone where the message cannot be sent
    /// again as it was signed; to send again or to write again after another failure, and to open the page for this app where the org does not list it; to send otherwise, when there is a key to sign with and words that can be sent.
    fn buttons(&self, can_send: bool, cx: &mut Context<Self>) -> gpui::Div {
        let words = self.words;
        let row = div().flex().gap_2();
        let TalkSigning::Ready(_) = &self.signing else {
            if let TalkSigning::NotAdded = &self.signing {
                return row
                    .flex_col()
                    .items_start()
                    .gap_2()
                    .child(
                        div()
                            .debug_selector(|| "composer-not-added".into())
                            .text_color(cx.theme().muted_foreground)
                            .child(Prose::new(words.pairing_entry_talk())),
                    )
                    .child(self.add_button(cx));
            }
            return row.child(
                div()
                    .debug_selector(|| "composer-no-key".into())
                    .text_color(cx.theme().muted_foreground)
                    .child(Prose::new(words.composer_no_key())),
            );
        };
        if self.is_ended() {
            return row.child(self.write_again_button(cx).primary());
        }
        if self.sending.can_retry() {
            return row
                .child(
                    Button::new("composer-send-again")
                        .debug_selector(|| "composer-send-again".into())
                        .primary()
                        .label(words.composer_send_again())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.press_send_again(window, cx)),
                        ),
                )
                .child(self.write_again_button(cx));
        }
        if let Some(failure) = self.sending.failure() {
            let offers_page = *failure == Failure::Unposted(Unposted::DeviceNotAccepted);
            return row
                .when(offers_page, |el| el.child(self.add_button(cx)))
                .child(self.write_again_button(cx));
        }
        let is_busy = self.sending.is_signing() || self.sending.is_posting();
        let label = if self.sending.is_signing() {
            words.composer_signing().to_owned()
        } else {
            words.composer_send_with(SEND_KEY)
        };
        row.child(
            Button::new("composer-send")
                .debug_selector(|| "composer-send".into())
                .primary()
                .label(label)
                .disabled(!can_send || is_busy)
                .on_click(cx.listener(|this, _, window, cx| this.press_send(window, cx))),
        )
    }

    /// Opens the page where this app asks to be added, for the org of the conversation.
    fn add_button(&self, cx: &mut Context<Self>) -> Button {
        let refused_by = self.target.as_ref().map(|target| target.org.clone());
        Button::new("composer-add")
            .debug_selector(|| "composer-add".into())
            .primary()
            .label(self.words.pairing_ask())
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(AddThisApp {
                    refused_by: refused_by.clone(),
                });
            }))
    }

    fn write_again_button(&self, cx: &mut Context<Self>) -> Button {
        Button::new("composer-write-again")
            .debug_selector(|| "composer-write-again".into())
            .label(self.words.composer_write_again())
            .on_click(cx.listener(|this, _, _, cx| this.write_again(cx)))
    }
}
