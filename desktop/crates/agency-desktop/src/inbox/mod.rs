//! The production inbox list. The view holds the app-owned state, the words and the retained search input;
//! the read runs on the background executor and is applied to the current state, never to a captured one.
mod body;
mod element_ids;
mod filters;
mod item;
#[cfg(test)]
mod item_tests;
mod rows;
#[cfg(test)]
mod tests;
mod titles;

use desktop_client::{
    ClientIdentity, DevelopmentTransport, ReadClient, Result, inbox::InboxSnapshot,
};
use desktop_inbox::{AccountKey, Inbox, ItemKey, List};
use desktop_words::Words;
use gpui::{
    Div, Entity, FocusHandle, FontWeight, ScrollHandle, Subscription, Task, Window, div, point,
    prelude::*, px,
};
use gpui_component::{
    ActiveTheme, Sizable,
    button::*,
    input::{InputEvent, InputState},
};
use std::sync::Arc;

/// One read of the selected account's inbox. Each call is a new read; the view never repeats it by itself.
pub type Read = Arc<dyn Fn() -> Result<InboxSnapshot> + Send + Sync>;

/// What the open item shows besides the item: each opening starts it again.
#[derive(Clone, Copy, Default)]
struct Opened {
    /// Below the wide layout, whether the item is shown in the list's place.
    is_shown: bool,
    is_unfolded: bool,
    is_document_open: bool,
    is_copied: bool,
}

fn system_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

pub struct InboxView {
    inbox: Inbox,
    words: Words,
    read: Read,
    task: Option<Task<()>>,
    search: Entity<InputState>,
    filters_open: bool,
    opened: Opened,
    /// The open item's title, focused when it opens.
    title_focus: FocusHandle,
    /// The row the open item came from, focused again when the owner goes back to the list.
    row_focus: FocusHandle,
    item_scroll: ScrollHandle,
    /// Milliseconds since the Unix epoch, for how long ago a post came.
    clock: fn() -> i64,
    _subscriptions: Vec<Subscription>,
}

impl InboxView {
    pub fn new(
        account: AccountKey,
        read: Read,
        words: Words,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(words.search())
                .validate(|text, _| text.chars().count() <= 160)
        });
        let subscription = cx.subscribe(&search, |this, input, event, cx| {
            if matches!(event, InputEvent::Change) {
                let query = input.read(cx).value();
                this.inbox = this
                    .inbox
                    .with_filters(this.inbox.filters().with_query(&query));
                cx.notify();
            }
        });
        Self {
            inbox: Inbox::new(account),
            words,
            read,
            task: None,
            search,
            filters_open: false,
            opened: Opened::default(),
            title_focus: cx.focus_handle(),
            row_focus: cx.focus_handle(),
            item_scroll: ScrollHandle::new(),
            clock: system_millis,
            _subscriptions: vec![subscription],
        }
    }

    /// Opens an item: it is marked seen, shown from its top, and its title takes the focus.
    fn open_item(&mut self, key: &ItemKey, window: &mut Window, cx: &mut Context<Self>) {
        self.inbox = self.inbox.open(key);
        self.opened = Opened {
            is_shown: true,
            ..Opened::default()
        };
        self.item_scroll.set_offset(point(px(0.), px(0.)));
        window.focus(&self.title_focus);
        cx.notify();
    }

    /// Goes back to the list from an item shown in its place, to the row the item came from.
    fn close_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.opened.is_shown = false;
        window.focus(&self.row_focus);
        cx.notify();
    }

    /// The development node's inbox, read with the executable's own identity. The account stands in for sign-in.
    pub fn development(
        account: AccountKey,
        address: String,
        words: Words,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let read: Read = Arc::new(move || {
            let identity = ClientIdentity::current(env!("CARGO_PKG_VERSION"), None)?;
            ReadClient::new(DevelopmentTransport::new(&address)?, identity).inbox()
        });
        let mut view = Self::new(account, read, words, window, cx);
        view.refresh(cx);
        view
    }

    /// Starts a read that supersedes any read under way. The answer is applied to the state as it is then.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let (inbox, refresh) = self.inbox.begin_refresh();
        self.inbox = inbox;
        let read = self.read.clone();
        let answer = cx.background_executor().spawn(async move { read() });
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = answer.await;
            this.update(cx, |this, cx| {
                let words = this.words;
                this.inbox = this
                    .inbox
                    .finish_refresh(&refresh, result, |change| titles::root_title(words, change));
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn clear_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.inbox = self.inbox.clear_filters();
        self.search
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    fn heading(&self, cx: &mut Context<Self>) -> Div {
        let (summary, can_reread) = match self.inbox.list() {
            List::Read {
                summary,
                failure: None,
                rereading: false,
                ..
            } => (summary, true),
            List::Read { summary, .. } => (summary, false),
            List::Loading | List::Unreadable(_) => (None, false),
        };
        let summary = summary.map(|summary| {
            self.words
                .summary(&summary.requests.to_string(), &summary.waiting.to_string())
        });
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.words.title()),
                    )
                    // A failed read offers its own "Read again"; a read under way has nothing to offer.
                    .when(can_reread, |el| {
                        el.child(
                            Button::new("inbox-reread")
                                .debug_selector(|| "inbox-reread".into())
                                .ghost()
                                .small()
                                .label(self.words.retry())
                                .on_click(cx.listener(|this, _, _, cx| this.refresh(cx))),
                        )
                    }),
            )
            .when_some(summary, |el, summary| {
                el.child(
                    div()
                        .debug_selector(|| "inbox-summary".into())
                        .text_color(cx.theme().muted_foreground)
                        .whitespace_normal()
                        .child(summary),
                )
            })
    }
}

impl InboxView {
    /// The list: its heading, the band of conditions, and the groups, which scroll by themselves.
    fn list_pane(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .h_full()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(self.heading(cx))
                    .child(self.filter_bar(cx)),
            )
            .child(
                div()
                    .id("inbox-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(self.body(cx)),
            )
    }
}

impl Render for InboxView {
    /// From the web's wide width the list and the open item are side by side; below it the open item takes the
    /// list's place, with the way back.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_wide = window.viewport_size().width >= item::WIDE;
        let shows_item = !is_wide && self.opened.is_shown && self.inbox.selected().is_some();
        let page = div()
            .id("inbox")
            .size_full()
            .flex()
            .justify_center()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_sm();
        if is_wide {
            page.child(
                div()
                    .flex()
                    .h_full()
                    .w_full()
                    .max_w(px(1200.))
                    .child(
                        self.list_pane(cx)
                            .w(px(340.))
                            .flex_none()
                            .border_r_1()
                            .border_color(cx.theme().border),
                    )
                    .child(
                        div()
                            .debug_selector(|| "inbox-item-pane".into())
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(self.item_pane(false, cx)),
                    ),
            )
        } else if shows_item {
            page.child(
                div()
                    .debug_selector(|| "inbox-item-pane".into())
                    .h_full()
                    .w_full()
                    .max_w(px(720.))
                    .child(self.item_pane(true, cx)),
            )
        } else {
            page.child(self.list_pane(cx).w_full().max_w(px(720.)))
        }
    }
}
