//! The form of what ended and cannot go on as it is: one short line with the ⓘ beside it, and the reason once the person presses the
//! ⓘ. The button for the next step is each screen's own. The page that asks to be added, the chat and the inbox draw it.
use desktop_components::Prose;
use gpui::{App, ClickEvent, Div, SharedString, Window, div, prelude::*, px};
use gpui_component::{ActiveTheme, button::*};

/// The widest a line and its reason run.
const WIDEST: f32 = 560.;

/// What the parts are called on one screen.
pub(crate) struct Names {
    pub(crate) line: &'static str,
    pub(crate) mark: &'static str,
    pub(crate) reason: &'static str,
}

/// The line, without the ⓘ: a screen also says with it where things stand before anything ended.
pub(crate) fn plain_line(names: &Names, line: impl Into<SharedString>) -> Div {
    let selector = names.line;
    div()
        .debug_selector(move || selector.into())
        .max_w(px(WIDEST))
        .child(Prose::new(line))
}

/// The line with the ⓘ beside it, as wide as its place: the line wraps where it is narrow, and the ⓘ stays in view. `on_press` opens
/// or closes the reason.
pub(crate) fn line_with_mark(
    names: &Names,
    line: impl Into<SharedString>,
    on_press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let selector = names.mark;
    div()
        .w_full()
        .flex()
        .items_center()
        .gap_1()
        .child(plain_line(names, line).min_w_0())
        .child(
            Button::new(names.mark)
                .debug_selector(move || selector.into())
                .flex_none()
                .ghost()
                .label("ⓘ")
                .on_click(on_press),
        )
}

/// The reason, while it is open.
pub(crate) fn reason(
    names: &Names,
    reason: impl Into<SharedString>,
    is_open: bool,
    cx: &App,
) -> Option<Div> {
    let selector = names.reason;
    is_open.then(|| {
        div()
            .debug_selector(move || selector.into())
            .max_w(px(WIDEST))
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(Prose::new(reason))
    })
}
