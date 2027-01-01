//! Where the open request is decided: the box that takes a decision, as the web's `DecideBox`
//! (`web/src/pages/inbox/ui/decide/DecideBox.tsx`), under the request's head and above its posts. The options and the words are
//! drawn and written wherever the app is; the buttons are drawn only where a key can sign, and where none can the
//! reason stands in their place.
use super::InboxView;
use super::confirm::Signing;
use crate::pair::AddThisApp;
use agency_proto::{Envelope, EnvelopeId, Id, Signed};
use desktop_client::decision_log::LoggedState;
use desktop_components::Prose;
use desktop_decide::{Deciding, Draft, Notice, SendKind, Stage};
use desktop_inbox::{
    Decisions, Detail, ItemKey, Primary, RequestDetail, characters_over, utc_text,
};
use desktop_words::integer;
use gpui::{App, Div, KeyBinding, SharedString, Window, actions, div, prelude::*, px};
use gpui_component::{ActiveTheme, Disableable, Sizable, button::*, input::Input};

actions!(inbox, [SendByKey]);

/// Where the box stands among the item's children, after its head: the bar tells by it whether the box is in view.
pub(super) const BOX_INDEX: usize = 1;

/// The key context of the inbox page, which the note's own context sits inside.
pub(super) const KEY_CONTEXT: &str = "Inbox";

/// Ctrl or Command with Enter sends the open request's decision, on any platform as the web's does. In the note the
/// binding is made over the note's own (a new line), so that the key sends and adds no line to what is written.
pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys(["ctrl-enter", "cmd-enter"].into_iter().flat_map(|keys| {
        ["Input", KEY_CONTEXT].map(|context| KeyBinding::new(keys, SendByKey, Some(context)))
    }));
}

impl InboxView {
    /// The place to decide for a request this person decides here, or nothing for one they only read.
    pub(super) fn decide_box(
        &self,
        detail: &RequestDetail<'_>,
        is_columned: bool,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if detail.row.decision == Some(LoggedState::Queued) {
            // The node has a decision of this account on its way, made here or elsewhere: there is nothing to decide.
            return Some(
                div()
                    .debug_selector(|| "decide-queued".into())
                    .child(self.words.sending()),
            );
        }
        let deciding = self.decisions.get(&detail.row.key)?;
        if self.sheet.is_some() && is_columned {
            // The column keeps its place behind the confirmation; the posts do not move.
            return Some(div());
        }
        if self.sheet.is_some() {
            // The sheet holds the box, and one note is drawn once: the page keeps the box's place.
            let height = self
                .item_scroll
                .bounds_for_item(BOX_INDEX)
                .map_or(px(0.), |bounds| bounds.size.height);
            return Some(div().h(height));
        }
        match deciding.stage() {
            Stage::Reviewing { .. } | Stage::Held | Stage::Confirming(_) => {
                Some(self.editable(detail, deciding, cx))
            }
            Stage::Gone | Stage::Sent { .. } => None,
            Stage::Kept(document) => Some(self.kept(detail, document, cx)),
            _ => Some(
                div()
                    .debug_selector(|| "decide-in-flight".into())
                    .child(self.words.sending()),
            ),
        }
    }

    pub(super) fn editable(
        &self,
        detail: &RequestDetail<'_>,
        deciding: &Deciding,
        cx: &mut Context<Self>,
    ) -> Div {
        let key = detail.row.key.clone();
        let draft = deciding.draft();
        let is_held = matches!(deciding.stage(), Stage::Held);
        let actions = detail.actions(draft);
        let options = &detail.request.options;
        let over = characters_over(&draft.text);
        let author = detail
            .row
            .author_label
            .as_deref()
            .unwrap_or(&detail.request.from);
        let label = if options.is_empty() {
            self.words.note_label_open().to_owned()
        } else if actions.primary == Primary::Reply {
            self.words.box_reply_label().to_owned()
        } else {
            self.words.comment_label(author)
        };
        div()
            .debug_selector(|| "decide-box".into())
            .flex()
            .flex_col()
            .gap_3()
            .when(is_held, |el| el.child(self.held_note(&key, cx)))
            .when_some(team_refusal(detail), |el, reason| {
                el.child(
                    div()
                        .debug_selector(|| "decide-refused-by-team".into())
                        .text_color(crate::colors::attention_text(cx.theme()))
                        .child(Prose::new(self.words.team_refused(reason))),
                )
            })
            .when(!options.is_empty(), |el| {
                el.child(self.options(detail, draft, cx))
            })
            .child(
                div()
                    .text_color(cx.theme().muted_foreground)
                    .child(Prose::new(label)),
            )
            .child(Input::new(&self.note))
            .when(over > 0, |el| {
                el.child(
                    div()
                        .debug_selector(|| "decide-over".into())
                        .text_color(crate::colors::attention_text(cx.theme()))
                        .child(Prose::new(
                            self.words
                                .over_limit(&integer(desktop_inbox::MAX_TEXT), &integer(over)),
                        )),
                )
            })
            .children(self.notice_line(&detail.row.key, deciding, cx))
            .child(self.where_it_signs(&detail.row.key, cx, |this, cx| {
                this.buttons(detail, draft, is_held, cx)
            }))
    }

    fn options(&self, detail: &RequestDetail<'_>, draft: &Draft, cx: &mut Context<Self>) -> Div {
        div()
            .debug_selector(|| "decide-options".into())
            .flex()
            .flex_col()
            .gap_2()
            .children(
                detail
                    .request
                    .options
                    .iter()
                    .enumerate()
                    .map(|(index, option)| {
                        let is_picked = draft.choice.as_deref() == Some(option.key.as_str());
                        div()
                            .id(SharedString::from(format!("decide-option-{}", index + 1)))
                            .debug_selector(move || format!("decide-option-{}", index + 1))
                            .flex()
                            .gap_3()
                            .p_2()
                            .rounded_md()
                            .border_1()
                            .border_color(if is_picked {
                                cx.theme().primary
                            } else {
                                cx.theme().border
                            })
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| this.pick(index, cx)))
                            .child(
                                div()
                                    .text_color(cx.theme().muted_foreground)
                                    .child((index + 1).to_string()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .child(Prose::new(option.text.clone())),
                                            )
                                            .when(option.is_recommended, |el| {
                                                el.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(self.words.option_recommended()),
                                                )
                                            }),
                                    )
                                    .children(option.detail.clone().map(|text| {
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(Prose::new(text))
                                    })),
                            )
                    }),
            )
    }

    /// What the primary button says: what is asked for, with the option picked when one is.
    pub(super) fn primary_words(&self, detail: &RequestDetail<'_>, draft: &Draft) -> String {
        let chosen = detail
            .request
            .options
            .iter()
            .find(|option| draft.choice.as_deref() == Some(option.key.as_str()));
        match (chosen, detail.actions(draft).primary) {
            (None, Primary::Decide) => self.words.box_decide().to_owned(),
            (None, Primary::Reply) => self.words.box_reply().to_owned(),
            (Some(option), Primary::Decide) => self.words.decide_with(&option.text),
            (Some(option), Primary::Reply) => self.words.reply_with(&option.text),
        }
    }

    fn buttons(
        &self,
        detail: &RequestDetail<'_>,
        draft: &Draft,
        is_held: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let actions = detail.actions(draft);
        let primary = self.primary_words(detail, draft);
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("decide-primary")
                            .debug_selector(|| "decide-primary".into())
                            .primary()
                            .label(primary)
                            .disabled(is_held || !actions.is_primary_ready)
                            .on_click(
                                cx.listener(|this, _, _, cx| this.send(SendKind::Decide, cx)),
                            ),
                    )
                    .when(actions.has_comment, |el| {
                        el.child(
                            Button::new("decide-comment")
                                .debug_selector(|| "decide-comment".into())
                                .label(self.words.box_comment())
                                .disabled(is_held || !actions.is_comment_ready)
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.send(SendKind::Comment, cx)),
                                ),
                        )
                    }),
            )
            .when(
                actions.primary == Primary::Decide
                    && !detail.request.options.is_empty()
                    && draft.choice.is_none(),
                |el| {
                    el.child(
                        div()
                            .debug_selector(|| "decide-need-option".into())
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(Prose::new(self.words.box_need_option())),
                    )
                },
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(Prose::new(self.words.box_keys())),
            )
    }

    fn held_note(&self, key: &ItemKey, cx: &mut Context<Self>) -> Div {
        let key = key.clone();
        div()
            .debug_selector(|| "decide-held".into())
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                // Shrinks to the row, so that the sentence wraps inside it instead of running past the column.
                div()
                    .debug_selector(|| "decide-held-text".into())
                    .min_w_0()
                    .max_w_full()
                    .child(Prose::new(self.words.explanation_changed())),
            )
            .child(
                Button::new("decide-held-read")
                    .debug_selector(|| "decide-held-read".into())
                    .small()
                    .label(self.words.explanation_read())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.decisions = this.decisions.step(&key, Deciding::read_explanation);
                        cx.notify();
                    })),
            )
    }

    /// A decision that is signed and has no final answer: what it says, that the node may have it, and the button that
    /// sends the same one again, or that decides anew where it cannot be sent again. Nothing of it can be changed.
    fn kept(
        &self,
        detail: &RequestDetail<'_>,
        document: &Signed<Envelope>,
        cx: &mut Context<Self>,
    ) -> Div {
        let payload = &document.body.payload;
        // The request may have been rewritten since it was signed: an option that is gone is named by its key.
        let chose = payload.choice.as_deref().map(|key| {
            let option = detail
                .request
                .options
                .iter()
                .find(|option| option.key == key);
            self.words
                .confirm_chose(option.map_or(key, |option| option.text.as_str()))
        });
        let signed = div()
            .debug_selector(|| "decide-kept".into())
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .child(Prose::new(chose.unwrap_or_else(|| {
                self.words.confirm_comment_only().to_owned()
            })))
            .when(!payload.text.is_empty(), |el| {
                el.child(
                    div()
                        .debug_selector(|| "decide-kept-note".into())
                        .child(Prose::new(self.words.confirm_note(&payload.text))),
                )
            });
        if self.is_ended(&detail.row.key) {
            let is_comment = self
                .decisions
                .get(&detail.row.key)
                .is_some_and(Deciding::keeps_comment);
            return signed.child(self.ended(is_comment, cx));
        }
        signed
            .child(
                div()
                    .text_color(crate::colors::attention_text(cx.theme()))
                    .child(Prose::new(self.words.decision_not_known())),
            )
            .child(self.where_it_signs(&detail.row.key, cx, |this, cx| {
                div().child(
                    Button::new("decide-send-again")
                        .debug_selector(|| "decide-send-again".into())
                        .primary()
                        .label(this.words.kept_send_again())
                        .on_click(cx.listener(|this, _, _, cx| this.send_again(cx))),
                )
            }))
    }

    /// `buttons` where this app's key can sign for the request `key`, and why there are none where it cannot.
    fn where_it_signs(
        &self,
        key: &ItemKey,
        cx: &mut Context<Self>,
        buttons: impl FnOnce(&Self, &mut Context<Self>) -> Div,
    ) -> Div {
        match &self.signing {
            Signing::Unavailable => self.cannot_sign(cx),
            Signing::Ready(_) if self.ready_for(key).is_some() => buttons(self, cx),
            Signing::NotAdded | Signing::Ready(_) => self.not_added(key, cx),
        }
    }

    /// Why the last send made nothing, when it is to be said. Where the request's org does not list this app, the button that
    /// opens the page for it stands under the reason; a box with no key has that button in the place of its own.
    fn notice_line(
        &self,
        key: &ItemKey,
        deciding: &Deciding,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let Stage::Reviewing {
            notice: Some(notice),
        } = deciding.stage()
        else {
            return None;
        };
        let words = self.notice_words(*notice)?;
        let offers_page = *notice == Notice::DeviceNotAccepted && self.ready_for(key).is_some();
        Some(
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap_2()
                .child(
                    div()
                        .debug_selector(|| "decide-notice".into())
                        .text_color(crate::colors::attention_text(cx.theme()))
                        .child(Prose::new(words)),
                )
                .when(offers_page, |el| el.child(self.add_button(key, cx))),
        )
    }

    /// Opens the page where this app asks to be added, for the org of the request `key`.
    fn add_button(&self, key: &ItemKey, cx: &mut Context<Self>) -> Button {
        let refused_by = Id::parse(&key.org().org).ok();
        Button::new("decide-add")
            .debug_selector(|| "decide-add".into())
            .primary()
            .label(self.words.pairing_ask())
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(AddThisApp {
                    refused_by: refused_by.clone(),
                });
            }))
    }

    /// The app is not added for the request `key`: what to do, with the button that opens the page for it.
    fn not_added(&self, key: &ItemKey, cx: &mut Context<Self>) -> Div {
        div()
            .debug_selector(|| "decide-not-added".into())
            .flex()
            .flex_col()
            .items_start()
            .gap_2()
            .p_3()
            .rounded_md()
            .bg(cx.theme().muted)
            .whitespace_normal()
            .child(Prose::new(self.words.pairing_entry_decide()))
            .child(self.add_button(key, cx))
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

    /// The person pressed the option at `index` (the number key's, counted from 0): it is picked, or let go of when it
    /// is the one picked. Only while the box is open does a press change the draft (`Deciding::edit`), so a decision
    /// that has been sent for confirmation or signing is not taken back by it.
    pub(super) fn pick(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(key) = self.inbox.selected().map(|row| row.key.clone()) else {
            return;
        };
        let Some(option) = self
            .request_detail(&key)
            .and_then(|detail| detail.request.options.get(index).cloned())
        else {
            return;
        };
        self.decisions = self.decisions.step(&key, |deciding| {
            let draft = deciding.draft().after_press(&option.key);
            deciding.edit(draft)
        });
        cx.notify();
    }

    /// Ctrl or Command with Enter: the primary button's send, when it could be pressed.
    pub(super) fn send_by_key(&mut self, _: &SendByKey, _: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = self.inbox.selected().map(|row| row.key.clone()) else {
            return;
        };
        if self.ready_for(&key).is_none() {
            return;
        }
        let is_ready = self
            .decisions
            .get(&key)
            .zip(self.request_detail(&key))
            .is_some_and(|(deciding, detail)| detail.actions(deciding.draft()).is_primary_ready);
        if is_ready {
            self.send(SendKind::Decide, cx);
        }
    }

    pub(super) fn request_detail(&self, key: &ItemKey) -> Option<RequestDetail<'_>> {
        match self.inbox.data()?.detail(key)? {
            Detail::Request(detail) => Some(detail),
            Detail::RootChange(_) => None,
        }
    }

    /// The words the open request's box holds.
    fn open_words(&self) -> Option<String> {
        let key = &self.inbox.selected()?.key;
        let deciding = self.decisions.get(key)?;
        Some(deciding.draft().text.clone())
    }

    /// Takes `decisions` for the boxes. Words of the open box that change other than by typing (a decision kept from
    /// before takes it, or gives back what was set aside) are shown in the note at the next drawing.
    pub(super) fn take_decisions(&mut self, decisions: Decisions) {
        let before = self.open_words();
        self.decisions = decisions;
        self.is_note_stale |= self.open_words() != before;
    }

    /// Writes the open box's words into the note where they changed under it.
    pub(super) fn show_box_words(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.is_note_stale) {
            let words = self.open_words().unwrap_or_default();
            self.note
                .update(cx, |input, cx| input.set_value(words, window, cx));
        }
    }

    /// What the person wrote in the note is the open request's draft.
    pub(super) fn write_note(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.inbox.selected().map(|row| row.key.clone()) else {
            return;
        };
        let text = self.note.read(cx).value().to_string();
        self.decisions = self.decisions.step(&key, |deciding| {
            let draft = Draft {
                text,
                ..deciding.draft().clone()
            };
            deciding.edit(draft)
        });
        cx.notify();
    }

    /// The person pressed a send button of the open request: the decision is prepared for the key that signs.
    pub(super) fn send(&mut self, kind: SendKind, cx: &mut Context<Self>) {
        let Some(key) = self.inbox.selected().map(|row| row.key.clone()) else {
            return;
        };
        let Some(signer) = self.ready_for(&key).map(|ready| ready.signer.clone()) else {
            return;
        };
        let mut bytes = [0_u8; 16];
        if getrandom::fill(&mut bytes).is_err() {
            return;
        }
        let id_at = (EnvelopeId::from_bytes(bytes), utc_text((self.clock)()));
        let confirmation = self.confirmation;
        self.decisions = self.decisions.step(&key, |deciding| {
            deciding.send(kind, confirmation, &signer, id_at)
        });
        // With the setting off no confirmation is asked, and the decision goes straight to the key.
        let is_prepared = self
            .decisions
            .get(&key)
            .is_some_and(|deciding| matches!(deciding.stage(), Stage::Prepared(_)));
        if is_prepared {
            self.confirm_send(cx);
        }
        cx.notify();
    }
}

/// Why the team refused the account's newest decision for the request, when it did.
fn team_refusal<'a>(detail: &'a RequestDetail<'_>) -> Option<&'a str> {
    match &detail.row.decision {
        Some(LoggedState::Refused { message }) => Some(message),
        _ => None,
    }
}
