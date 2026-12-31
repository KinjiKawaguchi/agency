//! The page whose request ended or waits, for hosted captures (`capture_ended`, `capture_waiting`).
use super::{Backend, PairView, Signers};
use desktop_decide::Awaited;
use desktop_pairing::Screen;
use gpui::Context;

/// A backend with no node and no key: each step leaves the screen as it is.
pub(crate) struct NoNode;

impl Backend for NoNode {
    fn ask(&mut self, screen: &Screen, _: &str) -> Screen {
        screen.clone()
    }

    fn read(&mut self, screen: &Screen) -> Screen {
        screen.clone()
    }

    fn into_signing(self: Box<Self>) -> Option<Signers> {
        None
    }

    fn replace_key(&mut self) -> bool {
        false
    }
}

impl PairView {
    /// The page after a read that found its request `ended`.
    pub(crate) fn show_ended(&mut self, ended: Screen, is_why_open: bool, cx: &mut Context<Self>) {
        self.stepped(ended, None, cx);
        if is_why_open {
            self.press_why(cx);
        }
    }

    /// The page while its request waits for the orgs of `awaited`, with the explanation of how it is approved open or closed.
    pub(crate) fn show_waiting(
        &mut self,
        waiting: Screen,
        awaited: Awaited,
        is_how_open: bool,
        cx: &mut Context<Self>,
    ) {
        self.awaited = awaited;
        self.stepped(waiting, None, cx);
        if is_how_open {
            self.press_how(cx);
        }
    }
}
