//! The talk page of the signed-in app: what the node says of talk for the account, and the page that shows it. The
//! frame asks it whether talk is there and how many replies wait, and draws it when the person is on talk.
#[cfg(feature = "capture-fixtures")]
mod capture;
mod conversation;
mod list;
mod send;
mod status;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod voice_tests;
mod writes;

use crate::inbox::SignInGone;
use desktop_client::{Result, talk::ConversationList};
use desktop_inbox::{AccountKey, SignInScreen};
use desktop_talk::{Access, AgentFilter, Place, Talk, total_unread};
use desktop_words::{Words, integer};
use gpui::{Entity, EventEmitter, Subscription, Task, Window, div, prelude::*};
use gpui_component::{
    ActiveTheme,
    input::{InputEvent, InputState},
};
use std::{collections::HashMap, sync::Arc};

use conversation::Back;
pub use conversation::{ConversationRead, ConversationView};
pub use send::{ComposerView, Drafts, PostMessage, Speech, TalkReady, TalkSigning};
pub use writes::{PostOpener, Writes};

/// One read of the agents the account may talk to; `None` is a node that has no talk.
pub type TalkRead = Arc<dyn Fn() -> Result<Option<ConversationList>> + Send + Sync>;

/// The read of one conversation, for the agent of a place.
pub type ConversationOpener = Arc<dyn Fn(Place) -> ConversationRead + Send + Sync>;

/// An opener whose conversations the node does not answer, for a test that opens none.
#[cfg(test)]
pub(crate) fn no_conversation() -> ConversationOpener {
    Arc::new(|_| Arc::new(|| Err(desktop_client::Error::Transport)))
}

pub struct TalkView {
    talk: Talk,
    read: TalkRead,
    opener: ConversationOpener,
    /// The conversation the person opened, drawn in place of the list until they go back.
    open: Option<(Place, Entity<ConversationView>, [Subscription; 3])>,
    /// The boxes the person wrote in, for each conversation opened: kept while the page lives, so that what was written
    /// and a send under way stay with their conversation.
    composers: HashMap<Place, Entity<ComposerView>>,
    writes: Writes,
    words: Words,
    task: Option<Task<()>>,
    /// What narrows the agents shown, kept while the list is read again.
    filter: AgentFilter,
    search: Entity<InputState>,
    is_choosing: bool,
    _search_changes: Subscription,
}

impl EventEmitter<SignInGone> for TalkView {}
impl EventEmitter<crate::pair::AddThisApp> for TalkView {}
impl EventEmitter<crate::pair::SigningLost> for TalkView {}

impl TalkView {
    #[cfg(test)]
    pub(crate) fn drafts(&self) -> Drafts {
        self.writes.drafts.clone()
    }

    /// Talk for `account`, with the first read started: its answer decides whether talk is offered at all.
    pub fn new(
        account: AccountKey,
        read: TalkRead,
        opener: ConversationOpener,
        words: Words,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(words.talk_search_hint())
                .validate(|text, _| text.chars().count() <= 160)
        });
        let search_changes = cx.subscribe(&search, |this, input, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.filter = AgentFilter {
                    query: input.read(cx).value().to_string(),
                    ..this.filter.clone()
                };
                cx.notify();
            }
        });
        let mut view = Self {
            talk: Talk::new(account),
            read,
            opener,
            open: None,
            composers: HashMap::new(),
            writes: Writes::unavailable(
                Arc::new(|_| Arc::new(|_| Err(desktop_client::Error::Transport))),
                Drafts::default(),
            ),
            words,
            task: None,
            filter: AgentFilter::default(),
            search,
            is_choosing: false,
            _search_changes: search_changes,
        };
        view.refresh(cx);
        view
    }

    /// The page that writes with `writes`: the key that signs and the post that takes a message to the home node.
    pub fn with_writes(mut self, writes: Writes) -> Self {
        self.writes = writes;
        self
    }

    /// Starts a read that supersedes any read under way. The answer is applied to the state as it is then.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let (talk, refresh) = self.talk.begin_refresh();
        self.talk = talk;
        let read = self.read.clone();
        let answer = cx.background_executor().spawn(async move { read() });
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = answer.await;
            this.update(cx, |this, cx| {
                let is_sign_in_gone = result
                    .as_ref()
                    .err()
                    .and_then(|error| SignInScreen::from_read(*error))
                    .is_some();
                this.talk = this.talk.finish_refresh(&refresh, result);
                // A conversation is opened from the list: with no list to show there is none open.
                if !matches!(this.talk.access(), Access::Available(_)) {
                    this.open = None;
                }
                if is_sign_in_gone {
                    cx.emit(SignInGone);
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// Opens the conversation with the agent of `place`, which the list named `label`.
    pub(crate) fn open_conversation(
        &mut self,
        place: Place,
        label: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let composer = self.composer_for(&place, &label, window, cx);
        let read = (self.opener)(place.clone());
        let words = self.words;
        let view =
            cx.new(|cx| ConversationView::new(label, read, words, cx).with_composer(composer, cx));
        let back = cx.subscribe(&view, |this, _, _: &Back, cx| {
            this.stop_listening(cx);
            this.open = None;
            // The list is read again: what was read in the conversation is counted by the node.
            this.refresh(cx);
        });
        let gone = cx.subscribe(&view, |_, _, _: &SignInGone, cx| cx.emit(SignInGone));
        let add = cx.subscribe(&view, |_, _, add: &crate::pair::AddThisApp, cx| {
            cx.emit(add.clone())
        });
        self.open = Some((place, view, [back, gone, add]));
        cx.notify();
    }

    #[cfg(test)]
    pub(crate) fn is_conversation_open(&self) -> bool {
        self.open.is_some()
    }

    /// Stops the reads of the open conversation while the person is on another page; it stays open.
    pub(crate) fn pause_conversation(&mut self, cx: &mut Context<Self>) {
        self.stop_listening(cx);
        if let Some((_, view, _)) = &self.open {
            view.update(cx, |view, _| view.pause());
        }
    }

    /// Reads the open conversation again when the person comes back to talk.
    pub(crate) fn resume_conversation(&mut self, cx: &mut Context<Self>) {
        if let Some((_, view, _)) = &self.open {
            view.update(cx, |view, cx| view.resume(cx));
        }
    }

    /// The conversation open on the page, if one is.
    pub(crate) fn open_place(&self) -> Option<&Place> {
        self.open.as_ref().map(|(place, _, _)| place)
    }

    pub fn access(&self) -> Access<'_> {
        self.talk.access()
    }

    /// The node's count of replies waiting for the account, only when the node gave it whole and it is more than none.
    pub fn unread(&self) -> Option<String> {
        let Access::Available(list) = self.talk.access() else {
            return None;
        };
        let count = usize::try_from(total_unread(list)?).ok()?;
        (count > 0).then(|| integer(count))
    }
}

impl Render for TalkView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = div()
            .debug_selector(|| "talk-page".into())
            .size_full()
            .overflow_hidden()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_sm();
        match self.talk.access() {
            Access::Loading => page.child(self.loading(cx)),
            Access::Unknown(failure) => page.child(self.failed(failure, cx)),
            Access::Available(_) if self.open.is_some() => {
                page.children(self.open.as_ref().map(|(_, view, _)| view.clone()))
            }
            Access::Available(list) => page.child(self.list(list, cx)),
            // The frame does not draw talk for a node that has none.
            Access::None => page,
        }
    }
}
