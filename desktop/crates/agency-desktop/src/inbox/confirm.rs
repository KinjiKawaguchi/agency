//! What happens after the box's send: the confirmation that says the decision back, the key that signs it, and the
//! node that takes it. The steps are the state machine's (`desktop-decide`); this draws them and runs the two that wait,
//! the key's answer and the node's, off the window's thread.
use super::{InboxView, SignInGone};
use crate::pair::SigningLost;
use agency_proto::{Envelope, Id, Signed};
use desktop_components::Prose;
use desktop_decide::{
    Confirmation, Deciding, NoDocument, Notice, Outcome, Prepared, Provider, SendFailure, Signer,
    post_kept,
};
use desktop_inbox::{ItemKey, RequestDetail};
use gpui::{Div, div, prelude::*};
use gpui_component::{ActiveTheme, button::*};
use std::sync::{Arc, Mutex};

/// What takes a signed decision to the home node: nothing of the answer but how it went.
pub type Deliver = Arc<dyn Fn(&Signed<Envelope>) -> Result<(), SendFailure> + Send + Sync>;

/// What the app can sign a decision with on this machine.
#[derive(Clone)]
pub enum Signing {
    /// No key provider that is qualified to sign is on this machine, so the app shows no button that cannot work
    /// and says why (`docs/desktop-signing.md`).
    Unavailable,
    /// A key the app may sign with, and the app is not yet a device of the account: the box says so and offers the page
    /// where it asks to be added (#2138).
    NotAdded,
    /// A key that signs and a way to deliver what it signed: the app's own key, once the node lists it (`pair::Signers`).
    Ready(Box<Ready>),
}

/// The device whose key signs, the provider that asks the person for each signature, and the delivery.
#[derive(Clone)]
pub struct Ready {
    pub signer: Signer,
    pub provider: Arc<Mutex<dyn Provider + Send>>,
    pub deliver: Deliver,
}

impl InboxView {
    #[cfg(test)]
    pub(crate) fn signing(&self) -> &Signing {
        &self.signing
    }

    /// What the box signs with from now on. What was written stays in its box. With a key, no box says any more why its last
    /// send made nothing; without one, a confirmation that is open is closed, since nothing can sign what it shows.
    pub(crate) fn set_signing(&mut self, signing: Signing, cx: &mut Context<Self>) {
        self.decisions = match signing {
            Signing::Ready(_) => self.decisions.each(Deciding::without_notice),
            Signing::NotAdded | Signing::Unavailable => self.decisions.each(Deciding::cancel),
        };
        self.signing = signing;
        cx.notify();
    }

    /// The device whose key the box signs with, when it signs.
    pub(crate) fn signing_device(&self) -> Option<&Id> {
        match &self.signing {
            Signing::Ready(ready) => Some(&ready.signer.device),
            Signing::NotAdded | Signing::Unavailable => None,
        }
    }

    /// Whether the box signs with the key of `device`.
    pub(crate) fn signs_with(&self, device: &Id) -> bool {
        self.signing_device() == Some(device)
    }

    /// The confirmation card: what is about to be signed and sent, said back before the key signs it.
    pub(super) fn confirmation(
        &self,
        detail: &RequestDetail<'_>,
        prepared: &Prepared,
        cx: &mut Context<Self>,
    ) -> Div {
        let payload = &prepared.envelope().payload;
        let chosen = payload.choice.as_deref().and_then(|key| {
            detail
                .request
                .options
                .iter()
                .find(|option| option.key == key)
        });
        let muted = cx.theme().muted_foreground;
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .debug_selector(|| "confirm-summary".into())
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_3()
                    .rounded_md()
                    .bg(cx.theme().muted)
                    .child(Prose::new(detail.row.title().to_owned()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(Prose::new(detail.place.clone())),
                    )
                    .child(Prose::new(match chosen {
                        Some(option) => self.words.confirm_chose(&option.text),
                        None => self.words.confirm_comment_only().to_owned(),
                    }))
                    .when(!payload.text.is_empty(), |el| {
                        el.child(
                            div()
                                .debug_selector(|| "confirm-note".into())
                                .text_xs()
                                .child(Prose::new(self.words.confirm_note(&payload.text))),
                        )
                    }),
            )
            .child(
                div()
                    .debug_selector(|| "confirm-hint".into())
                    .text_xs()
                    .text_color(muted)
                    .child(Prose::new(self.words.confirm_hint())),
            )
            .child(self.skip_next_row(cx))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("confirm-send")
                            .debug_selector(|| "confirm-send".into())
                            .primary()
                            .label(self.words.confirm_send())
                            .on_click(cx.listener(|this, _, _, cx| this.confirm_send(cx))),
                    )
                    .child(
                        Button::new("confirm-cancel")
                            .debug_selector(|| "confirm-cancel".into())
                            .label(self.words.confirm_cancel())
                            .on_click(
                                cx.listener(|this, _, window, cx| this.close_sheet(window, cx)),
                            ),
                    ),
            )
    }

    /// What the box says of why the last send made nothing. A cancel says nothing: the person did it.
    pub(super) fn notice_words(&self, notice: Notice) -> Option<String> {
        match notice {
            Notice::NoDocument(NoDocument::Cancelled) => None,
            Notice::NoDocument(NoDocument::KeyInvalidated) => {
                Some(self.words.signing_key_gone().to_owned())
            }
            Notice::NoDocument(_) => Some(self.words.signing_failed().to_owned()),
            Notice::Refused | Notice::DeviceNotAccepted => Some(
                self.words
                    .write_failure(self.words.send_failed(), self.words.sign_in_not_accepted()),
            ),
            // The box already says what a decision lacks (an option to pick, words past the limit).
            Notice::NotPrepared(_) => None,
        }
    }

    /// The person confirmed: the key is asked once, and the answer comes back to the box.
    pub(super) fn confirm_send(&mut self, cx: &mut Context<Self>) {
        let Signing::Ready(ready) = self.signing.clone() else {
            return;
        };
        let Some(key) = self.inbox.selected().map(|row| row.key.clone()) else {
            return;
        };
        if self.is_skip_next_checked {
            self.is_skip_next_checked = false;
            self.set_confirmation(Confirmation::Skip, cx);
        }
        let mut request = None;
        self.decisions = self.decisions.step(&key, |deciding| {
            let (deciding, asked) = deciding.confirm().ask_presence();
            request = asked;
            deciding
        });
        cx.notify();
        let Some(request) = request else {
            return;
        };
        let provider = ready.provider.clone();
        let answer = cx.background_executor().spawn(async move {
            match provider.lock() {
                Ok(mut provider) => provider.sign(&request),
                Err(_) => Outcome::Failed,
            }
        });
        cx.spawn(async move |this, cx| {
            let outcome = answer.await;
            this.update(cx, |this, cx| this.signed(&key, outcome, &ready, cx))
                .ok();
        })
        .detach();
    }

    /// The key of `ready` answered. A signature is sent on through its own client, whatever the box signs with by now; any
    /// other answer is back in the box with what was written, and a key that is gone is told to the app.
    fn signed(&mut self, key: &ItemKey, outcome: Outcome, ready: &Ready, cx: &mut Context<Self>) {
        if outcome == Outcome::KeyInvalidated {
            cx.emit(SigningLost {
                device: ready.signer.device.clone(),
            });
        }
        self.decisions = self
            .decisions
            .step(key, |deciding| deciding.answered(outcome));
        cx.notify();
        self.post_signed(key, ready, cx);
    }

    /// The person asks for the open request's kept decision to be sent again: the same document, and the key is not
    /// asked.
    pub(super) fn send_again(&mut self, cx: &mut Context<Self>) {
        let Signing::Ready(ready) = self.signing.clone() else {
            return;
        };
        let Some(key) = self.inbox.selected().map(|row| row.key.clone()) else {
            return;
        };
        self.post_signed(&key, &ready, cx);
    }

    /// Posts the signed document of the box through the client of `ready`, when it has one to post.
    fn post_signed(&mut self, key: &ItemKey, ready: &Ready, cx: &mut Context<Self>) {
        let mut document = None;
        self.decisions = self.decisions.step(key, |deciding| {
            let (deciding, signed) = deciding.sending();
            document = signed;
            deciding
        });
        cx.notify();
        let Some(document) = document else {
            return;
        };
        let deliver = ready.deliver.clone();
        let key = key.clone();
        let store = self.kept_store.clone();
        let answer = cx.background_executor().spawn(async move {
            post_kept(store.as_ref(), &document, |document| deliver(document))
        });
        cx.spawn(async move |this, cx| {
            let result = answer.await;
            this.update(cx, |this, cx| this.delivered(&key, result, cx))
                .ok();
        })
        .detach();
    }

    /// The home node answered. A decision it took empties the box, and the inbox is read again to drop the request. A
    /// sign-in found gone leads to the sign-in, with the decision kept. An org that does not list this app is a matter of this
    /// box alone, which offers the page: the key signs on for the account's other orgs.
    fn delivered(
        &mut self,
        key: &ItemKey,
        result: Result<(), SendFailure>,
        cx: &mut Context<Self>,
    ) {
        let is_taken = result.is_ok();
        let decisions = self.decisions.step(key, |deciding| deciding.sent(result));
        self.take_decisions(decisions);
        if is_taken {
            self.refresh(cx);
        }
        if result == Err(SendFailure::SignInGone) {
            cx.emit(SignInGone);
        }
        cx.notify();
    }
}
