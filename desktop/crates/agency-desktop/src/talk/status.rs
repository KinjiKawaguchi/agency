//! What the page says while the list is read and when it could not be.
use super::TalkView;
use desktop_components::{Prose, ReadMessage, skeleton_bar};
use desktop_inbox::Failure;
use desktop_words::Words;
use gpui::{Div, div, prelude::*, px};
use gpui_component::{ActiveTheme, button::*};

/// A failed read in the app's words, never the node's own text. An app or node too old for the other is told with the
/// startup notice's words.
pub(super) fn failure_line(words: Words, failure: Failure) -> &'static str {
    match failure {
        Failure::Unreachable => words.app_unreachable(),
        Failure::Refused => words.app_refused(),
        Failure::Other => words.app_could_not_answer(),
        Failure::UpdateApp => words.update_app(),
        Failure::UpdateNode => words.update_node(),
    }
}

impl TalkView {
    /// The list's shape while nothing is known: bars only. No agent, group or number is drawn before the node has
    /// answered.
    pub(super) fn loading(&self, cx: &mut Context<Self>) -> Div {
        let bar = |width: f32| skeleton_bar(px(width), cx.theme().muted_foreground.opacity(0.3));
        div()
            .debug_selector(|| "talk-loading".into())
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(bar(120.))
            .children((0..3).map(|_| {
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .py_2()
                    .child(bar(110.))
                    .child(bar(240.))
            }))
    }

    pub(super) fn failed(&self, failure: Failure, cx: &mut Context<Self>) -> Div {
        div().debug_selector(|| "talk-failed".into()).child(
            ReadMessage::new(Prose::new(failure_line(self.words, failure))).action(
                Button::new("talk-read-again")
                    .debug_selector(|| "talk-read-again".into())
                    .label(self.words.talk_read_again())
                    .on_click(cx.listener(|this, _, _, cx| this.refresh(cx))),
            ),
        )
    }
}
