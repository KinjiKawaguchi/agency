//! A kept decision or comment that this app cannot send again, since the request's org no longer lists the key that signed it: what the box says
//! of it, and the press that gives it up and opens the box again.
use super::InboxView;
use crate::ended::{Names, line_with_mark, reason};
use agency_proto::{Envelope, EnvelopeId, Signed};
use desktop_decide::KeptStore;
use gpui::{Context, Div, div, prelude::*};
use gpui_component::button::*;

const NAMES: Names = Names {
    line: "decide-ended",
    mark: "decide-why",
    reason: "decide-ended-why",
};

impl InboxView {
    /// The line with the ⓘ, the reason once it is opened, and the button that opens the box again. A comment is written again and a
    /// decision made again, and each has its own reason.
    pub(super) fn ended(&self, is_comment: bool, cx: &mut Context<Self>) -> Div {
        let words = self.words;
        let (button, next, why) = if is_comment {
            (
                "decide-write-again",
                words.composer_write_again(),
                words.comment_ended_why(),
            )
        } else {
            (
                "decide-anew",
                words.decide_anew(),
                words.decision_ended_why(),
            )
        };
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .child(line_with_mark(
                &NAMES,
                words.decision_not_known(),
                cx.listener(|this, _, _, cx| this.press_why(cx)),
            ))
            .children(reason(&NAMES, why, self.opened.is_why_open, cx))
            .child(
                Button::new(button)
                    .debug_selector(move || button.into())
                    .primary()
                    .label(next)
                    .on_click(cx.listener(|this, _, _, cx| this.decide_anew(cx))),
            )
    }

    /// The person pressed the ⓘ, which opens or closes the reason.
    pub(super) fn press_why(&mut self, cx: &mut Context<Self>) {
        self.opened.is_why_open = !self.opened.is_why_open;
        cx.notify();
    }

    /// The person gives up the open request's kept decision and is back in the box with what it said. Nothing is signed or sent. A
    /// decision that the app can send again stays kept, and so does one in an org the app does not sign for now.
    pub(super) fn decide_anew(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.inbox.selected().map(|row| row.key.clone()) else {
            return;
        };
        if !self.is_ended(&key) {
            return;
        }
        let (decisions, given_up) = self.decisions.giving_up(&key);
        self.take_decisions(decisions);
        cx.notify();
        let Some(id) = given_up else {
            return;
        };
        let store = self.kept_store.clone();
        // A file that cannot be removed now is removed after the next read (`forget_again`).
        cx.background_executor()
            .spawn(async move { store.forget(&id) })
            .detach();
    }
}

/// Drops the envelopes that the person gave up and that `store` holds all the same, since they could not be removed at the press.
pub(super) fn forget_again(
    store: &dyn KeptStore,
    waiting: &[Signed<Envelope>],
    given_up: &[EnvelopeId],
) {
    for document in waiting {
        if given_up.contains(&document.body.id) {
            // One that cannot be removed now either is tried again at the next read.
            let _ = store.forget(&document.body.id);
        }
    }
}
