//! The bar that keeps deciding in reach while the box is out of view, and the sheet the bar opens: the box over the
//! page, as the web's `DecideBar` and `DecideSheet`. Under a sheet nothing of the page runs: the mouse reaches only the
//! sheet, and the keys that move through requests do nothing.
use super::InboxView;
use super::confirm::Signing;
use super::decide::BOX_INDEX;
use desktop_components::Prose;
use desktop_decide::{Deciding, Stage};
use desktop_inbox::{Primary, RequestDetail};
use gpui::{Bounds, Div, MouseButton, Window, black, div, prelude::*, px};
use gpui_component::{ActiveTheme, Disableable, button::*};

/// What is laid over the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sheet {
    /// The box to decide, opened from the bar.
    Decide,
    /// The decision said back before the key signs it; open exactly while the decision awaits the person's word.
    Confirm,
    /// The app's setting for the confirmation, opened from the heading.
    Settings,
}

impl InboxView {
    /// Whether any of the box is in the item's view. A child's bounds are where it was laid out, before the scroll, so
    /// the scroll's offset moves them to where they are drawn. Before the item has been laid out the box is taken to
    /// be in view, so that no bar flashes while it is being drawn.
    pub(super) fn is_box_in_view(&self) -> bool {
        self.item_scroll
            .bounds_for_item(BOX_INDEX)
            .is_none_or(|laid_out| {
                let drawn = Bounds::new(laid_out.origin + self.item_scroll.offset(), laid_out.size);
                self.item_scroll.bounds().intersects(&drawn)
            })
    }

    /// The bar over the posts: with something to decide with, a button that decides at once and one that opens the
    /// box to comment; before that, one that opens the box.
    pub(super) fn decide_bar(
        &self,
        detail: &RequestDetail<'_>,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let deciding = self.decisions.get(&detail.row.key)?;
        let is_held = matches!(deciding.stage(), Stage::Held);
        if !(is_held || matches!(deciding.stage(), Stage::Reviewing { .. }))
            || self.sheet.is_some()
            || self.is_box_in_view()
        {
            return None;
        }
        let actions = detail.actions(deciding.draft());
        let can_decide_here = matches!(self.signing, Signing::Ready(_)) && actions.is_primary_ready;
        let open = |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            this.open_sheet(window, cx);
        };
        let buttons = if can_decide_here {
            div()
                .flex()
                .gap_2()
                .child(
                    Button::new("decide-bar-primary")
                        .debug_selector(|| "decide-bar-primary".into())
                        .primary()
                        .label(self.primary_words(detail, deciding.draft()))
                        .disabled(is_held)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.send(desktop_decide::SendKind::Decide, cx);
                        })),
                )
                .when(actions.has_comment, |el| {
                    el.child(
                        Button::new("decide-bar-comment")
                            .debug_selector(|| "decide-bar-comment".into())
                            .label(self.words.bar_comment())
                            .disabled(is_held)
                            .on_click(
                                cx.listener(move |this, _, window, cx| open(this, window, cx)),
                            ),
                    )
                })
        } else {
            let label = match (actions.primary, actions.has_comment) {
                (Primary::Reply, _) => self.words.box_reply(),
                (_, true) => self.words.bar_decide_or_comment(),
                (_, false) => self.words.box_decide(),
            };
            div().flex().child(
                Button::new("decide-bar-open")
                    .debug_selector(|| "decide-bar-open".into())
                    .primary()
                    .label(label)
                    .disabled(is_held)
                    .on_click(cx.listener(move |this, _, window, cx| open(this, window, cx))),
            )
        };
        Some(
            buttons
                .debug_selector(|| "decide-bar".into())
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .p_3()
                .border_t_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().background),
        )
    }

    /// The box laid over the page, with the way to close it. None when no sheet is open.
    pub(super) fn decide_sheet(&self, is_wide: bool, cx: &mut Context<Self>) -> Option<Div> {
        let sheet = self.sheet?;
        if sheet == Sheet::Settings {
            let content = self.settings_card(cx);
            return Some(self.sheet_frame(
                "settings-sheet",
                self.words.settings_title(),
                content,
                true,
                is_wide,
                cx,
            ));
        }
        let key = self.inbox.selected()?.key.clone();
        let detail = self.request_detail(&key)?;
        let deciding = self.decisions.get(&key)?;
        let (title, content) = match (sheet, deciding.stage()) {
            (Sheet::Confirm, Stage::Confirming(prepared)) => (
                self.words.confirm_title(),
                self.confirmation(&detail, prepared, cx),
            ),
            _ => (self.words.bar_sheet(), self.editable(&detail, deciding, cx)),
        };
        let selector = match sheet {
            Sheet::Confirm => "confirm-sheet",
            _ => "decide-sheet",
        };
        let has_close = sheet == Sheet::Decide;
        Some(self.sheet_frame(selector, title, content, has_close, is_wide, cx))
    }

    /// The card over a backdrop that closes it when pressed, with its title and, when it has one, a close button.
    fn sheet_frame(
        &self,
        selector: &'static str,
        title: &'static str,
        content: Div,
        has_close: bool,
        is_wide: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let card = div()
            .id(selector)
            .debug_selector(move || selector.into())
            .max_h_full()
            .overflow_y_scroll()
            .occlude()
            .flex()
            .flex_col()
            .gap_3()
            .when(is_wide, |el| el.w(px(560.)))
            .when(!is_wide, |el| el.w_full())
            .p_4()
            .rounded_lg()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(Prose::new(title))
                    .when(has_close, |el| {
                        el.child(
                            Button::new("decide-sheet-close")
                                .debug_selector(|| "decide-sheet-close".into())
                                .ghost()
                                .label(self.words.bar_close())
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.close_sheet(window, cx)),
                                ),
                        )
                    }),
            )
            .child(content);
        div()
            .debug_selector(|| "decide-sheet-backdrop".into())
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .justify_center()
            .when(is_wide, |el| el.items_center())
            .when(!is_wide, |el| el.items_end())
            .p_4()
            .bg(black().opacity(0.4))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.close_sheet(window, cx)),
            )
            .child(card)
    }

    /// Opens the setting for the confirmation over the page.
    pub(super) fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sheet = Some(Sheet::Settings);
        window.focus(&self.focus);
        cx.notify();
    }

    /// Opens the box over the page, with the note ready to be written in.
    pub(super) fn open_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sheet = Some(Sheet::Decide);
        let handle = gpui::Focusable::focus_handle(self.note.read(cx), cx);
        window.focus(&handle);
        cx.notify();
    }

    /// Closes the sheet. Closing the confirmation is cancelling: nothing is signed or sent, and nothing is said.
    pub(super) fn close_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sheet == Some(Sheet::Confirm)
            && let Some(key) = self.inbox.selected().map(|row| row.key.clone())
        {
            self.decisions = self.decisions.step(&key, Deciding::cancel);
        }
        if self.sheet.take().is_some() {
            window.focus(&self.focus);
            cx.notify();
        }
    }

    /// The sheet is open only over a box that is still being written: a box held, sent or gone closes it, and the
    /// note on the page is what is left to read.
    pub(super) fn settle_sheet(&mut self, window: &mut Window) {
        let is_columned = window.viewport_size().width >= super::item::COLUMNED;
        let stage = self
            .inbox
            .selected()
            .and_then(|row| self.decisions.get(&row.key))
            .map(Deciding::stage);
        let holds_decide = self.sheet == Some(Sheet::Decide) && !is_columned;
        let settled = match stage {
            Some(Stage::Confirming(_)) => Some(Sheet::Confirm),
            Some(Stage::Reviewing { .. }) if holds_decide => Some(Sheet::Decide),
            _ if self.sheet == Some(Sheet::Settings) => Some(Sheet::Settings),
            _ => None,
        };
        if settled == Some(Sheet::Confirm) && self.sheet != settled {
            // The confirmation's keys are the page's: the note, which may still hold the focus, is behind it.
            window.focus(&self.focus);
        }
        if settled != Some(Sheet::Confirm) {
            self.is_skip_next_checked = false;
        }
        self.sheet = settled;
    }
}
