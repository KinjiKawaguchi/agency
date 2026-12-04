//! What the list area shows for each read state (`Inbox::list`).
use super::{InboxView, titles::failure_lines};
use desktop_components::{ReadMessage, skeleton_bar};
use desktop_inbox::{Failure, Group, List, Nothing};
use desktop_words::Words;
use gpui::{AnyElement, App, Div, div, prelude::*, px};
use gpui_component::{ActiveTheme, button::*};

pub(super) fn bar(width: f32, cx: &App) -> Div {
    skeleton_bar(px(width), cx.theme().muted_foreground.opacity(0.3))
}

pub(super) fn group_label(words: Words, group: Group) -> &'static str {
    match group {
        Group::Decision => words.decision(),
        Group::Question => words.question(),
        Group::Signature => words.signature(),
    }
}

/// The list's shape while nothing is known: group names and bars, no number.
fn loading(words: Words, cx: &App) -> Div {
    div()
        .debug_selector(|| "inbox-loading".into())
        .p_4()
        .flex()
        .flex_col()
        .gap_5()
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(words.loading()),
        )
        .children(Group::ALL.map(|group| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(group_label(words, group))
                .children((0..2).map(|_| {
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .py_2()
                        .child(bar(100., cx))
                        .child(bar(230., cx))
                        .child(bar(180., cx))
                }))
        }))
}

impl InboxView {
    pub(super) fn body(&self, cx: &mut Context<Self>) -> AnyElement {
        match self.inbox.list() {
            List::Loading => loading(self.words, cx).into_any_element(),
            List::Unreadable(failure) => div()
                .debug_selector(|| "inbox-unreadable".into())
                .child(self.failure(failure, "inbox-retry", cx))
                .into_any_element(),
            List::Read {
                rows,
                failure,
                rereading,
                counted,
                nothing,
                ..
            } => div()
                .flex()
                .flex_col()
                .when_some(failure, |el, failure| {
                    el.child(
                        div()
                            .debug_selector(|| "inbox-kept-failed".into())
                            .m_3()
                            .border_1()
                            .border_color(cx.theme().border)
                            .rounded_lg()
                            .child(self.failure(failure, "inbox-retry-kept", cx)),
                    )
                })
                .child(self.groups(&rows, counted, cx))
                .when(rereading, |el| {
                    el.child(
                        div()
                            .debug_selector(|| "inbox-rereading".into())
                            .p_4()
                            .child(bar(180., cx)),
                    )
                })
                .when_some(nothing, |el, nothing| el.child(self.nothing(nothing, cx)))
                .into_any_element(),
        }
    }

    /// A failed read in the app's words, with reading again by hand only.
    fn failure(&self, failure: Failure, id: &'static str, cx: &mut Context<Self>) -> ReadMessage {
        let (title, reason) = failure_lines(self.words, failure);
        ReadMessage::new(title)
            .when_some(reason, |message, reason| {
                message.description(
                    div()
                        .debug_selector(move || format!("inbox-reason-{failure:?}"))
                        .whitespace_normal()
                        .child(reason),
                )
            })
            .action(
                Button::new(id)
                    .debug_selector(move || id.into())
                    .label(self.words.retry())
                    .on_click(cx.listener(|this, _, _, cx| this.refresh(cx))),
            )
    }

    fn nothing(&self, nothing: Nothing, cx: &mut Context<Self>) -> Div {
        let words = self.words;
        let (selector, title, text) = match nothing {
            Nothing::Empty => ("inbox-empty", words.empty_title(), words.empty_text()),
            Nothing::NoMatch => (
                "inbox-no-match",
                words.no_match_title(),
                words.no_match_text(),
            ),
        };
        let message = ReadMessage::new(title)
            .leading(
                div()
                    .text_2xl()
                    .text_color(cx.theme().muted_foreground)
                    .child("○"),
            )
            .description(div().whitespace_normal().child(text))
            .when(nothing == Nothing::NoMatch, |message| {
                message.action(
                    Button::new("inbox-clear-conditions")
                        .debug_selector(|| "inbox-clear-conditions".into())
                        .label(words.no_match_clear())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.clear_filters(window, cx)),
                        ),
                )
            });
        div().debug_selector(move || selector.into()).child(message)
    }
}
