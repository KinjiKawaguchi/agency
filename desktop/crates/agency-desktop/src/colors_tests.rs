use super::attention_text;
use gpui::{Hsla, TestAppContext};
use gpui_component::{ActiveTheme, Theme, ThemeMode};
use std::path::Path;

/// WCAG's relative luminance of a colour drawn opaque.
fn luminance(colour: Hsla) -> f32 {
    let channel = |value: f32| {
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    let rgba = colour.to_rgb();
    0.2126 * channel(rgba.r) + 0.7152 * channel(rgba.g) + 0.0722 * channel(rgba.b)
}

fn contrast(first: Hsla, second: Hsla) -> f32 {
    let (lighter, darker) = {
        let (a, b) = (luminance(first), luminance(second));
        if a > b { (a, b) } else { (b, a) }
    };
    (lighter + 0.05) / (darker + 0.05)
}

fn contrast_in(mode: ThemeMode, cx: &mut TestAppContext) -> f32 {
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        let theme = cx.theme();
        contrast(attention_text(theme), theme.background)
    })
}

#[gpui::test]
fn attention_text_is_readable_on_both_themes(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        let ratio = contrast_in(mode, cx);
        assert!(
            ratio >= 4.5,
            "{mode:?}: attention text is {ratio:.2}:1 on the background"
        );
    }
}

/// The theme's `danger` is a button's fill: no source of the app draws text in it.
#[test]
fn no_text_is_drawn_in_danger() {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    let mut directories = vec![sources];
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(directory).expect("the sources are there") {
            let path = entry.expect("an entry of the sources").path();
            if path.is_dir() {
                directories.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs")
                && std::fs::read_to_string(&path)
                    .expect("a source reads")
                    .contains(concat!("theme().", "danger"))
            {
                found.push(path.display().to_string());
            }
        }
    }
    assert!(
        found.is_empty(),
        "draw text with colors::attention_text, not the theme's danger: {found:?}"
    );
}
