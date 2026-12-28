//! The steps of one send, from the press to the node's answer: the key is asked once, the signed bytes are kept and posted
//! as many times as the person asks for, and the words leave the field only when the node took the message.
use super::{ComposerView, Sent, TalkReady, TalkSigning};
use crate::inbox::SignInGone;
use crate::pair::SigningLost;
use agency_proto::EnvelopeId;
use desktop_client::{Error, talk::MessageAnswer};
use desktop_decide::{
    NoDocument, Outcome, PreparedMessage, complete_message, message_body, prepare_message,
};
use desktop_inbox::utc_text;
use desktop_talk::{Draft, Effect, PostAnswer, Unposted, Unsigned, post_answer};
use gpui::{Context, Window};

pub(super) fn system_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

pub(super) fn system_random() -> Option<[u8; 16]> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).ok()?;
    Some(bytes)
}

impl ComposerView {
    /// Ctrl and Enter (Command on a Mac) send, as the button does; a plain Enter is a line break. The field has put a line
    /// break at the cursor for the keys, which is not part of the words: it is taken out before the words are checked.
    pub(super) fn on_send_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| {
            let (text, cursor) = (input.value().to_string(), input.cursor());
            if let Some(line_break) = cursor
                .checked_sub(1)
                .filter(|at| text.get(*at..cursor) == Some("\n"))
            {
                let without = format!("{}{}", &text[..line_break], &text[cursor..]);
                input.set_value(without, window, cx);
            }
        });
        if self.sending.can_retry() {
            self.press_send_again(window, cx);
        } else {
            self.press_send(window, cx);
        }
    }

    /// The person pressed send: the words are checked, made into one message, and the key is asked for its signature.
    pub(super) fn press_send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The listening stops first, so that what is signed is what is in the field now.
        self.stop_voice(cx);
        let (TalkSigning::Ready(ready), Some(target)) = (self.signing.clone(), self.target.clone())
        else {
            return;
        };
        let Ok(draft) = Draft::check(&self.text(cx)) else {
            return;
        };
        let Some(bytes) = (self.sources.random)() else {
            return;
        };
        let id = EnvelopeId::from_bytes(bytes);
        let started = (self.sources.millis)();
        let at = utc_text(started);
        let (sending, effect) =
            self.sending
                .begin(draft.clone(), id.as_str().to_owned(), at.clone());
        self.sending = sending;
        cx.notify();
        if !matches!(effect, Effect::Ask { .. }) {
            return;
        }
        // Only a send that begins has a time and words of its own: a press while another is under way changes neither.
        self.started = started;
        self.sent_words = draft.text().to_owned();
        self.signing_device = Some(ready.signer.device.clone());
        match prepare_message(&target, draft.text(), &ready.signer, (id, at)) {
            Ok(prepared) => self.ask(&ready, prepared, window, cx),
            Err(_) => self.sending = self.sending.unsigned(Unsigned::ProviderFailed),
        }
    }

    /// The key is asked for one signature of the prepared message, off the window's thread.
    fn ask(
        &mut self,
        ready: &TalkReady,
        prepared: PreparedMessage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let provider = ready.provider.clone();
        let request = prepared.sign_request();
        let answer = cx.background_executor().spawn(async move {
            match provider.lock() {
                Ok(mut provider) => provider.sign(&request),
                Err(_) => Outcome::Failed,
            }
        });
        self.task = Some(cx.spawn_in(window, async move |this, cx| {
            let outcome = answer.await;
            this.update_in(cx, |this, window, cx| {
                this.signed(prepared, outcome, window, cx)
            })
            .ok();
        }));
    }

    /// The signature that the key is asked for, if it is, is not waited for: the message is not posted, and its words stay.
    pub(in crate::talk) fn stop_asking(&mut self) {
        if self.sending.is_signing() {
            self.task = None;
            self.sending = self.sending.unsigned(Unsigned::Declined);
        }
    }

    /// The key answered: a signature that verifies is kept as the bytes to post; any other answer is no message.
    fn signed(
        &mut self,
        prepared: PreparedMessage,
        outcome: Outcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match complete_message(prepared, outcome) {
            Ok(signed) => {
                let (next, effect) = self
                    .sending
                    .signed(message_body(signed), self.age_seconds());
                self.sending = next;
                self.run(effect, window, cx);
            }
            Err(no_document) => {
                if no_document == NoDocument::KeyInvalidated {
                    self.tell_signing_lost(cx);
                }
                self.sending = self.sending.unsigned(unsigned_of(no_document));
            }
        }
        cx.notify();
    }

    /// Whether the message of the last send may go again: the app signs for the org, and the key that signed the message is the
    /// one it signs with, or one that the org lists. A list that was not read says neither.
    pub(super) fn may_send_again(&self) -> bool {
        match &self.signing {
            TalkSigning::Ready(ready) => {
                self.signing_device.as_ref() == Some(&ready.signer.device)
                    || self.is_signer_listed == Some(true)
            }
            TalkSigning::NotAdded | TalkSigning::Unavailable => false,
        }
    }

    /// The person asked for the same message again, as it was signed: the key is not asked. An org that no longer lists the key
    /// that signed it gets nothing, and the message stays in the box.
    pub(super) fn press_send_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.may_send_again() {
            return;
        }
        let (next, effect) = self.sending.retry(self.age_seconds());
        self.sending = next;
        self.run(effect, window, cx);
        cx.notify();
    }

    /// The person gives the failed send up: the words stay in the field, and the next send is a new message.
    pub(super) fn write_again(&mut self, cx: &mut Context<Self>) {
        self.sending = self.sending.write_again().0;
        self.is_why_open = false;
        cx.notify();
    }

    /// A send holds a message that was or is to be signed from the words as they were: the field is not changed until
    /// the send ends or is given up, so that sending again is the same message and no words are sent unseen.
    pub(super) fn holds_signed_message(&self) -> bool {
        self.sending.is_signing() || self.sending.is_posting() || self.sending.can_retry()
    }

    /// How long ago the message of this send was made.
    fn age_seconds(&self) -> i64 {
        ((self.sources.millis)() - self.started) / 1000
    }

    fn run(&mut self, effect: Effect, window: &mut Window, cx: &mut Context<Self>) {
        let Effect::Post { body, .. } = effect else {
            return;
        };
        let post = self.post.clone();
        let answer = cx.background_executor().spawn(async move { post(&body) });
        self.task = Some(cx.spawn_in(window, async move |this, cx| {
            let result = answer.await;
            this.update_in(cx, |this, window, cx| this.posted(&result, window, cx))
                .ok();
        }));
    }

    /// The node answered, or did not: a message it took leaves the field; any other answer says why it did not.
    fn posted(
        &mut self,
        result: &Result<MessageAnswer, Error>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let answer = post_answer(result);
        let on_its_way = self.sending.on_its_way();
        self.sending = self.sending.posted(answer.clone());
        match answer {
            PostAnswer::Taken(_) => {
                // The words leave the field for the conversation, where they stay until the node's copy is read.
                if let Some(message) = on_its_way {
                    self.sent = self.sent.with(message);
                }
                // Words written since the send began were never sent: they stay.
                if self.text(cx) == self.sent_words {
                    self.input
                        .update(cx, |input, cx| input.set_value("", window, cx));
                }
                self.sending = self.sending.finished();
                cx.emit(Sent);
            }
            PostAnswer::Failed(Unposted::SignInGone) => cx.emit(SignInGone),
            // An org that does not list this app is a matter of this box alone, which offers the page (`buttons`).
            PostAnswer::Failed(_) => {}
        }
        cx.notify();
    }

    /// The key of this send signs nothing more: the app offers the page that adds it.
    fn tell_signing_lost(&self, cx: &mut Context<Self>) {
        if let Some(device) = self.signing_device.clone() {
            cx.emit(SigningLost { device });
        }
    }
}

/// What a provider that gave no signature that verifies means for the send.
fn unsigned_of(no_document: NoDocument) -> Unsigned {
    match no_document {
        NoDocument::Cancelled => Unsigned::Declined,
        _ => Unsigned::ProviderFailed,
    }
}
