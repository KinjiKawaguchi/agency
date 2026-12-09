//! The setting for the confirmation before a decision is signed and sent: the checkbox in the confirmation that turns
//! it off, and the switch in the settings sheet that turns it back on. The setting is the person's and outlives the
//! run, so it is kept through `Preferences`; the write is not waited for.
use super::InboxView;
use crate::preferences::Preferences;
use desktop_components::Prose;
use desktop_decide::Confirmation;
use gpui::{Div, Stateful, div, prelude::*};
use gpui_component::{ActiveTheme, checkbox::Checkbox, switch::Switch};
use std::sync::Arc;

impl InboxView {
    /// Reads the setting from where the person's choices are kept, and keeps what changes there.
    pub(super) fn use_preferences(&mut self, preferences: Arc<dyn Preferences>) {
        self.confirmation = preferences.confirmation();
        self.preferences = preferences;
    }

    /// Changes the setting now and keeps it; a write that fails leaves the setting changed for this run.
    pub(super) fn set_confirmation(&mut self, confirmation: Confirmation, cx: &mut Context<Self>) {
        self.confirmation = confirmation;
        let preferences = self.preferences.clone();
        cx.background_executor()
            .spawn(async move {
                if let Err(error) = preferences.set_confirmation(confirmation) {
                    log::warn!("the confirmation setting was not kept: {}", error.kind());
                }
            })
            .detach();
        cx.notify();
    }

    /// "Do not ask again", under the hint of the confirmation: it takes effect when the decision is sent.
    pub(super) fn skip_next_row(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id("confirm-skip")
            .debug_selector(|| "confirm-skip".into())
            .flex()
            .items_start()
            .gap_2()
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.is_skip_next_checked = !this.is_skip_next_checked;
                cx.notify();
            }))
            .child(Checkbox::new("confirm-skip-box").checked(self.is_skip_next_checked))
            .child(div().text_sm().child(Prose::new(self.words.confirm_skip())))
    }

    /// The settings sheet's one row: whether a confirmation comes before deciding, what each answer means, and the
    /// hint that the decision cannot be taken back.
    pub(super) fn settings_card(&self, cx: &mut Context<Self>) -> Div {
        let is_asked = self.confirmation == Confirmation::Ask;
        let note = if is_asked {
            self.words.settings_on_note()
        } else {
            self.words.settings_off_note()
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .id("settings-confirm")
                    .debug_selector(|| "settings-confirm".into())
                    .flex()
                    .items_start()
                    .gap_3()
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        let next = match this.confirmation {
                            Confirmation::Ask => Confirmation::Skip,
                            Confirmation::Skip => Confirmation::Ask,
                        };
                        this.set_confirmation(next, cx);
                    }))
                    .child(Switch::new("settings-confirm-switch").checked(is_asked))
                    .child(
                        // Takes the row's width left of the switch, so that the note measures to it and its lines
                        // have the room they need under the label.
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child(Prose::new(self.words.settings_label())),
                            )
                            .child(
                                div()
                                    .debug_selector(|| "settings-note".into())
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(Prose::new(note)),
                            ),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "settings-hint".into())
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(Prose::new(self.words.settings_hint())),
            )
    }
}
