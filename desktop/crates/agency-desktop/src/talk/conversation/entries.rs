//! The notes above a thread and its entries: the account's messages with where each stands, the agent's replies and
//! the replies held back. Every text is drawn as plain printable text, lines kept.
use super::ConversationView;
use desktop_client::talk::{AgentState, Conversation, Entry, MessageState};
use desktop_components::Prose;
use desktop_inbox::utc_millis;
use desktop_talk::{
    SentMessage, SentMessages, message_line, message_line_words, refusal_of, refusal_sentence,
};
use gpui::{AnyElement, Div, FontWeight, div, prelude::*};
use gpui_component::{ActiveTheme, button::*};

fn system_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

impl ConversationView {
    /// What is said above the thread: the agent is away, and the last read failed (what is shown is older).
    pub(super) fn notes(&self, conversation: &Conversation, cx: &Context<Self>) -> Vec<Div> {
        let words = self.words;
        let mut notes = Vec::new();
        if conversation.state == Some(AgentState::Away) {
            notes.push(
                div()
                    .debug_selector(|| "conversation-away".into())
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(Prose::new(words.talk_away_title(&conversation.label))),
                    )
                    .child(Prose::new(words.talk_away())),
            );
        }
        if self.failure.is_some() {
            notes.push(
                div()
                    .debug_selector(|| "conversation-stale".into())
                    .text_color(cx.theme().muted_foreground)
                    .child(Prose::new(words.talk_read_failed())),
            );
        }
        notes
    }

    /// The messages the node took whose copies `conversation` does not hold: they are drawn after its entries.
    pub(super) fn sent_messages(
        &self,
        conversation: &Conversation,
        cx: &Context<Self>,
    ) -> SentMessages {
        self.composer
            .as_ref()
            .map_or_else(SentMessages::new, |composer| {
                composer.read(cx).sent().awaiting(&conversation.entries)
            })
    }

    /// The thread: the earlier ones folded away, or what is not read yet, or that nothing is written.
    pub(super) fn body(
        &self,
        conversation: &Conversation,
        hidden: usize,
        shown: &[Entry],
        sent: &SentMessages,
        cx: &Context<Self>,
    ) -> AnyElement {
        let words = self.words;
        let muted = cx.theme().muted_foreground;
        if conversation.read_at.is_none() {
            // Not read from the team's node yet: it is being read, which is not "no messages".
            return div()
                .debug_selector(|| "conversation-reading".into())
                .text_color(muted)
                .child(Prose::new(words.talk_reading()))
                .into_any_element();
        }
        if conversation.entries.is_empty() && sent.is_empty() {
            return div()
                .debug_selector(|| "conversation-empty".into())
                .text_color(muted)
                .child(Prose::new(words.talk_nothing_written()))
                .into_any_element();
        }
        let now = system_millis();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .when(hidden > 0, |thread| {
                thread.child(
                    div()
                        .debug_selector(|| "conversation-fold".into())
                        .flex()
                        .gap_2()
                        .child(
                            Button::new("conversation-earlier")
                                .debug_selector(|| "conversation-earlier".into())
                                .label(words.talk_earlier(&desktop_words::integer(hidden)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.is_all_shown = true;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("conversation-first")
                                .debug_selector(|| "conversation-first".into())
                                .ghost()
                                .label(words.talk_to_first())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.is_all_shown = true;
                                    this.scroll
                                        .set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
                                    cx.notify();
                                })),
                        ),
                )
            })
            .children(
                shown
                    .iter()
                    .enumerate()
                    .map(|(index, entry)| self.entry(index, conversation, entry, now, cx)),
            )
            .children(
                sent.as_slice().iter().enumerate().map(|(offset, message)| {
                    self.sent_entry(shown.len() + offset, message, now, cx)
                }),
            )
            .into_any_element()
    }

    /// The head of an entry: who wrote it and when (nothing of when for a time the node did not give in its one form).
    fn entry_head(&self, index: usize, who: String, at: &str, now: i64, cx: &Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        div()
            .flex()
            .gap_2()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(Prose::new(who)),
            )
            .when_some(utc_millis(at), |head, at| {
                head.child(
                    div()
                        .debug_selector(move || format!("entry-{index}-time"))
                        .text_xs()
                        .text_color(muted)
                        .child(self.words.ago(now - at)),
                )
            })
    }

    fn entry(
        &self,
        index: usize,
        conversation: &Conversation,
        entry: &Entry,
        now: i64,
        cx: &Context<Self>,
    ) -> Div {
        let words = self.words;
        let muted = cx.theme().muted_foreground;
        let base = div()
            .debug_selector(move || format!("entry-{index}"))
            .flex()
            .flex_col()
            .gap_1();
        match entry {
            Entry::Message {
                at,
                text,
                state,
                reason,
                ..
            } => {
                let status = message_line(conversation, entry, now)
                    .map(|line| message_line_words(line, &conversation.label, words));
                base.child(self.entry_head(index, words.talk_you_wrote().to_owned(), at, now, cx))
                    .child(
                        div()
                            .debug_selector(move || format!("entry-{index}-text"))
                            .child(Prose::new(text.clone())),
                    )
                    .when_some(status, |entry, status| {
                        entry.child(
                            div()
                                .debug_selector(move || format!("entry-{index}-status"))
                                .text_xs()
                                .text_color(muted)
                                .child(Prose::new(status)),
                        )
                    })
                    .when(
                        matches!(state, MessageState::Expired | MessageState::Refused),
                        |entry| {
                            let refusal = if *state == MessageState::Expired {
                                desktop_talk::Refusal::Expired
                            } else {
                                refusal_of(reason.as_deref())
                            };
                            entry.child(self.refusal(index, refusal, cx))
                        },
                    )
            }
            Entry::Held { at, .. } => base
                .child(self.entry_head(
                    index,
                    words.talk_reply_from(&conversation.label),
                    at,
                    now,
                    cx,
                ))
                .child(
                    // A reply held back is drawn by the page, never by the agent's words.
                    div()
                        .debug_selector(move || format!("entry-{index}-held"))
                        .text_color(muted)
                        .child(Prose::new(words.talk_held())),
                ),
            Entry::Reply {
                at,
                text,
                is_written_again,
                ..
            } => base
                .child(
                    self.entry_head(
                        index,
                        words.talk_reply_from(&conversation.label),
                        at,
                        now,
                        cx,
                    )
                    .when(*is_written_again, |head| {
                        head.child(
                            div()
                                .debug_selector(move || format!("entry-{index}-again"))
                                .text_xs()
                                .text_color(muted)
                                .child(words.talk_written_again()),
                        )
                    }),
                )
                .child(
                    div()
                        .debug_selector(move || format!("entry-{index}-text"))
                        .child(Prose::new(text.clone())),
                ),
        }
    }

    /// A message the node took, drawn where it was written from until its copy is read: it says it is being sent, and
    /// the copy takes its place in the thread, with the line the node's state gives it.
    fn sent_entry(&self, index: usize, message: &SentMessage, now: i64, cx: &Context<Self>) -> Div {
        let words = self.words;
        div()
            .debug_selector(move || format!("entry-{index}"))
            .flex()
            .flex_col()
            .gap_1()
            .child(self.entry_head(
                index,
                words.talk_you_wrote().to_owned(),
                &message.at,
                now,
                cx,
            ))
            .child(
                div()
                    .debug_selector(move || format!("entry-{index}-text"))
                    .child(Prose::new(message.text.clone())),
            )
            .child(
                div()
                    .debug_selector(move || format!("entry-{index}-sending"))
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(Prose::new(words.sending())),
            )
    }

    /// The line under a message that did not arrive: that it was not delivered and why, in the app's words.
    fn refusal(&self, index: usize, refusal: desktop_talk::Refusal, cx: &Context<Self>) -> Div {
        div()
            .debug_selector(move || format!("entry-{index}-refusal-{refusal:?}"))
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(Prose::new(format!(
                "{}{}",
                self.words.refusal_lead(),
                refusal_sentence(refusal, self.words)
            )))
    }
}
