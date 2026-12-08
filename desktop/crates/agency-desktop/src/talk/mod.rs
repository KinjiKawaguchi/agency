//! The talk page of the signed-in app: what the node says of talk for the account, and the page that shows it. The
//! frame asks it whether talk is there and how many replies wait, and draws it when the person is on talk.
mod list;
mod status;
#[cfg(test)]
mod tests;

use crate::inbox::SignInGone;
use desktop_client::{Result, talk::ConversationList};
use desktop_inbox::{AccountKey, SignInScreen};
use desktop_talk::{Access, AgentFilter, Talk, total_unread};
use desktop_words::{Words, integer};
use gpui::{Entity, EventEmitter, Subscription, Task, Window, div, prelude::*};
use gpui_component::{
    ActiveTheme,
    input::{InputEvent, InputState},
};
use std::sync::Arc;

/// One read of the agents the account may talk to; `None` is a node that has no talk.
pub type TalkRead = Arc<dyn Fn() -> Result<Option<ConversationList>> + Send + Sync>;

pub struct TalkView {
    talk: Talk,
    read: TalkRead,
    words: Words,
    task: Option<Task<()>>,
    /// What narrows the agents shown, kept while the list is read again.
    filter: AgentFilter,
    search: Entity<InputState>,
    is_choosing: bool,
    _search_changes: Subscription,
}

impl EventEmitter<SignInGone> for TalkView {}

impl TalkView {
    /// Talk for `account`, with the first read started: its answer decides whether talk is offered at all.
    pub fn new(
        account: AccountKey,
        read: TalkRead,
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
                if is_sign_in_gone {
                    cx.emit(SignInGone);
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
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
            Access::Available(list) => page.child(self.list(list, cx)),
            // The frame does not draw talk for a node that has none.
            Access::None => page,
        }
    }
}
