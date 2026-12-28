//! The steps of the chat's box that a hosted capture takes for the person (`capture_ended`).
use super::ComposerView;
use gpui::{Context, Window};

impl ComposerView {
    /// `text` is written in the box and sent.
    pub(in crate::talk) fn write_and_send(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.input.update(cx, |input, cx| {
            input.set_value(text.to_owned(), window, cx);
        });
        self.press_send(window, cx);
    }

    /// Whether the message is signed and its post got no answer.
    pub(in crate::talk) fn has_no_answer(&self) -> bool {
        self.sending.can_retry()
    }

    pub(in crate::talk) fn open_why(&mut self, cx: &mut Context<Self>) {
        self.press_why(cx);
    }
}
