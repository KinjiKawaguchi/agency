//! The app for a node the person signs in to: what the store says decides the first screen, a sign-in leads to the
//! inbox, and a read that finds the sign-in gone leads back to the sign-in.
use crate::{
    frame::FrameView,
    inbox::{InboxView, SignInGone},
    pair::wiring::pairing_page,
    reads::signed_in_reads,
    replies::{ReplyWatch, Sources},
    signin::{Bridge, SignInView, SignedIn},
    talk::{Drafts, Speech, TalkView, Writes},
};
use desktop_client::{
    NodeOrigin,
    signin::{CredentialStore, TokenKey, TokenStore},
};
use desktop_decide::Holds;
use desktop_inbox::{AccountKey, Decisions, SignInScreen, Start, start};
use desktop_notify::Notifier;
use desktop_words::Words;
use gpui::{AnyView, Context, Entity, FontWeight, Subscription, Task, Window, div, prelude::*};
use gpui_component::ActiveTheme;
use std::{sync::Arc, thread};

pub struct AppView {
    origin: NodeOrigin,
    words: Words,
    bridge: Bridge,
    store: Arc<dyn TokenStore>,
    shown: Option<AnyView>,
    /// The words in the talk boxes, which outlive the page: a sign-in that ends builds the page again.
    drafts: Drafts,
    /// The signed decisions with no final answer, which outlive the page as the words do: a new sign-in must not sign
    /// another decision for a request whose first one the node may have.
    kept: Decisions,
    /// The account the talk boxes were last built for: another account's sign-in starts with no words in them.
    drafts_account: Option<String>,
    /// The pairs whose key a page of this window holds: a page built again for a new sign-in finds the pair held while the
    /// one before it still finishes a step, and says the key is in use.
    holds: Holds,
    task: Option<Task<()>>,
    subscriptions: Vec<Subscription>,
    /// Reads for agents' replies while the app is signed in, and tells them through `notifier`.
    replies: Option<Entity<ReplyWatch>>,
    notifier: Arc<dyn Notifier>,
    /// The system's recognizer for voice input, and the person's agreement to it, which outlive a sign-in.
    speech: Option<Speech>,
}

/// The system's notifications; a test of the app shows none.
fn notifier() -> Arc<dyn Notifier> {
    #[cfg(not(test))]
    return Arc::new(desktop_notify::SystemNotifier);
    #[cfg(test)]
    return Arc::new(Silent);
}

#[cfg(test)]
struct Silent;

#[cfg(test)]
impl Notifier for Silent {
    fn show(&self, _: &str, _: &str) -> Result<(), desktop_notify::Unshown> {
        Ok(())
    }
}

impl AppView {
    /// Asks the store what is kept for the node, on a thread of its own, and shows the screen it leads to.
    pub fn new(
        origin: NodeOrigin,
        words: Words,
        bridge: Bridge,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let store: Arc<dyn TokenStore> = Arc::new(CredentialStore::new(bridge.clone()));
        let mut view = Self {
            origin: origin.clone(),
            words,
            bridge,
            store: store.clone(),
            shown: None,
            drafts: Drafts::default(),
            kept: Decisions::default(),
            drafts_account: None,
            holds: Holds::default(),
            task: None,
            subscriptions: Vec::new(),
            replies: None,
            notifier: notifier(),
            speech: Speech::of_system(),
        };
        // The store is asked through the bridge, which waits for the main thread: a thread of its own, not the
        // background executor, whose tasks a test runs on the main thread itself.
        let (sender, answer) = futures::channel::oneshot::channel();
        thread::spawn(move || {
            sender.send(start(store.as_ref(), &origin)).ok();
        });
        view.task = Some(cx.spawn_in(window, async move |this, cx| {
            let Ok(first) = answer.await else {
                return;
            };
            this.update_in(cx, |this, window, cx| match first {
                Start::Screen(screen) => this.show_sign_in(screen, window, cx),
                Start::Token(key) => this.show_inbox(&key, window, cx),
            })
            .ok();
        }));
        view
    }

    fn show_sign_in(&mut self, screen: SignInScreen, window: &mut Window, cx: &mut Context<Self>) {
        self.replies = None;
        let view = cx.new(|_| {
            SignInView::new(
                self.origin.clone(),
                self.words,
                screen,
                self.bridge.clone(),
                self.store.clone(),
            )
        });
        self.subscriptions =
            vec![
                cx.subscribe_in(&view, window, |this, _, SignedIn(key), window, cx| {
                    this.show_inbox(key, window, cx)
                }),
            ];
        self.shown = Some(view.into());
        cx.notify();
    }

    fn show_inbox(&mut self, key: &TokenKey, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(account) = AccountKey::new(&self.origin.text(), key.account()) else {
            return self.show_sign_in(SignInScreen::StoreUnreadable, window, cx);
        };
        let reads = signed_in_reads(&self.origin, &self.store, key);
        let key = key.clone();
        let words = self.words;
        let inbox =
            cx.new(|cx| InboxView::signed_in(account.clone(), reads.inbox, words, window, cx));
        let on_gone = {
            let key = key.clone();
            let inbox = inbox.downgrade();
            move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                // A decision that may be with the node goes on to the next inbox of this account.
                if let Some(inbox) = inbox.upgrade() {
                    this.kept = inbox.read(cx).unresolved();
                }
                this.forget(key.clone());
                this.show_sign_in(SignInScreen::Expired, window, cx);
            }
        };
        if self.drafts_account.as_deref() != Some(key.account()) {
            self.drafts = Drafts::default();
            self.kept = Decisions::default();
            self.drafts_account = Some(key.account().to_owned());
        }
        let kept = std::mem::take(&mut self.kept);
        inbox.update(cx, |view, _| view.begin_with(kept));
        let drafts = self.drafts.clone();
        let sources = Sources {
            talk: reads.talk.clone(),
            opener: reads.opener.clone(),
            hides_titles: reads.hides_titles,
            notifier: self.notifier.clone(),
        };
        let talk = cx.new(|cx| {
            TalkView::new(account, reads.talk, reads.opener, words, window, cx).with_writes(
                Writes::unavailable(reads.post, drafts).with_speech(self.speech.clone()),
            )
        });
        // Either page finding the sign-in gone is the end of it for both: the next sign-in builds both again.
        self.subscriptions = vec![
            cx.subscribe_in(&inbox, window, {
                let on_gone = on_gone.clone();
                move |this, _, SignInGone, window, cx| on_gone(this, window, cx)
            }),
            cx.subscribe_in(&talk, window, {
                let on_gone = on_gone.clone();
                move |this, _, SignInGone, window, cx| on_gone(this, window, cx)
            }),
        ];
        let add = pairing_page(
            &self.origin,
            &self.store,
            &key,
            &self.holds,
            words,
            window,
            cx,
        );
        let frame = cx.new(|cx| FrameView::new(inbox, talk, add, words, cx));
        self.subscriptions.push(cx.subscribe_in(
            &frame,
            window,
            move |this, _, SignInGone, window, cx| on_gone(this, window, cx),
        ));
        let on_screen = frame.downgrade();
        self.replies = Some(cx.new(|cx| {
            ReplyWatch::new(
                sources,
                Box::new(move |cx| {
                    on_screen
                        .upgrade()
                        .and_then(|frame| frame.read(cx).conversation_on_screen(cx))
                }),
                words,
                cx,
            )
        }));
        self.shown = Some(frame.into());
        cx.notify();
    }

    /// The token that was found gone is forgotten, so that the next start does not read with it again.
    fn forget(&self, key: TokenKey) {
        let store = self.store.clone();
        thread::spawn(move || {
            // A store that cannot forget it leaves the token, which the next sign-in replaces.
            let _ = store.discard(&key);
        });
    }
}

impl Render for AppView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.shown.clone() {
            Some(view) => div().size_full().child(view),
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(cx.theme().background)
                .text_color(cx.theme().foreground)
                .child(
                    div()
                        .text_2xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Agency"),
                ),
        }
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
