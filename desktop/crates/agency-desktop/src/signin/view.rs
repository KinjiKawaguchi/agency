//! The sign-in screen: one sentence for the state, and the one control it offers. The screen holds no token; a
//! sign-in that succeeds is handed on as the key of the kept token.
use super::{Bridge, run};
use desktop_client::{
    NodeOrigin,
    signin::{Cancel, TokenKey, TokenStore},
};
use desktop_components::Prose;
use desktop_inbox::{Control, SignInScreen};
use desktop_words::Words;
use futures::{StreamExt, channel::mpsc};
use gpui::{EventEmitter, FontWeight, Task, Window, div, prelude::*, px};
use gpui_component::{ActiveTheme, button::*};
use std::sync::Arc;

/// A sign-in ended with a kept token for this account.
pub struct SignedIn(pub TokenKey);

pub struct SignInView {
    origin: NodeOrigin,
    words: Words,
    screen: SignInScreen,
    bridge: Bridge,
    store: Arc<dyn TokenStore>,
    /// Set while a sign-in waits for the browser or the node.
    cancel: Option<Cancel>,
    task: Option<Task<()>>,
}

impl EventEmitter<SignedIn> for SignInView {}

impl SignInView {
    pub fn new(
        origin: NodeOrigin,
        words: Words,
        screen: SignInScreen,
        bridge: Bridge,
        store: Arc<dyn TokenStore>,
    ) -> Self {
        Self {
            origin,
            words,
            screen,
            bridge,
            store,
            cancel: None,
            task: None,
        }
    }

    /// The control was pressed: sign in, or stop waiting.
    fn press(&mut self, cx: &mut Context<Self>) {
        match (self.screen.control(), &self.cancel) {
            (Control::Cancel, Some(cancel)) => cancel.cancel(),
            // A second press while a sign-in runs says nothing: the screen is already the waiting one.
            (Control::SignIn, Some(_)) | (Control::Cancel, None) => {}
            (Control::SignIn, None) => self.begin(cx),
        }
    }

    fn begin(&mut self, cx: &mut Context<Self>) {
        let (events, mut incoming) = mpsc::unbounded();
        self.cancel = Some(run::begin(
            self.origin.clone(),
            self.words,
            self.bridge.clone(),
            self.store.clone(),
            events,
        ));
        self.task = Some(cx.spawn(async move |this, cx| {
            while let Some(event) = incoming.next().await {
                if this.update(cx, |this, cx| this.apply(event, cx)).is_err() {
                    break;
                }
            }
        }));
    }

    fn apply(&mut self, event: run::Event, cx: &mut Context<Self>) {
        match event {
            run::Event::Waiting(port) => self.screen = SignInScreen::Waiting { port },
            run::Event::Ended(ended) => {
                self.cancel = None;
                match ended {
                    Ok(key) => cx.emit(SignedIn(key)),
                    Err(error) => self.screen = error.into(),
                }
            }
        }
        cx.notify();
    }
}

impl Drop for SignInView {
    /// A window closed while the browser is waited for stops the wait, and with it the port.
    fn drop(&mut self) {
        if let Some(cancel) = &self.cancel {
            cancel.cancel();
        }
    }
}

impl Render for SignInView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let screen = self.screen;
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_5()
            .p_5()
            .items_center()
            .justify_center()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                div()
                    .text_2xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Agency"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.origin.text()),
            )
            .child(
                div()
                    .debug_selector(move || screen.name().into())
                    .w_full()
                    .max_w(px(560.))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(Prose::new(screen.message(self.words)))
                    .child(
                        Button::new("signin-control")
                            .debug_selector(|| "signin-control".into())
                            .label(screen.control_label(self.words))
                            .on_click(cx.listener(|this, _, _, cx| this.press(cx))),
                    ),
            )
    }
}
