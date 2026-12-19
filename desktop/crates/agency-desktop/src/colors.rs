//! Colours the app draws text in beside the theme's own.
use gpui::{Hsla, rgb};
use gpui_component::Theme;

/// Text that needs the reader's attention: a refused send, a problem with what was typed, a worse effect.
///
/// The theme's `danger` stays the buttons' fill: as text it is under 4.5:1 on the background in both themes
/// (agency#3476). These are at least 4.5:1 on the theme's background: #b91c1c on white is 6.47:1 and #f87171 on
/// #0a0a0a is 7.16:1.
pub(crate) fn attention_text(theme: &Theme) -> Hsla {
    if theme.mode.is_dark() {
        rgb(0xf87171).into()
    } else {
        rgb(0xb91c1c).into()
    }
}

#[cfg(test)]
#[path = "colors_tests.rs"]
mod tests;
