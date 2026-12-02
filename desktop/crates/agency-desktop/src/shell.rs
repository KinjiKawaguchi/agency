//! The app's window. The inbox and sign-in come in later changes; this shows the app's name.
use gpui::{FontWeight, Window, div, prelude::*};
use gpui_component::ActiveTheme;

pub struct Shell {
    /// Set for `--smoke`: quit once a frame has been drawn and shown.
    quit_after_first_frame: bool,
}

impl Shell {
    pub fn new(quit_after_first_frame: bool) -> Self {
        Self {
            quit_after_first_frame,
        }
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
    }
}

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
