//! A small reading of a page's HTML, enough for `page_check`: its tags with their attributes, where each is and which
//! named place holds it, the text of its buttons, and the raw text of its `<style>` and `<script>` elements. It is no
//! parser and no boundary: the app draws the page under its own rules whatever this reads.

/// One opening tag of the page.
#[derive(Debug, Clone)]
pub(super) struct Tag {
    /// The element's name, lowercase.
    pub name: String,
    /// Its attributes, names lowercase, values as written (no entity is decoded).
    pub attributes: Vec<(String, String)>,
    /// Where the tag starts: a byte offset into the page.
    pub at: usize,
    /// The `id` of the innermost element with one that holds the tag, the tag's own included.
    pub place: Option<String>,
    /// For a `button` (or an element with `role="button"`), its text with the markup and spaces folded.
    pub text: Option<String>,
}

impl Tag {
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(each, _)| each == name)
            .map(|(_, value)| value.as_str())
    }
}

/// Raw text of a `<style>` or `<script>` element, or of a `style` attribute, with where it starts.
#[derive(Debug, Clone)]
pub(super) struct Raw {
    pub text: String,
    pub at: usize,
    pub place: Option<String>,
}

/// What `read` finds in a page.
#[derive(Debug, Default)]
pub(super) struct Read {
    pub tags: Vec<Tag>,
    pub styles: Vec<Raw>,
    pub style_attributes: Vec<Raw>,
    pub scripts: Vec<Raw>,
}

/// Elements that never hold others, so they are never open.
const VOID: [&str; 14] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr", "param",
];

/// Reads `html` from start to end.
pub(super) fn read(html: &str) -> Read {
    let mut found = Read::default();
    let mut open: Vec<(String, Option<String>)> = Vec::new();
    let mut at = 0;
    while let Some(start) = html[at..].find('<').map(|offset| at + offset) {
        let rest = &html[start..];
        if rest.starts_with("<!--") {
            at = rest.find("-->").map_or(html.len(), |end| start + end + 3);
            continue;
        }
        if let Some(closing) = rest.strip_prefix("</") {
            let name = tag_name(closing);
            if let Some(index) = open.iter().rposition(|(each, _)| *each == name) {
                open.truncate(index);
            }
            at = rest.find('>').map_or(html.len(), |end| start + end + 1);
            continue;
        }
        if !rest[1..].starts_with(|c: char| c.is_ascii_alphabetic()) {
            at = start + 1;
            continue;
        }
        let (tag, end) = opening(html, start, &open);
        at = end;
        if let Some(raw_kind) = ["style", "script"]
            .into_iter()
            .find(|kind| tag.name == *kind)
        {
            let close = find_ignoring_case(&html[end..], &format!("</{raw_kind}"))
                .map_or(html.len(), |offset| end + offset);
            let raw = Raw {
                text: html[end..close].to_owned(),
                at: end,
                place: tag.place.clone(),
            };
            if raw_kind == "style" {
                found.styles.push(raw)
            } else {
                found.scripts.push(raw)
            }
            at = close;
        }
        if let Some(style) = tag.attribute("style") {
            found.style_attributes.push(Raw {
                text: style.to_owned(),
                at: tag.at,
                place: tag.place.clone(),
            });
        }
        if !VOID.contains(&tag.name.as_str())
            && !html[start..end].ends_with("/>")
            && !["style", "script"].contains(&tag.name.as_str())
        {
            open.push((tag.name.clone(), tag.attribute("id").map(str::to_owned)));
        }
        let tag = with_text(tag, html, end);
        found.tags.push(tag);
    }
    found
}

/// The opening tag at `start`, and the offset just past its `>`.
fn opening(html: &str, start: usize, open: &[(String, Option<String>)]) -> (Tag, usize) {
    let bytes = html.as_bytes();
    let name = tag_name(&html[start + 1..]);
    let mut at = start + 1 + name.len();
    let mut attributes = Vec::new();
    loop {
        while at < bytes.len() && (bytes[at].is_ascii_whitespace() || bytes[at] == b'/') {
            at += 1;
        }
        if at >= bytes.len() || bytes[at] == b'>' {
            break;
        }
        let name_end = html[at..]
            .find(|c: char| c.is_ascii_whitespace() || c == '=' || c == '>' || c == '/')
            .map_or(html.len(), |offset| at + offset);
        let attribute = html[at..name_end].to_ascii_lowercase();
        at = name_end.max(at + 1);
        let (value, next) = attribute_value(html, at);
        attributes.push((attribute, value));
        at = next;
    }
    let end = (at + 1).min(html.len());
    let own = attributes
        .iter()
        .find(|(each, _)| each == "id")
        .map(|(_, id)| id.clone());
    let place = own.or_else(|| open.iter().rev().find_map(|(_, id)| id.clone()));
    (
        Tag {
            name,
            attributes,
            at: start,
            place,
            text: None,
        },
        end,
    )
}

/// The value of an attribute whose name ends just before `at`, and where reading goes on.
fn attribute_value(html: &str, at: usize) -> (String, usize) {
    let bytes = html.as_bytes();
    let mut at = at;
    while at < bytes.len() && bytes[at].is_ascii_whitespace() {
        at += 1;
    }
    if at >= bytes.len() || bytes[at] != b'=' {
        return (String::new(), at);
    }
    at += 1;
    while at < bytes.len() && bytes[at].is_ascii_whitespace() {
        at += 1;
    }
    match bytes.get(at) {
        Some(&quote) if quote == b'"' || quote == b'\'' => {
            let end = html[at + 1..]
                .find(quote as char)
                .map_or(html.len(), |offset| at + 1 + offset);
            (html[at + 1..end].to_owned(), (end + 1).min(html.len()))
        }
        _ => {
            let end = html[at..]
                .find(|c: char| c.is_ascii_whitespace() || c == '>')
                .map_or(html.len(), |offset| at + offset);
            (html[at..end].to_owned(), end)
        }
    }
}

/// A button's text, when the tag is one: what is between it and its closing tag, markup taken out.
fn with_text(tag: Tag, html: &str, end: usize) -> Tag {
    let is_button = tag.name == "button" || tag.attribute("role") == Some("button");
    if !is_button {
        return tag;
    }
    let close = find_ignoring_case(&html[end..], &format!("</{}", tag.name))
        .map_or(html.len(), |offset| end + offset);
    let mut text = String::new();
    let mut in_tag = false;
    for c in html[end..close].chars() {
        match c {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                text.push(' ');
            }
            _ if !in_tag => text.push(c),
            _ => {}
        }
    }
    let folded = text.split_whitespace().collect::<Vec<_>>().join(" ");
    Tag {
        text: Some(folded),
        ..tag
    }
}

fn tag_name(text: &str) -> String {
    text.chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == ':')
        .collect::<String>()
        .to_ascii_lowercase()
}

fn find_ignoring_case(text: &str, needle: &str) -> Option<usize> {
    text.to_ascii_lowercase().find(needle)
}

/// The line of `at` in `html`, counted from 1.
pub(super) fn line_of(html: &str, at: usize) -> usize {
    html.as_bytes()[..at.min(html.len())]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count()
        + 1
}
