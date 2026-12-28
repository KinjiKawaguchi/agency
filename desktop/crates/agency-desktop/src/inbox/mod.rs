//! The production inbox list. The view holds the app-owned state, the words and the retained search input;
//! the read runs on the background executor and is applied to the current state, never to a captured one.
mod body;
#[cfg(test)]
mod column_tests;
pub(crate) mod confirm;
#[cfg(test)]
mod confirm_tests;
mod decide;
pub(crate) use decide::bind_keys;
pub(crate) use item::WIDE as WIDE_VIEWPORT;
#[cfg(test)]
pub(crate) mod decide_tests;
mod element_ids;
mod ended;
#[cfg(test)]
mod ended_tests;
mod explanation;
#[cfg(test)]
mod explanation_tests;
mod filters;
mod item;
#[cfg(test)]
mod item_tests;
#[cfg(test)]
mod key_tests;
mod linked_text;
#[cfg(test)]
mod orgs_tests;
#[cfg(test)]
mod restart_tests;
mod rows;
mod settings;
#[cfg(test)]
mod settings_tests;
mod sheet;
#[cfg(test)]
mod sheet_tests;
#[cfg(test)]
mod tests;
mod titles;

use crate::pair::SignsFor;
use crate::preferences::{self, Preferences};
use agency_proto::EnvelopeId;
use confirm::Signing;
use decide::KEY_CONTEXT;
use desktop_client::{
    ClientIdentity, DevelopmentTransport, ReadClient, Result, inbox::InboxSnapshot,
};
use desktop_decide::{Confirmation, KeptStore, Listing, NoKeptStore};
use desktop_inbox::{
    AccountKey, Decisions, Detail, Inbox, ItemKey, List, SignInScreen, Step, unsettled,
};
use desktop_keybook::FileKeptStore;
use desktop_words::Words;
use gpui::{
    Div, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, KeyDownEvent, ScrollHandle,
    Subscription, Task, Window, div, point, prelude::*, px,
};
use gpui_component::{
    ActiveTheme, Sizable,
    button::*,
    input::{InputEvent, InputState},
};
use sheet::Sheet;
use std::path::PathBuf;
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
    /// Whether the reason of a decision that cannot be sent again is open.
    is_why_open: bool,
}

fn system_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

/// A read found the kept sign-in gone (the node sent it back to sign in, or answered for another account): the
/// app shows the sign-in screen again.
pub struct SignInGone;

impl EventEmitter<SignInGone> for InboxView {}
impl EventEmitter<crate::pair::AddThisApp> for InboxView {}
impl EventEmitter<crate::pair::SigningLost> for InboxView {}

pub struct InboxView {
    inbox: Inbox,
    /// The box of each request the person has opened, kept while the inbox is read again.
    decisions: Decisions,
    signing: Signing,
    /// The orgs that `signing` signs for.
    signs_for: SignsFor,
    /// The node's list that said the key of `signing` is added: a kept decision that another key signed goes again only to an
    /// org that lists that key there. It lists nothing where no list was read.
    listed: Listing,
    /// Where the signed envelopes with no final answer are kept between runs.
    kept_store: Arc<dyn KeptStore>,
    /// The kept envelopes the person gave up: one that a read finds in the store all the same takes no box.
    given_up: Vec<EnvelopeId>,
    /// What is laid over the page, if anything.
    sheet: Option<Sheet>,
    /// Whether a confirmation comes before a decision is signed and sent, and where the person's choice is kept.
    confirmation: Confirmation,
    preferences: Arc<dyn Preferences>,
    /// Whether "do not ask again" is checked in the confirmation now open.
    is_skip_next_checked: bool,
    /// What is written in the open request's box; its text is the box's draft.
    note: Entity<InputState>,
    /// The open box's words changed other than by typing, and the note does not show them yet.
    is_note_stale: bool,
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
    /// The inbox as a whole: j and k reach it from anywhere inside it, and it holds the focus when what had it is
    /// no longer drawn.
    focus: FocusHandle,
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
        let note = cx.new(|cx| InputState::new(window, cx).multi_line(true).rows(4));
        let note_subscription = cx.subscribe(&note, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.write_note(cx);
            }
        });
        let focus = cx.focus_handle();
        window.focus(&focus);
        Self {
            inbox: Inbox::new(account),
            decisions: Decisions::default(),
            signing: Signing::Unavailable,
            signs_for: SignsFor::default(),
            listed: Listing::default(),
            sheet: None,
            confirmation: Confirmation::Ask,
            preferences: Arc::new(preferences::InMemory::default()),
            kept_store: Arc::new(NoKeptStore),
            given_up: Vec::new(),
            is_skip_next_checked: false,
            is_note_stale: false,
            note,
            words,
            read,
            task: None,
            search,
            filters_open: false,
            opened: Opened::default(),
            title_focus: cx.focus_handle(),
            row_focus: cx.focus_handle(),
            focus,
            item_scroll: ScrollHandle::new(),
            clock: system_millis,
            _subscriptions: vec![subscription, note_subscription],
        }
    }

    /// Opens an item: it is marked seen, shown from its top, and its title takes the focus.
    fn open_item(&mut self, key: &ItemKey, window: &mut Window, cx: &mut Context<Self>) {
        self.inbox = self.inbox.open(key);
        let decidable = match self.inbox.data().and_then(|data| data.detail(key)) {
            Some(Detail::Request(detail)) => detail.decidable(),
            _ => None,
        };
        let is_sent = self
            .inbox
            .data()
            .is_some_and(|data| self.decisions.is_ahead_of_log(key, data));
        if let Some(decidable) = decidable.filter(|_| !is_sent) {
            self.decisions = self.decisions.opened(key, decidable);
            let text = self
                .decisions
                .get(key)
                .map(|deciding| deciding.draft().text.clone())
                .unwrap_or_default();
            self.note
                .update(cx, |input, cx| input.set_value(text, window, cx));
        }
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

    /// The keys of the open request, as the web's desk has them: j opens the next request and k the one before, in
    /// the list's order; 1 to 9 pick an option. A key with a modifier, or typed in the search or the note (where an
    /// input method composes), is left alone. Ctrl or Command with Enter, which sends, is the `SendByKey` action.
    fn step_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        if keystroke.key == "escape" && self.sheet.is_some() {
            self.close_sheet(window, cx);
            cx.stop_propagation();
            return;
        }
        if self.sheet == Some(Sheet::Confirm) {
            // The confirmation's Enter is its send, as the web puts the focus on that button.
            if keystroke.key == "enter" && !modifiers.modified() {
                self.confirm_send(cx);
                cx.stop_propagation();
            }
            return;
        }
        if modifiers.modified() || self.is_typing(window, cx) {
            return;
        }
        let step = match keystroke.key.as_str() {
            "j" | "k" if self.sheet.is_some() => return,
            "j" => Step::Next,
            "k" => Step::Previous,
            digit => {
                if let Some(index) = digit
                    .parse::<usize>()
                    .ok()
                    .and_then(|number| number.checked_sub(1))
                    .filter(|index| *index < 9)
                {
                    self.pick(index, cx);
                    cx.stop_propagation();
                }
                return;
            }
        };
        if let Some(key) = self.inbox.step(step) {
            self.open_item(&key, window, cx);
            cx.stop_propagation();
        }
    }

    fn is_typing(&self, window: &Window, cx: &Context<Self>) -> bool {
        self.search.read(cx).focus_handle(cx).is_focused(window)
            || self.note.read(cx).focus_handle(cx).is_focused(window)
    }

    /// The open item's title and its row leave the window with the item, as a read or a condition takes it away:
    /// the inbox then takes the focus, so that the keys still reach it.
    fn keep_focus(&self, is_wide: bool, shows_item: bool, window: &mut Window) {
        let selected = self.inbox.selected();
        let title_drawn = selected.is_some() && (is_wide || shows_item);
        let row_drawn =
            selected.is_some_and(|row| self.inbox.expanded(row.group)) && (is_wide || !shows_item);
        if (self.title_focus.is_focused(window) && !title_drawn)
            || (self.row_focus.is_focused(window) && !row_drawn)
        {
            window.focus(&self.focus);
        }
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

    /// The inbox of a signed-in account, read with `read` as soon as it is shown.
    pub fn signed_in(
        account: AccountKey,
        read: Read,
        words: Words,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let directory = preferences::app_directory_of_this_machine();
        Self::signed_in_at(directory, account, read, words, window, cx)
    }

    /// The same, keeping the envelopes with no final answer below `directory`, the app's own.
    fn signed_in_at(
        directory: Option<PathBuf>,
        account: AccountKey,
        read: Read,
        words: Words,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self::new(account.clone(), read, words, window, cx);
        if let Some(directory) = directory {
            let store = FileKeptStore::of(&directory.join("kept"), account.origin(), account.id());
            view.use_kept_store(Arc::new(store));
        }
        if let Some(file) = preferences::File::of_this_machine() {
            view.use_preferences(Arc::new(file));
        }
        view.refresh(cx);
        view
    }

    /// Keeps envelopes in `store` from now on, and begins with those it holds at the next read.
    pub(crate) fn use_kept_store(&mut self, store: Arc<dyn KeptStore>) {
        self.kept_store = store;
    }

    /// The signed decisions with no final answer, for the inbox that takes this one's place.
    pub(crate) fn unresolved(&self) -> Decisions {
        self.decisions.unresolved()
    }

    /// Begins with the kept decisions of the inbox before this one.
    pub(crate) fn begin_with(&mut self, kept: Decisions) {
        self.decisions = kept;
    }

    /// Starts a read that supersedes any read under way. The answer is applied to the state as it is then.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let (inbox, refresh) = self.inbox.begin_refresh();
        self.inbox = inbox;
        let read = self.read.clone();
        let store = self.kept_store.clone();
        let now = (self.clock)();
        let answer = cx.background_executor().spawn(async move {
            let result = read();
            let log = result
                .as_ref()
                .ok()
                .and_then(|snapshot| snapshot.decisions().as_ref().ok());
            let waiting = unsettled(store.as_ref(), log, now);
            (result, waiting)
        });
        self.task = Some(cx.spawn(async move |this, cx| {
            let (result, waiting) = answer.await;
            this.update(cx, |this, cx| {
                if result
                    .as_ref()
                    .err()
                    .and_then(|error| SignInScreen::from_read(*error))
                    .is_some()
                {
                    cx.emit(SignInGone);
                }
                let words = this.words;
                this.inbox = this
                    .inbox
                    .finish_refresh(&refresh, result, |change| titles::root_title(words, change));
                let waiting: Vec<_> = waiting
                    .into_iter()
                    .filter(|document| !this.given_up.contains(&document.body.id))
                    .collect();
                if let Some(data) = this.inbox.data() {
                    let decisions = this.decisions.restored(&waiting, data).after_read(data);
                    this.take_decisions(decisions);
                }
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

    /// The title and "Read again". No sentence of counts stands under it, as on the web and the iPhone (#2028).
    fn heading(&self, cx: &mut Context<Self>) -> Div {
        let can_reread = matches!(
            self.inbox.list(),
            List::Read {
                failure: None,
                rereading: false,
                ..
            }
        );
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
            .child(
                div()
                    .flex()
                    .items_center()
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
                    })
                    .child(
                        Button::new("inbox-settings")
                            .debug_selector(|| "inbox-settings".into())
                            .ghost()
                            .small()
                            .label(self.words.settings_button())
                            .on_click(
                                cx.listener(|this, _, window, cx| this.open_settings(window, cx)),
                            ),
                    ),
            )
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
        let is_columned = window.viewport_size().width >= item::COLUMNED;
        let shows_item = !is_wide && self.opened.is_shown && self.inbox.selected().is_some();
        self.settle_sheet(window);
        self.keep_focus(is_wide, shows_item, window);
        self.show_box_words(window, cx);
        let page = div()
            .id("inbox")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::send_by_key))
            .on_key_down(cx.listener(Self::step_key))
            .size_full()
            .relative()
            .flex()
            .justify_center()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_sm();
        let page = if is_wide {
            page.child(
                div()
                    .flex()
                    .h_full()
                    .w_full()
                    .max_w(if is_columned { px(1760.) } else { px(1200.) })
                    .child(
                        self.list_pane(cx)
                            .w(if is_columned { px(360.) } else { px(340.) })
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
                            .child(self.item_pane(false, is_columned, cx)),
                    ),
            )
        } else if shows_item {
            page.child(
                div()
                    .debug_selector(|| "inbox-item-pane".into())
                    .h_full()
                    .w_full()
                    .max_w(px(720.))
                    .child(self.item_pane(true, false, cx)),
            )
        } else {
            page.child(self.list_pane(cx).w_full().max_w(px(720.)))
        };
        page.children(self.decide_sheet(is_wide, cx))
    }
}
