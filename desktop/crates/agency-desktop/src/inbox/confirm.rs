//! What happens after the box's send: the confirmation that says the decision back, the key that signs it, and the
//! node that takes it. The steps are the state machine's (`desktop-decide`); this draws them and runs the two that wait,
//! the key's answer and the node's, off the window's thread.
use super::{InboxView, SignInGone};
use crate::pair::{SigningLost, SignsFor};
use agency_proto::{Envelope, EnvelopeId, Id, Signed};
use desktop_components::Prose;
use desktop_decide::{
    Confirmation, Deciding, Listing, NoDocument, Notice, Outcome, Prepared, Provider, SendFailure,
    Signer, Stage, post_kept,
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

impl Signing {
    /// The device whose key signs, when one does.
    pub(crate) fn device(&self) -> Option<&Id> {
        match self {
            Self::Ready(ready) => Some(&ready.signer.device),
            Self::NotAdded | Self::Unavailable => None,
        }
    }
}

/// The box whose key signs nothing for it any more: an open confirmation is closed, and an answer of the key is not waited for.
fn stopped(deciding: Deciding) -> Deciding {
    deciding.cancel().answered(Outcome::Cancelled)
}

/// The envelope that the key is asked to sign for the box, while its answer is awaited.
fn asked_for(deciding: &Deciding) -> Option<&EnvelopeId> {
    match deciding.stage() {
        Stage::AwaitingPresence { prepared, .. } => Some(&prepared.envelope().id),
        _ => None,
    }
}

impl InboxView {
    #[cfg(test)]
    pub(crate) fn signing(&self) -> &Signing {
        &self.signing
    }

    /// The orgs the box signs for with the key it has.
    #[cfg(test)]
    pub(crate) fn signs_for(&self) -> &SignsFor {
        &self.signs_for
    }

    /// What the box signs with from now on. What was written stays in its box. With a key, no box says any more why its last
    /// send made nothing; without one, a confirmation that is open is closed, since nothing can sign what it shows. The key of
    /// another device closes it too, and what the key before was asked to sign is not waited for: nothing is posted with it.
    pub(crate) fn set_signing(&mut self, signing: Signing, cx: &mut Context<Self>) {
        let is_same_key = self.signing.device() == signing.device();
        self.decisions = match signing {
            Signing::Ready(_) if is_same_key => self.decisions.each(Deciding::without_notice),
            Signing::Ready(_) => self
                .decisions
                .each(|deciding| stopped(deciding).without_notice()),
            Signing::NotAdded | Signing::Unavailable => self.decisions.each(Deciding::cancel),
        };
        self.signing = signing;
        self.signs_for = SignsFor::EveryOrg;
        self.listed = None;
        cx.notify();
    }

    /// The node's list, read for the key that the box signs with: a decision that another key signed before, and whose answer never
    /// came, may be sent again to the orgs that list that key there.
    pub(crate) fn resend_where_listed(&mut self, listing: Listing, cx: &mut Context<Self>) {
        self.listed = Some(listing);
        cx.notify();
    }

    /// The orgs where a kept decision that the key of `device` signed may be sent again.
    #[cfg(test)]
    pub(crate) fn listed_with(&self, device: &Id) -> std::collections::BTreeSet<Id> {
        self.listed
            .as_ref()
            .map(|listing| listing.orgs_with(device))
            .unwrap_or_default()
    }

    /// The orgs the box signs for with the key it has: a request of any other shows the app as not added, a confirmation open
    /// there is closed, and a signature the key was asked for there is not waited for, so nothing is posted with it.
    pub(crate) fn sign_only_for(&mut self, signs_for: SignsFor, cx: &mut Context<Self>) {
        self.decisions = self
            .decisions
            .each_where(|key| !signs_for.includes(&key.org().org), stopped);
        self.signs_for = signs_for;
        cx.notify();
    }

    /// What signs a decision of the request `key`: the key the box has, when it signs for the request's org.
    pub(super) fn ready_for(&self, key: &ItemKey) -> Option<&Ready> {
        match &self.signing {
            Signing::Ready(ready) if self.signs_for.includes(&key.org().org) => Some(ready),
            Signing::Ready(_) | Signing::NotAdded | Signing::Unavailable => None,
        }
    }

    /// The device whose key the box signs with, when it signs.
    pub(crate) fn signing_device(&self) -> Option<&Id> {
        self.signing.device()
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
        let Some(key) = self.inbox.selected().map(|row| row.key.clone()) else {
            return;
        };
        let Some(ready) = self.ready_for(&key).cloned() else {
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
        let asked = self.decisions.get(&key).and_then(asked_for).cloned();
        let (Some(request), Some(asked)) = (request, asked) else {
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
            this.update(cx, |this, cx| {
                this.signed(&key, &asked, outcome, &ready, cx)
            })
            .ok();
        })
        .detach();
    }

    /// The key of `ready` answered for the envelope `asked`. A signature is sent on through its own client, whatever the box signs
    /// with by now; any other answer is back in the box with what was written, and a key that is gone is told to the app. An
    /// answer that the box no longer waits for changes nothing there: neither a later send nor a decision that is kept.
    pub(super) fn signed(
        &mut self,
        key: &ItemKey,
        asked: &EnvelopeId,
        outcome: Outcome,
        ready: &Ready,
        cx: &mut Context<Self>,
    ) {
        if outcome == Outcome::KeyInvalidated {
            cx.emit(SigningLost {
                device: ready.signer.device.clone(),
            });
        }
        if self.decisions.get(key).and_then(asked_for) != Some(asked) {
            return;
        }
        self.decisions = self
            .decisions
            .step(key, |deciding| deciding.answered(outcome));
        cx.notify();
        self.post_signed(key, ready, cx);
    }

    /// Whether the kept decision of the request `key` may be sent again while `ready` signs: the key that signed it is the one
    /// of `ready`, or one that the request's org lists. A list that was not read says neither.
    fn may_send_again(&self, key: &ItemKey, ready: &Ready) -> bool {
        let Some(Stage::Kept(document)) = self.decisions.get(key).map(Deciding::stage) else {
            return false;
        };
        document.signer == ready.signer.device || self.is_signer_listed(key, document) == Some(true)
    }

    /// Whether the org of the request `key` lists the key that signed `document`, in the node's list read for the key the box signs
    /// with now; none before one is read.
    fn is_signer_listed(&self, key: &ItemKey, document: &Signed<Envelope>) -> Option<bool> {
        let orgs = self.listed.as_ref()?.orgs_with(&document.signer);
        Some(SignsFor::Only(orgs).includes(&key.org().org))
    }

    /// Whether the kept decision of the request `key` ended: the app signs for its org, with a key that may not send it again, as a
    /// list said that was read for that key. With no list the decision may still go again, so nothing has ended.
    pub(super) fn is_ended(&self, key: &ItemKey) -> bool {
        let Some(Stage::Kept(document)) = self.decisions.get(key).map(Deciding::stage) else {
            return false;
        };
        self.is_signer_listed(key, document).is_some()
            && self
                .ready_for(key)
                .is_some_and(|ready| !self.may_send_again(key, ready))
    }

    /// The person asks for the open request's kept decision to be sent again: the same document, and the key is not
    /// asked. An org that no longer lists the key that signed it gets nothing, and the decision stays kept.
    pub(super) fn send_again(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.inbox.selected().map(|row| row.key.clone()) else {
            return;
        };
        let Some(ready) = self.ready_for(&key).cloned() else {
            return;
        };
        if !self.may_send_again(&key, &ready) {
            return;
        }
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
