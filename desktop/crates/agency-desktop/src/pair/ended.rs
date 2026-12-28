//! What the page draws of a request that ended: the line, the reason behind the ⓘ beside it (`crate::ended`), and the button that asks
//! again. The node decides that a request ended (`Pairing::checked`); nothing is asked until the person presses the button.
use super::PairView;
use crate::ended::{Names, line_with_mark, plain_line, reason};
use desktop_pairing::Screen;
use gpui::{Context, Div, div, prelude::*};
use gpui_component::{Disableable, button::*};

const NAMES: Names = Names {
    line: "pair-state",
    mark: "pair-why",
    reason: "pair-ended-why",
};

impl PairView {
    /// The line that says where the page stands, with the ⓘ beside it where a request ended.
    pub(super) fn state_block(&self, cx: &mut Context<Self>) -> Div {
        let line = self.state_line();
        let Screen::Ended { .. } = self.screen else {
            return plain_line(&NAMES, line);
        };
        line_with_mark(
            &NAMES,
            line,
            cx.listener(|this, _, _, cx| this.press_why(cx)),
        )
    }

    /// The person pressed the ⓘ, which opens or closes the reason.
    pub(super) fn press_why(&mut self, cx: &mut Context<Self>) {
        self.is_why_open = !self.is_why_open;
        cx.notify();
    }

    /// The reason, once it is opened.
    pub(super) fn why_block(&self, cx: &mut Context<Self>) -> Div {
        div().children(reason(
            &NAMES,
            self.words.pairing_request_ended_why(),
            self.is_why_open,
            cx,
        ))
    }

    /// The button that asks again, with the key and under the name of the request that ended.
    pub(super) fn ask_again_button(&self, cx: &mut Context<Self>) -> Button {
        let words = self.words;
        Button::new("pair-ask-again")
            .debug_selector(|| "pair-ask-again".into())
            .primary()
            .label(if self.is_working {
                words.pairing_asking()
            } else {
                words.pairing_ask_again()
            })
            .disabled(self.is_working)
            .on_click(cx.listener(|this, _, _, cx| this.press_ask(cx)))
    }

    /// Whether the reason is open.
    #[cfg(test)]
    pub(crate) fn is_why_open(&self) -> bool {
        self.is_why_open
    }
}
