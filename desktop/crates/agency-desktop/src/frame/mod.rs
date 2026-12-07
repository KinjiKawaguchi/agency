//! The signed-in app's frame: the page the person is on, and the rail that leads between the inbox and talk. Talk is
//! in the rail only once the node has said it has talk for the account, so the rail never promises a page that is not
//! there; a node without talk, or one not yet heard from, shows the inbox alone, as before.
use crate::inbox::{InboxView, WIDE_VIEWPORT};
use desktop_client::{Result, talk::ConversationList};
use desktop_inbox::AccountKey;
use desktop_talk::{Page, Talk, pages, total_unread};
use desktop_words::{Words, integer};
use gpui::{AnyElement, Div, Entity, Task, Window, div, prelude::*, px};
use gpui_component::{ActiveTheme, Selectable, button::*};
use std::sync::Arc;

#[cfg(test)]
mod tests;

/// One read of the agents the account may talk to; `None` is a node that has no talk.
pub type TalkRead = Arc<dyn Fn() -> Result<Option<ConversationList>> + Send + Sync>;

const RAIL_WIDTH: f32 = 96.;

pub struct FrameView {
    page: Page,
    inbox: Entity<InboxView>,
    talk: Talk,
    read_talk: TalkRead,
    words: Words,
    task: Option<Task<()>>,
}

impl FrameView {
    /// The frame of `account`'s inbox, with the talk read started: the answer decides whether the rail has talk.
    pub fn new(
        account: AccountKey,
        inbox: Entity<InboxView>,
        read_talk: TalkRead,
        words: Words,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut frame = Self {
            page: Page::Inbox,
            inbox,
            talk: Talk::new(account),
            read_talk,
            words,
            task: None,
        };
        frame.refresh_talk(cx);
        frame
    }

    /// Starts a read that supersedes any read under way. The answer is applied to the state as it is then.
    fn refresh_talk(&mut self, cx: &mut Context<Self>) {
        let (talk, refresh) = self.talk.begin_refresh();
        self.talk = talk;
        let read = self.read_talk.clone();
        let answer = cx.background_executor().spawn(async move { read() });
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = answer.await;
            this.update(cx, |this, cx| {
                this.talk = this.talk.finish_refresh(&refresh, result);
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// The page the person is on, when the rail still leads there: a page that is not in the rail (talk, once the node
    /// no longer has it) gives way to the inbox.
    pub(super) fn shown_page(&self) -> Page {
        if pages(&self.talk.access()).contains(&self.page) {
            self.page
        } else {
            Page::Inbox
        }
    }

    fn go_to(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.shown_page() == page {
            return;
        }
        self.page = page;
        if page == Page::Talk {
            self.refresh_talk(cx);
        }
        cx.notify();
    }

    fn label(&self, page: Page) -> &'static str {
        match page {
            Page::Inbox => self.words.nav_inbox(),
            Page::Talk => self.words.nav_talk(),
        }
    }

    /// The node's count of messages waiting for the account, only when the node gave it whole and it is more than none.
    fn unread(&self) -> Option<String> {
        let desktop_talk::Access::Available(list) = self.talk.access() else {
            return None;
        };
        let count = usize::try_from(total_unread(list)?).ok()?;
        (count > 0).then(|| integer(count))
    }

    fn entry(&self, page: Page, current: Page, cx: &mut Context<Self>) -> Div {
        let (id, selector) = match page {
            Page::Inbox => ("rail-inbox", "rail-inbox"),
            Page::Talk => ("rail-talk", "rail-talk"),
        };
        let badge = (page == Page::Talk).then(|| self.unread()).flatten();
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap_1()
            .child(
                Button::new(id)
                    .debug_selector(move || selector.into())
                    .ghost()
                    .label(self.label(page))
                    .selected(page == current)
                    .on_click(cx.listener(move |this, _, _, cx| this.go_to(page, cx))),
            )
            .when_some(badge, |entry, count| {
                entry.child(
                    div()
                        .debug_selector(|| "rail-talk-unread".into())
                        .px_1()
                        .rounded_full()
                        .bg(cx.theme().primary)
                        .text_color(cx.theme().primary_foreground)
                        .text_xs()
                        .child(count),
                )
            })
    }

    fn rail(&self, entries: &[Page], current: Page, is_wide: bool, cx: &mut Context<Self>) -> Div {
        div()
            .debug_selector(|| "rail".into())
            .flex()
            .flex_none()
            .gap_1()
            .p_2()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .when(is_wide, |rail| {
                rail.flex_col().w(px(RAIL_WIDTH)).h_full().border_r_1()
            })
            .when(!is_wide, |rail| {
                rail.flex_row().justify_around().w_full().border_t_1()
            })
            .children(entries.iter().map(|page| self.entry(*page, current, cx)))
    }

    /// What talk shows: the page's title and what it is for. The agents and the conversations come with their own
    /// screens.
    fn talk_page(&self, cx: &mut Context<Self>) -> AnyElement {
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
            .into_any_element()
    }
}

impl Render for FrameView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entries = pages(&self.talk.access());
        let current = self.shown_page();
        let is_wide = window.viewport_size().width >= WIDE_VIEWPORT;
        let content = match current {
            Page::Inbox => div()
                .size_full()
                .child(self.inbox.clone())
                .into_any_element(),
            Page::Talk => self.talk_page(cx),
        };
        let content = div().flex_1().min_w_0().min_h_0().child(content);
        let rail = (entries.len() > 1).then(|| self.rail(&entries, current, is_wide, cx));
        let frame = div().size_full().flex();
        if is_wide {
            frame.flex_row().children(rail).child(content)
        } else {
            frame.flex_col().child(content).children(rail)
        }
    }
}
