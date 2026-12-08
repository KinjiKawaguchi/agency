//! The app for a node the person signs in to: what the store says decides the first screen, a sign-in leads to the
//! inbox, and a read that finds the sign-in gone leads back to the sign-in.
use crate::{
    frame::FrameView,
    inbox::{InboxView, Read, SignInGone},
    signin::{Bridge, SignInView, SignedIn},
    talk::{ConversationOpener, ConversationRead, TalkRead, TalkView},
};
use desktop_client::{
    ClientIdentity, NodeOrigin,
    signin::{CredentialStore, TokenKey, TokenStore},
};
use desktop_inbox::{
    AccountKey, SignInScreen, Start, read_conversation_signed_in, read_signed_in,
    read_talk_signed_in, start,
};
use desktop_talk::Place;
use desktop_words::Words;
use gpui::{AnyView, Context, FontWeight, Subscription, Task, Window, div, prelude::*};
use gpui_component::ActiveTheme;
use std::{sync::Arc, thread};

pub struct AppView {
    origin: NodeOrigin,
    words: Words,
    bridge: Bridge,
    store: Arc<dyn TokenStore>,
    shown: Option<AnyView>,
    task: Option<Task<()>>,
    subscriptions: Vec<Subscription>,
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
            task: None,
            subscriptions: Vec::new(),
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
        let (read, read_talk, opener) = signed_in_reads(&self.origin, &self.store, key);
        let key = key.clone();
        let words = self.words;
        let inbox = cx.new(|cx| InboxView::signed_in(account.clone(), read, words, window, cx));
        let on_gone = {
            let key = key.clone();
            move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.forget(key.clone());
                this.show_sign_in(SignInScreen::Expired, window, cx);
            }
        };
        let talk = cx.new(|cx| TalkView::new(account, read_talk, opener, words, window, cx));
        // Either page finding the sign-in gone is the end of it for both: the next sign-in builds both again.
        self.subscriptions = vec![
            cx.subscribe_in(&inbox, window, {
                let on_gone = on_gone.clone();
                move |this, _, SignInGone, window, cx| on_gone(this, window, cx)
            }),
            cx.subscribe_in(&talk, window, move |this, _, SignInGone, window, cx| {
                on_gone(this, window, cx)
            }),
        ];
        let frame = cx.new(|cx| FrameView::new(inbox, talk, words, cx));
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

/// What the signed-in pages read with: the inbox, the agents to talk to, and one conversation for the place it is asked
/// for. Each read is made with the kept sign-in, and says so when it is gone.
fn signed_in_reads(
    origin: &NodeOrigin,
    store: &Arc<dyn TokenStore>,
    key: &TokenKey,
) -> (Read, TalkRead, ConversationOpener) {
    let (inbox_origin, inbox_store, inbox_key) = (origin.clone(), store.clone(), key.clone());
    let read: Read = Arc::new(move || {
        let identity = ClientIdentity::current(env!("CARGO_PKG_VERSION"), None)?;
        read_signed_in(&inbox_origin, inbox_store.clone(), &inbox_key, identity)
    });
    let (talk_origin, talk_store, talk_key) = (origin.clone(), store.clone(), key.clone());
    let read_talk: TalkRead = Arc::new(move || {
        let identity = ClientIdentity::current(env!("CARGO_PKG_VERSION"), None)?;
        read_talk_signed_in(&talk_origin, talk_store.clone(), &talk_key, identity)
    });
    let (origin, store, key) = (origin.clone(), store.clone(), key.clone());
    let opener: ConversationOpener = Arc::new(move |place: Place| {
        let (origin, store, key) = (origin.clone(), store.clone(), key.clone());
        let read: ConversationRead = Arc::new(move || {
            let identity = ClientIdentity::current(env!("CARGO_PKG_VERSION"), None)?;
            read_conversation_signed_in(
                &origin,
                store.clone(),
                &key,
                identity,
                (&place.org, &place.team, &place.talk_with),
            )
        });
        read
    });
    (read, read_talk, opener)
}
