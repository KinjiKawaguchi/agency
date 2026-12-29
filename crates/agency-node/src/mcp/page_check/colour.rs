//! Where a page writes a colour of its own instead of one of the app's tokens (`var(--…)`, section 2 of
//! docs/request-page-guide.md). The `:root` rule that defines the tokens is the one place a colour value is written.
use crate::mcp::request_page;

/// Functions whose value is a colour.
const COLOUR_FUNCTIONS: [&str; 10] = [
    "rgb", "rgba", "hsl", "hsla", "hwb", "lab", "lch", "oklab", "oklch", "color",
];

/// Named colours a page is likely to write. Read only in a property that takes a colour, so that a word such as a grid
/// area's name is never taken for one.
const NAMED: [&str; 40] = [
    "white",
    "black",
    "red",
    "blue",
    "green",
    "gray",
    "grey",
    "silver",
    "orange",
    "yellow",
    "purple",
    "pink",
    "brown",
    "navy",
    "teal",
    "maroon",
    "olive",
    "lime",
    "aqua",
    "fuchsia",
    "cyan",
    "magenta",
    "gold",
    "crimson",
    "tomato",
    "coral",
    "salmon",
    "indigo",
    "violet",
    "beige",
    "khaki",
    "lavender",
    "turquoise",
    "darkgray",
    "lightgray",
    "darkgrey",
    "lightgrey",
    "whitesmoke",
    "steelblue",
    "skyblue",
];

/// What a colour attribute of SVG (or `color`) may hold besides a token.
const NOT_A_COLOUR: [&str; 5] = [
    "none",
    "currentcolor",
    "transparent",
    "inherit",
    "context-stroke",
];

/// SVG attributes that take a colour.
pub(super) const ATTRIBUTES: [&str; 6] = [
    "fill",
    "stroke",
    "stop-color",
    "flood-color",
    "lighting-color",
    "color",
];

/// The colours written in a style sheet, each with its offset in `css`, leaving out the rule that defines the tokens and
/// any declaration the guide's token block has: a page that keeps only the tokens it uses has no colour of its own.
pub(super) fn in_style_sheet(css: &str) -> Vec<(usize, String)> {
    let tokens = token_rule(css);
    let mut found = Vec::new();
    let mut body_start = None;
    for (at, c) in css.char_indices() {
        match c {
            '{' => body_start = Some(at + 1),
            '}' => {
                if let Some(start) = body_start.take() {
                    let is_tokens = tokens.as_ref().is_some_and(|range| range.contains(&start));
                    if !is_tokens {
                        let body = &css[start..at];
                        found.extend(
                            in_declarations(body)
                                .into_iter()
                                .filter(|(offset, _)| !is_of_the_guide(body, *offset))
                                .map(|(offset, colour)| (start + offset, colour)),
                        );
                    }
                }
            }
            _ => {}
        }
    }
    found
}

/// Whether the declaration of `body` that holds `offset` is one of the guide's token block, word for word.
fn is_of_the_guide(body: &str, offset: usize) -> bool {
    let start = body[..offset].rfind(';').map_or(0, |at| at + 1);
    let end = body[offset..]
        .find(';')
        .map_or(body.len(), |at| offset + at);
    let declaration = body[start..end].trim();
    request_page::tokens()
        .split(';')
        .any(|token| token.trim() == declaration)
}

/// The colours in a list of declarations (`prop: value; …`), as a rule's body or a `style` attribute holds.
pub(super) fn in_declarations(text: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut start = 0;
    for declaration in text.split(';') {
        if let Some((property, value)) = declaration.split_once(':') {
            let value_at = start + property.len() + 1;
            let property = property.trim().to_ascii_lowercase();
            let names_colours = takes_colour(&property);
            found.extend(
                in_value(value, names_colours)
                    .into_iter()
                    .map(|(offset, colour)| (value_at + offset, colour)),
            );
        }
        start += declaration.len() + 1;
    }
    found
}

/// The colour an SVG colour attribute holds, when it is not a token or no colour at all.
pub(super) fn in_attribute(value: &str) -> Option<String> {
    let value = value.trim();
    let lower = value.to_ascii_lowercase();
    let is_allowed = lower.starts_with("var(--")
        || lower.starts_with("url(#")
        || NOT_A_COLOUR.contains(&lower.as_str());
    (!is_allowed && !value.is_empty()).then(|| value.to_owned())
}

/// The colours a script writes as text: a hex colour in quotes, or a colour function.
pub(super) fn in_script(script: &str) -> Vec<(usize, String)> {
    let mut found: Vec<(usize, String)> = Vec::new();
    for (at, c) in script.char_indices() {
        if (c == '\'' || c == '"' || c == '`') && script[at + 1..].starts_with('#') {
            if let Some(hex) = hex_at(&script[at + 1..]) {
                found.push((at + 1, hex));
            }
        }
    }
    found.extend(functions_in(script));
    found
}

/// The `:root { … }` rule that defines `--bg`, as the range of its body.
fn token_rule(css: &str) -> Option<std::ops::Range<usize>> {
    let mut from = 0;
    while let Some(root) = css[from..].find(":root").map(|offset| from + offset) {
        let open = css[root..].find('{').map(|offset| root + offset + 1)?;
        let close = css[open..]
            .find('}')
            .map_or(css.len(), |offset| open + offset);
        if css[open..close].contains("--bg") {
            return Some(open..close);
        }
        from = close;
    }
    None
}

fn takes_colour(property: &str) -> bool {
    property.contains("color")
        || property.starts_with("background")
        || property.starts_with("border")
        || property.starts_with("outline")
        || property.ends_with("shadow")
        || property.starts_with("text-decoration")
        || property.starts_with("column-rule")
        || property == "fill"
        || property == "stroke"
}

/// The colours in one value, quoted text left out; named colours only when `names_colours`.
fn in_value(value: &str, names_colours: bool) -> Vec<(usize, String)> {
    let unquoted = without_quoted(value);
    let mut found = functions_in(&unquoted);
    for (at, c) in unquoted.char_indices() {
        if c == '#' {
            if let Some(hex) = hex_at(&unquoted[at..]) {
                found.push((at, hex));
            }
        }
    }
    if names_colours {
        found.extend(
            words(&unquoted)
                .filter(|(_, word)| NAMED.contains(&word.to_ascii_lowercase().as_str()))
                .map(|(at, word)| (at, word.to_owned())),
        );
    }
    found
}

/// A hex colour (`#` and 3, 4, 6 or 8 hex digits) at the start of `text`.
fn hex_at(text: &str) -> Option<String> {
    let digits: String = text[1..]
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect();
    let is_hex =
        [3, 4, 6, 8].contains(&digits.len()) && digits.chars().all(|c| c.is_ascii_hexdigit());
    is_hex.then(|| format!("#{digits}"))
}

/// Each colour function called in `text`, with the offset of its name.
fn functions_in(text: &str) -> Vec<(usize, String)> {
    words(text)
        .filter(|(at, word)| {
            text[at + word.len()..].starts_with('(')
                && COLOUR_FUNCTIONS.contains(&word.to_ascii_lowercase().as_str())
        })
        .map(|(at, word)| (at, format!("{word}(")))
        .collect()
}

/// The words of `text` (letters, digits, `-` and `_`), with their offsets; a custom property (`--name`) is one word.
fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    let mut found = Vec::new();
    let mut start = None;
    for (at, c) in text
        .char_indices()
        .chain(std::iter::once((text.len(), ' ')))
    {
        match (start, is_word(c)) {
            (None, true) => start = Some(at),
            (Some(from), false) => {
                found.push((from, &text[from..at]));
                start = None;
            }
            _ => {}
        }
    }
    found.into_iter()
}

/// `text` with what is between quotes blanked, offsets kept.
fn without_quoted(text: &str) -> String {
    let mut quote = None;
    text.chars()
        .map(|c| match (quote, c) {
            (None, '\'' | '"') => {
                quote = Some(c);
                ' '
            }
            (Some(open), _) if c == open => {
                quote = None;
                ' '
            }
            (Some(_), _) if c.is_ascii() => ' ',
            (Some(_), _) => c,
            (None, _) => c,
        })
        .collect()
}
