//! An author's text with the web addresses in it that may be opened drawn as links (agency#2307). The rule of what is a
//! link is `desktop_inbox::links`, the same as the web's: this module only draws it, and it is the one way the app makes
//! a link of what an author wrote.
use desktop_inbox::links::links;
use gpui::{
    Div, ElementId, HighlightStyle, Hsla, InteractiveText, SharedString, StyledText,
    UnderlineStyle, div, prelude::*, px,
};

/// The look of a link: the theme's link colour, underlined.
fn link_style(color: Hsla) -> HighlightStyle {
    HighlightStyle {
        color: Some(color),
        underline: Some(UnderlineStyle {
            thickness: px(1.),
            color: Some(color),
            wavy: false,
        }),
        ..HighlightStyle::default()
    }
}

/// The text as it was written, its lines kept. Each address that may be opened is drawn in `color`, underlined, and a
/// click on it opens it in the reader's browser, outside the app; the words are the address, so a link cannot read as
/// another. Text without one is drawn as plain text. A text with links is named `<id>-link` for the tests.
pub(super) fn linked_text(id: impl Into<SharedString>, body: &str, color: Hsla) -> Div {
    let found = links(body);
    let frame = div().whitespace_normal();
    if found.is_empty() {
        return frame.child(body.to_owned());
    }
    let id: SharedString = id.into();
    let selector = format!("{id}-link");
    let ranges: Vec<_> = found.iter().map(|link| link.range.clone()).collect();
    let targets: Vec<String> = found.into_iter().map(|link| link.target).collect();
    let styled = StyledText::new(body.to_owned()).with_highlights(
        ranges
            .iter()
            .map(|range| (range.clone(), link_style(color))),
    );
    frame.child(div().debug_selector(move || selector).child(
        InteractiveText::new(ElementId::from(id), styled).on_click(
            ranges,
            move |index, _window, cx| {
                if let Some(target) = targets.get(index) {
                    cx.open_url(target);
                }
            },
        ),
    ))
}
