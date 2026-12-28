//! A kept decision that this app cannot send again, since the request's org no longer lists the key that signed it: what the box says
//! of it, and the press that gives it up and opens the box again.
use super::InboxView;
use crate::ended::{Names, line_with_mark, reason};
use gpui::{Context, Div, div, prelude::*};
use gpui_component::button::*;

const NAMES: Names = Names {
    line: "decide-ended",
    mark: "decide-why",
    reason: "decide-ended-why",
};

impl InboxView {
    /// The line with the ⓘ, the reason once it is opened, and the button that opens the box again.
    pub(super) fn ended(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .child(line_with_mark(
                &NAMES,
                self.words.decision_not_known(),
                cx.listener(|this, _, _, cx| this.press_why(cx)),
            ))
            .children(reason(
                &NAMES,
                self.words.decision_ended_why(),
                self.opened.is_why_open,
                cx,
            ))
            .child(
                Button::new("decide-anew")
                    .debug_selector(|| "decide-anew".into())
                    .primary()
                    .label(self.words.decide_anew())
                    .on_click(cx.listener(|this, _, _, cx| this.decide_anew(cx))),
            )
    }

    /// The person pressed the ⓘ, which opens or closes the reason.
    fn press_why(&mut self, cx: &mut Context<Self>) {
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
        let mut given_up = None;
        let decisions = self.decisions.step(&key, |deciding| {
            let (deciding, id) = deciding.decide_anew();
            given_up = id;
            deciding
        });
        self.take_decisions(decisions);
        cx.notify();
        let Some(id) = given_up else {
            return;
        };
        self.given_up = [self.given_up.as_slice(), std::slice::from_ref(&id)].concat();
        let store = self.kept_store.clone();
        // The folder may be held for a while by another writer. A file that stays is shown again at the next start.
        cx.background_executor()
            .spawn(async move { store.forget(&id) })
            .detach();
    }
}
