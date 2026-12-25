//! One conversation with an agent, to read: the account's messages and where each stands, and the agent's replies,
//! oldest first. It reads itself again while it is open, soon while a reply is awaited.
mod entries;
#[cfg(test)]
mod tests;

use super::send::{ComposerView, Sent};
use super::status::failure_line;
use crate::inbox::SignInGone;
use crate::pair::AddThisApp;
use desktop_client::{Error, Result, talk::Conversation};
use desktop_components::{Prose, ReadMessage, skeleton_bar};
use desktop_inbox::{Failure, SignInScreen};
use desktop_talk::{read_interval, shown};
use desktop_words::Words;
use gpui::{
    Div, Entity, EventEmitter, ScrollHandle, Subscription, Task, Window, div, prelude::*, px,
};
use gpui_component::{ActiveTheme, button::*};
use std::{cell::Cell, sync::Arc};

/// One read of the conversation; `None` is a node that has no talk.
pub type ConversationRead = Arc<dyn Fn() -> Result<Option<Conversation>> + Send + Sync>;

/// The person asked to go back to the list.
pub struct Back;

/// What the page knows of the conversation: nothing yet, what was read, that there is none, or that the node refused
/// the account the read (nothing of an earlier read is kept then).
enum Known {
    Nothing,
    Missing,
    Refused,
    Read(Conversation),
}

pub struct ConversationView {
    /// What the list called the agent and its team, for the head until the conversation has been read.
    label: String,
    read: ConversationRead,
    words: Words,
    known: Known,
    /// The last read failed: what was read stays on the page, and says so.
    failure: Option<Failure>,
    is_all_shown: bool,
    /// The node refused the read or the sign-in is gone: asking again would only be refused again, so the reads stop
    /// until the person asks for one.
    has_stopped: bool,
    scroll: ScrollHandle,
    /// Where the person writes to the agent, under the thread.
    composer: Option<Entity<ComposerView>>,
    _composer_events: Vec<Subscription>,
    /// How many entries the thread had when it was last drawn: more at the bottom takes the person there.
    drawn_entries: Cell<usize>,
    task: Option<Task<()>>,
}

impl EventEmitter<Back> for ConversationView {}
impl EventEmitter<SignInGone> for ConversationView {}
impl EventEmitter<AddThisApp> for ConversationView {}

impl ConversationView {
    /// The conversation with `label`, with its first read started.
    pub fn new(
        label: String,
        read: ConversationRead,
        words: Words,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self {
            label,
            read,
            words,
            known: Known::Nothing,
            failure: None,
            is_all_shown: false,
            has_stopped: false,
            scroll: ScrollHandle::new(),
            composer: None,
            _composer_events: Vec::new(),
            drawn_entries: Cell::new(0),
            task: None,
        };
        view.start_reading(cx);
        view
    }

    /// The page with the box under the thread where the person writes to the agent: a message the node took is read
    /// again at once, and a sign-in that is gone is the app's to mend.
    pub fn with_composer(mut self, composer: Entity<ComposerView>, cx: &mut Context<Self>) -> Self {
        self._composer_events = vec![
            cx.subscribe(&composer, |this, _, _: &Sent, cx| this.start_reading(cx)),
            cx.subscribe(&composer, |_, _, _: &SignInGone, cx| cx.emit(SignInGone)),
            cx.subscribe(&composer, |_, _, add: &AddThisApp, cx| cx.emit(add.clone())),
        ];
        self.composer = Some(composer);
        self
    }

    /// Reads now, and again after each answer, as soon as `read_interval` says. A read that is started again drops the
    /// one under way and its wait.
    fn start_reading(&mut self, cx: &mut Context<Self>) {
        let read = self.read.clone();
        self.task = Some(cx.spawn(async move |this, cx| {
            loop {
                let answer = {
                    let read = read.clone();
                    cx.background_executor().spawn(async move { read() }).await
                };
                let Ok(wait) = this.update(cx, |this, cx| {
                    this.apply(answer, cx);
                    this.next_read()
                }) else {
                    return;
                };
                let Some(wait) = wait else {
                    return;
                };
                cx.background_executor().timer(wait).await;
            }
        }));
        cx.notify();
    }

    /// How long to wait for the next read; none once the reads have stopped.
    fn next_read(&self) -> Option<std::time::Duration> {
        if self.has_stopped {
            return None;
        }
        Some(read_interval(match &self.known {
            Known::Read(conversation) => Some(conversation.is_awaiting_reply),
            Known::Nothing | Known::Missing | Known::Refused => None,
        }))
    }

    fn apply(&mut self, answer: Result<Option<Conversation>>, cx: &mut Context<Self>) {
        match answer {
            Ok(Some(conversation)) => {
                if let Some(composer) = &self.composer {
                    composer.update(cx, |composer, cx| {
                        composer.settle(&conversation.entries, cx);
                    });
                }
                self.known = Known::Read(conversation);
                self.failure = None;
                self.has_stopped = false;
            }
            // A node that stops listing talk, or has no such conversation, has none to show; it may have one later.
            Ok(None) | Err(Error::Rejected(404)) => {
                self.known = Known::Missing;
                self.failure = None;
                self.has_stopped = false;
            }
            Err(error) => self.apply_failure(error, cx),
        }
        cx.notify();
    }
}

impl ConversationView {
    /// A refusal ends the reads and takes what was read off the page; a sign-in that is gone ends them and tells the
    /// app; any other failure (the node did not answer, or answered with a server error) keeps what was read and is
    /// read again.
    fn apply_failure(&mut self, error: Error, cx: &mut Context<Self>) {
        let is_sign_in_gone = SignInScreen::from_read(error).is_some();
        if is_sign_in_gone {
            cx.emit(SignInGone);
        }
        let is_refused = matches!(error, Error::NotAdmitted | Error::Rejected(400..=499));
        if is_refused {
            self.known = Known::Refused;
        }
        self.has_stopped = is_sign_in_gone || is_refused;
        self.failure = Some(Failure::from(error));
    }

    /// Stops reading while the page is not the one the person is on; the conversation stays as it is.
    pub fn pause(&mut self) {
        self.task = None;
    }

    /// Reads again after a pause, unless the reads had ended.
    pub fn resume(&mut self, cx: &mut Context<Self>) {
        if !self.has_stopped {
            self.start_reading(cx);
        }
    }
}

impl Render for ConversationView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.known {
            Known::Nothing | Known::Refused => match self.failure {
                Some(failure) => self.failed(failure, cx),
                None => self.loading(cx),
            },
            Known::Missing => self.notice("conversation-missing", self.words.talk_not_found()),
            Known::Read(conversation) => self.thread(conversation, cx),
        };
        div()
            .debug_selector(|| "conversation-page".into())
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_sm()
            .child(self.head(cx))
            .child(body)
    }
}

impl ConversationView {
    fn head(&self, cx: &mut Context<Self>) -> Div {
        let label = match &self.known {
            Known::Read(conversation) => conversation.label.clone(),
            Known::Nothing | Known::Missing | Known::Refused => self.label.clone(),
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .p_3()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("conversation-back")
                    .debug_selector(|| "conversation-back".into())
                    .ghost()
                    .label(self.words.talk_back())
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Back))),
            )
            .child(Prose::new(self.words.talk_conversation_with(&label)))
    }

    fn notice(&self, selector: &'static str, text: &'static str) -> Div {
        div()
            .debug_selector(move || selector.into())
            .p_3()
            .child(Prose::new(text))
    }

    fn loading(&self, cx: &Context<Self>) -> Div {
        let bar = |width: f32| skeleton_bar(px(width), cx.theme().muted_foreground.opacity(0.3));
        div()
            .debug_selector(|| "conversation-loading".into())
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .child(bar(140.))
            .child(bar(260.))
            .child(bar(200.))
    }

    fn failed(&self, failure: Failure, cx: &mut Context<Self>) -> Div {
        div().debug_selector(|| "conversation-failed".into()).child(
            ReadMessage::new(Prose::new(failure_line(self.words, failure))).action(
                Button::new("conversation-read-again")
                    .debug_selector(|| "conversation-read-again".into())
                    .label(self.words.talk_read_again())
                    .on_click(cx.listener(|this, _, _, cx| this.start_reading(cx))),
            ),
        )
    }

    /// The thread, with the notes above it and what it waits for below.
    fn thread(&self, conversation: &Conversation, cx: &Context<Self>) -> Div {
        let words = self.words;
        let shown = shown(&conversation.entries, self.is_all_shown);
        let sent = self.sent_messages(conversation, cx);
        let total = conversation.entries.len() + sent.as_slice().len();
        // What comes at the bottom takes the person there: the first time the thread is drawn and each entry that
        // arrives after. A message that was sent counts at once, and its copy from the node in its place counts the same.
        if total != self.drawn_entries.get() && conversation.read_at.is_some() {
            self.drawn_entries.set(total);
            self.scroll.scroll_to_bottom();
        }
        div()
            .flex_1()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                div()
                    .id("conversation-scroll")
                    .debug_selector(|| "conversation-scroll".into())
                    .flex_1()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .children(self.notes(conversation, cx))
                    .child(self.body(conversation, shown.hidden, shown.entries, &sent, cx)),
            )
            .when(conversation.is_awaiting_reply, |page| {
                page.child(
                    div()
                        .debug_selector(|| "conversation-waiting".into())
                        .p_3()
                        .text_color(cx.theme().muted_foreground)
                        .child(Prose::new(words.talk_waiting_for(&conversation.label))),
                )
            })
            .children(self.composer.clone())
    }
}
