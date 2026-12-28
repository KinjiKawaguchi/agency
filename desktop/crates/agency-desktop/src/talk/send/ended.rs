//! A message that the node may have and that this app cannot send again, since the org no longer lists the key that signed it: what
//! the box says of it. The button beside it gives the message up and leaves the words in the field (`write_again`).
use super::{ComposerView, TalkSigning};
use crate::ended::{Names, line_with_mark, reason};
use gpui::{Context, Div, div, prelude::*};

const NAMES: Names = Names {
    line: "composer-ended",
    mark: "composer-why",
    reason: "composer-ended-why",
};

impl ComposerView {
    /// Whether the message of the last send waits to be sent again while the app signs for the org with a key that may not do it, as
    /// a list said that was read for that key. With no list the message may still go again, so nothing has ended.
    pub(crate) fn is_ended(&self) -> bool {
        matches!(self.signing, TalkSigning::Ready(_))
            && self.sending.can_retry()
            && self.is_signer_listed.is_some()
            && !self.may_send_again()
    }

    /// The line with the ⓘ, and the reason once it is opened.
    pub(super) fn ended_note(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(line_with_mark(
                &NAMES,
                self.words.message_not_known(),
                cx.listener(|this, _, _, cx| this.press_why(cx)),
            ))
            .children(reason(
                &NAMES,
                self.words.message_ended_why(),
                self.is_why_open,
                cx,
            ))
    }

    /// The person pressed the ⓘ, which opens or closes the reason.
    pub(super) fn press_why(&mut self, cx: &mut Context<Self>) {
        self.is_why_open = !self.is_why_open;
        cx.notify();
    }
}
