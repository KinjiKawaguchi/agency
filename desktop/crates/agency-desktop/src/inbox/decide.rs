//! Where the open request is decided: the box that takes a decision, or the reason there is none. Placed under the
//! request's head and above its posts, as the web's `DecideBox` (`web/src/desk/inbox/InboxItem.tsx`).
use super::InboxView;
use desktop_components::Prose;
use desktop_inbox::RequestDetail;
use gpui::{Div, div, prelude::*};
use gpui_component::ActiveTheme;

/// What the app can sign a decision with on this machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signing {
    /// No key provider that is qualified to sign is on this machine, so the app shows no button that cannot work
    /// and says why (`docs/desktop-signing.md`).
    Unavailable,
}

impl InboxView {
    /// The place to decide for a request this person decides here, or nothing for one they only read.
    pub(super) fn decide_box(&self, detail: &RequestDetail<'_>, cx: &Context<Self>) -> Option<Div> {
        detail.decidable()?;
        Some(match self.signing {
            Signing::Unavailable => self.cannot_sign(cx),
        })
    }

    fn cannot_sign(&self, cx: &Context<Self>) -> Div {
        div()
            .debug_selector(|| "decide-unavailable".into())
            .p_3()
            .rounded_md()
            .bg(cx.theme().muted)
            .text_color(cx.theme().muted_foreground)
            .whitespace_normal()
            .child(Prose::new(self.words.signing_unavailable()))
    }
}
