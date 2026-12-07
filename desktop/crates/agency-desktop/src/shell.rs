//! The app's window and discovery notice. No account or credential is read here.
use crate::{
    launch::Mode,
    startup::{self, Phase},
};
use desktop_client::{Compatibility, DevelopmentTransport, Result};
use desktop_components::Prose;
use desktop_words::Words;
use gpui::{Div, FontWeight, Task, Window, div, prelude::*, px};
use gpui_component::{ActiveTheme, button::*};
use std::sync::Arc;

type Check = Arc<dyn Fn() -> Result<Option<Compatibility>> + Send + Sync>;

pub struct Shell {
    /// Set for `--smoke`: quit once a frame has been drawn and shown.
    quit_after_first_frame: bool,
    words: Words,
    phase: Option<Phase>,
    check: Option<Check>,
    task: Option<Task<()>>,
}

impl Shell {
    pub fn new(mode: Mode, cx: &mut Context<Self>) -> Self {
        let mut shell = Self {
            quit_after_first_frame: mode == Mode::Smoke,
            words: Words::English,
            phase: None,
            check: None,
            task: None,
        };
        if let Mode::Development { address, words, .. } = mode {
            shell.words = words;
            shell.check = Some(Arc::new(move || {
                startup::discover(DevelopmentTransport::new(&address)?)
            }));
            shell.read(cx);
        }
        shell
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        let Some(check) = self.check.clone() else {
            return;
        };
        self.phase = Some(Phase::Checking);
        let read = cx.background_executor().spawn(async move { check() });
        self.task = Some(cx.spawn(async move |this, cx| {
            let phase = Phase::from_result(read.await);
            this.update(cx, |this, cx| {
                this.phase = Some(phase);
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn notice(&self, phase: Phase, cx: &mut Context<Self>) -> Div {
        div()
            .debug_selector(move || phase.selector().into())
            .w_full()
            .max_w(px(560.))
            .flex()
            .flex_col()
            .gap_3()
            .child(Prose::new(phase.message(self.words)))
            .when(phase != Phase::Checking, |el| {
                el.child(
                    Button::new("startup-retry")
                        .debug_selector(|| "startup-retry".into())
                        .label(self.words.retry())
                        .on_click(cx.listener(|this, _, _, cx| this.read(cx))),
                )
            })
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.quit_after_first_frame) {
            quit_after_a_shown_frame(window);
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_5()
            .p_5()
            .items_center()
            .justify_center()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                div()
                    .text_2xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Agency"),
            )
            .when_some(self.phase, |el, phase| el.child(self.notice(phase, cx)))
    }
}

#[cfg(test)]
#[path = "shell_tests.rs"]
mod tests;

/// GPUI runs next-frame callbacks when the following frame is requested. The first one can come before the frame
/// drawn by this render was shown, so it asks for one more frame; the second runs only after a frame went through
/// drawing and presenting.
fn quit_after_a_shown_frame(window: &Window) {
    crate::smoke::say("the first frame is drawn");
    window.on_next_frame(|window, _| {
        crate::smoke::say("the next frame was requested");
        window.refresh();
        window.on_next_frame(|_, cx| {
            crate::smoke::say("a frame was shown; quitting");
            cx.quit();
        });
    });
}
