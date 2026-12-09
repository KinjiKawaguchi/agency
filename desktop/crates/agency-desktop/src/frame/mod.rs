//! The signed-in app's frame: the page the person is on, and the rail that leads between the inbox and talk. Talk is
//! in the rail only once the node has said it has talk for the account, so the rail never promises a page that is not
//! there; a node without talk, or one not yet heard from, shows the inbox alone.
use crate::{
    inbox::{InboxView, WIDE_VIEWPORT},
    talk::TalkView,
};
use desktop_talk::{Page, pages};
use desktop_words::Words;
use gpui::{App, Div, Entity, Subscription, Window, div, prelude::*, px};
use gpui_component::{ActiveTheme, Selectable, button::*};

#[cfg(test)]
mod tests;

const RAIL_WIDTH: f32 = 128.;

pub struct FrameView {
    page: Page,
    inbox: Entity<InboxView>,
    talk: Entity<TalkView>,
    words: Words,
    _talk_changes: Subscription,
}

impl FrameView {
    #[cfg(test)]
    pub(crate) fn talk(&self) -> &Entity<TalkView> {
        &self.talk
    }

    pub fn new(
        inbox: Entity<InboxView>,
        talk: Entity<TalkView>,
        words: Words,
        cx: &mut Context<Self>,
    ) -> Self {
        let talk_changes = cx.observe(&talk, |_, _, cx| cx.notify());
        Self {
            page: Page::Inbox,
            inbox,
            talk,
            words,
            _talk_changes: talk_changes,
        }
    }

    fn entries(&self, cx: &App) -> Vec<Page> {
        pages(&self.talk.read(cx).access())
    }

    /// The page the person is on, when the rail still leads there: a page that is not in the rail (talk, once the node
    /// no longer has it) gives way to the inbox.
    pub(super) fn shown_page(&self, cx: &App) -> Page {
        if self.entries(cx).contains(&self.page) {
            self.page
        } else {
            Page::Inbox
        }
    }

    fn go_to(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.shown_page(cx) == page {
            return;
        }
        // An open conversation is not read while the person is on another page: the page they are on is the one drawn.
        self.talk.update(cx, |talk, cx| talk.pause_conversation(cx));
        self.page = page;
        if page == Page::Talk {
            self.talk.update(cx, |talk, cx| {
                talk.refresh(cx);
                talk.resume_conversation(cx);
            });
        }
        cx.notify();
    }

    fn label(&self, page: Page) -> &'static str {
        match page {
            Page::Inbox => self.words.nav_inbox(),
            Page::Talk => self.words.nav_talk(),
        }
    }

    fn entry(&self, page: Page, current: Page, is_wide: bool, cx: &mut Context<Self>) -> Div {
        let (id, selector, unread_selector) = match page {
            Page::Inbox => ("rail-inbox", "rail-inbox", "rail-inbox-unread"),
            Page::Talk => ("rail-talk", "rail-talk", "rail-talk-unread"),
        };
        let badge = (page == Page::Talk)
            .then(|| self.talk.read(cx).unread())
            .flatten();
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap_1()
            // Below the wide width the entries share the bar; beside the page each is as wide as the rail.
            .when(!is_wide, |entry| entry.flex_1())
            .child(
                Button::new(id)
                    .debug_selector(move || selector.into())
                    .flex_1()
                    .ghost()
                    .label(self.label(page))
                    .selected(page == current)
                    .on_click(cx.listener(move |this, _, _, cx| this.go_to(page, cx))),
            )
            .when_some(badge, |entry, count| {
                entry.child(
                    div()
                        .debug_selector(move || unread_selector.into())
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
            .children(
                entries
                    .iter()
                    .map(|page| self.entry(*page, current, is_wide, cx)),
            )
    }
}

impl Render for FrameView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entries = self.entries(cx);
        let current = self.shown_page(cx);
        let is_wide = window.viewport_size().width >= WIDE_VIEWPORT;
        let page = match current {
            Page::Inbox => div().size_full().child(self.inbox.clone()),
            Page::Talk => div().size_full().child(self.talk.clone()),
        };
        let content = div().flex_1().min_w_0().min_h_0().child(page);
        let rail = (entries.len() > 1).then(|| self.rail(&entries, current, is_wide, cx));
        let frame = div().size_full().flex();
        if is_wide {
            frame.flex_row().children(rail).child(content)
        } else {
            frame.flex_col().child(content).children(rail)
        }
    }
}
