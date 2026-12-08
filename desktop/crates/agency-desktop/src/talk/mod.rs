//! The talk page of the signed-in app: what the node says of talk for the account, and the page that shows it. The
//! frame asks it whether talk is there and how many replies wait, and draws it when the person is on talk.
use crate::inbox::SignInGone;
use desktop_client::{Result, talk::ConversationList};
use desktop_inbox::{AccountKey, SignInScreen};
use desktop_talk::{Access, Talk, total_unread};
use desktop_words::{Words, integer};
use gpui::{EventEmitter, Task, Window, div, prelude::*};
use gpui_component::ActiveTheme;
use std::sync::Arc;

/// One read of the agents the account may talk to; `None` is a node that has no talk.
pub type TalkRead = Arc<dyn Fn() -> Result<Option<ConversationList>> + Send + Sync>;

pub struct TalkView {
    talk: Talk,
    read: TalkRead,
    words: Words,
    task: Option<Task<()>>,
}

impl EventEmitter<SignInGone> for TalkView {}

impl TalkView {
    /// Talk for `account`, with the first read started: its answer decides whether talk is offered at all.
    pub fn new(account: AccountKey, read: TalkRead, words: Words, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            talk: Talk::new(account),
            read,
            words,
            task: None,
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
    /// The page's title and what it is for. The agents and the conversations come with their own screens.
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .debug_selector(|| "talk-page".into())
            .size_full()
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(div().text_xl().child(self.words.talk_title()))
            .child(
                div()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.words.talk_lead()),
            )
    }
}
