//! The scripts of a request's page that a browser runs from the page's own text: each `<script>` element with no
//! `src`, of a JavaScript type or `module`, outside an HTML comment. It reads the page as the HTML tokenizer reads a
//! script element's start and end (a tag name is matched without case, an attribute value quoted or not, and the
//! script's text ends at the first `</script` followed by a space, `/` or `>`), and keeps where each script starts in
//! the page, so that a finding names a line of the page.

/// One script of a page: its text, the byte where it starts in the page, and whether it runs as a module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Script<'a> {
    pub text: &'a str,
    pub start: usize,
    pub is_module: bool,
}

/// The `type` values a browser runs as a classic script (the HTML standard's JavaScript MIME type essence matches).
const CLASSIC_TYPES: [&str; 16] = [
    "application/ecmascript",
    "application/javascript",
    "application/x-ecmascript",
    "application/x-javascript",
    "text/ecmascript",
    "text/javascript",
    "text/javascript1.0",
    "text/javascript1.1",
    "text/javascript1.2",
    "text/javascript1.3",
    "text/javascript1.4",
    "text/javascript1.5",
    "text/jscript",
    "text/livescript",
    "text/x-ecmascript",
    "text/x-javascript",
];

/// What a script's start tag opens with.
const OPEN: &[u8] = b"<script";

/// The scripts of `html`, in the order they appear.
pub fn scripts(html: &str) -> Vec<Script<'_>> {
    let bytes = html.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(open) = find_byte(bytes, b'<', at) {
        if bytes[open..].starts_with(b"<!--") {
            at = find(bytes, b"-->", open + 4).map_or(bytes.len(), |end| end + 3);
            continue;
        }
        if !is_tag(bytes, open + 1, &OPEN[1..]) {
            at = open + 1;
            continue;
        }
        let tag = start_tag(bytes, open + OPEN.len());
        let text_start = tag.end;
        let text_end = script_end(bytes, text_start);
        if let Some(is_module) = tag.runs_inline() {
            found.push(Script {
                text: &html[text_start..text_end],
                start: text_start,
                is_module,
            });
        }
        at = text_end;
    }
    found
}

/// What a script's start tag says, and the byte after its `>` (or the page's end when it has none).
struct StartTag {
    end: usize,
    kind: Option<String>,
    has_src: bool,
}

impl StartTag {
    /// Whether the browser runs the element's own text, and then whether as a module.
    fn runs_inline(&self) -> Option<bool> {
        if self.has_src {
            return None;
        }
        let Some(kind) = &self.kind else {
            return Some(false);
        };
        let kind = kind.trim_matches(is_space).to_ascii_lowercase();
        if kind.is_empty() || CLASSIC_TYPES.contains(&kind.as_str()) {
            return Some(false);
        }
        (kind == "module").then_some(true)
    }
}

/// Reads the attributes of a start tag from `at`, the byte after its name.
fn start_tag(bytes: &[u8], mut at: usize) -> StartTag {
    let mut tag = StartTag {
        end: bytes.len(),
        kind: None,
        has_src: false,
    };
    loop {
        while at < bytes.len() && (is_space(bytes[at] as char) || bytes[at] == b'/') {
            at += 1;
        }
        if at >= bytes.len() {
            return tag;
        }
        if bytes[at] == b'>' {
            tag.end = at + 1;
            return tag;
        }
        let (name, after_name) = attribute_name(bytes, at);
        let (value, after_value) = attribute_value(bytes, after_name);
        at = after_value;
        match name.to_ascii_lowercase().as_slice() {
            b"src" => tag.has_src = true,
            b"type" if tag.kind.is_none() => {
                tag.kind = Some(String::from_utf8_lossy(value.unwrap_or_default()).into_owned());
            }
            _ => {}
        }
    }
}

/// An attribute's name from `at` (a first `=` belongs to the name, as the tokenizer reads it), and the byte after it.
fn attribute_name(bytes: &[u8], at: usize) -> (&[u8], usize) {
    let mut end = at + 1;
    while end < bytes.len()
        && !matches!(bytes[end], b'=' | b'>' | b'/')
        && !is_space(bytes[end] as char)
    {
        end += 1;
    }
    (&bytes[at..end], end)
}

/// An attribute's value after its name, if it has one, and the byte after it.
fn attribute_value(bytes: &[u8], mut at: usize) -> (Option<&[u8]>, usize) {
    let before = at;
    while at < bytes.len() && is_space(bytes[at] as char) {
        at += 1;
    }
    if at >= bytes.len() || bytes[at] != b'=' {
        return (None, before);
    }
    at += 1;
    while at < bytes.len() && is_space(bytes[at] as char) {
        at += 1;
    }
    match bytes.get(at) {
        Some(&quote @ (b'"' | b'\'')) => {
            let end = find_byte(bytes, quote, at + 1).unwrap_or(bytes.len());
            (Some(&bytes[at + 1..end]), (end + 1).min(bytes.len()))
        }
        _ => {
            let mut end = at;
            while end < bytes.len() && bytes[end] != b'>' && !is_space(bytes[end] as char) {
                end += 1;
            }
            (Some(&bytes[at..end]), end)
        }
    }
}

/// The byte where a script's text that starts at `at` ends: its `</script` end tag, or the page's end.
fn script_end(bytes: &[u8], mut at: usize) -> usize {
    while let Some(close) = find(bytes, b"</", at) {
        if is_tag(bytes, close + 2, b"script") {
            return close;
        }
        at = close + 2;
    }
    bytes.len()
}

/// Whether the tag name at `at` is `name` (without case), ended by a space, `/`, `>` or the page's end.
fn is_tag(bytes: &[u8], at: usize, name: &[u8]) -> bool {
    let Some(given) = bytes.get(at..at + name.len()) else {
        return false;
    };
    given.eq_ignore_ascii_case(name)
        && bytes
            .get(at + name.len())
            .is_none_or(|&next| next == b'/' || next == b'>' || is_space(next as char))
}

/// The HTML standard's ASCII whitespace.
fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{c}' | '\r')
}

fn find_byte(bytes: &[u8], byte: u8, from: usize) -> Option<usize> {
    bytes
        .get(from..)?
        .iter()
        .position(|&b| b == byte)
        .map(|at| from + at)
}

fn find(bytes: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    bytes
        .get(from..)?
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|at| from + at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(html: &str) -> Vec<(&str, bool)> {
        scripts(html)
            .iter()
            .map(|s| (s.text, s.is_module))
            .collect()
    }

    #[test]
    fn takes_each_inline_script_with_where_it_starts() {
        let html = "<p>a</p><script>one()</script><SCRIPT type=module>two()</ScRiPt >";
        let found = scripts(html);
        assert_eq!(texts(html), [("one()", false), ("two()", true)]);
        assert_eq!(&html[found[0].start..found[0].start + 5], "one()");
        assert_eq!(&html[found[1].start..found[1].start + 5], "two()");
    }

    #[test]
    fn takes_the_javascript_types_and_leaves_the_others() {
        let html = concat!(
            "<script type=' Text/JavaScript '>a</script>",
            "<script type=\"\">b</script>",
            "<script type=application/json>c</script>",
            "<script type=\"text/template\">d</script>",
            "<script type=\"module\" type=\"text/plain\">e</script>",
        );
        assert_eq!(texts(html), [("a", false), ("b", false), ("e", true)]);
    }

    #[test]
    fn leaves_a_script_with_src_and_one_in_a_comment() {
        let html = "<script src=x.js>a</script><!-- <script>b</script> --><script>c</script>";
        assert_eq!(texts(html), [("c", false)]);
    }

    #[test]
    fn ends_a_script_only_at_its_end_tag() {
        let html = "<script>x = '</scripts>' + '</div>'; y</script >z";
        assert_eq!(texts(html), [("x = '</scripts>' + '</div>'; y", false)]);
    }

    #[test]
    fn a_script_with_no_end_runs_to_the_page_end() {
        assert_eq!(texts("<script>while(1){}"), [("while(1){}", false)]);
        assert_eq!(texts("<script type="), [("", false)]);
        assert!(texts("<scriptx>a</scriptx>").is_empty());
    }

    #[test]
    fn reads_attributes_as_the_tokenizer_does() {
        assert_eq!(texts("<script type = \"module\">a</script>"), [("a", true)]);
        assert_eq!(
            texts("<script data-a=\"x\"type=module>b</script>"),
            [("b", true)]
        );
        assert_eq!(texts("<script async type=module>c</script>"), [("c", true)]);
    }

    #[test]
    fn reads_an_attribute_named_by_an_equals_sign_as_the_tokenizer_does() {
        // A first `=` starts a name of its own, ended by a space: `type=module` after it is the next attribute.
        assert_eq!(texts("<script = type=module>a</script>"), [("a", true)]);
    }

    #[test]
    fn reads_a_page_that_ends_inside_a_start_tag() {
        assert_eq!(texts("<script async"), [("", false)]);
        assert_eq!(texts("<script async "), [("", false)]);
        assert_eq!(texts("<script type=module "), [("", true)]);
    }

    #[test]
    fn a_comment_ends_at_its_first_end() {
        // The bytes before a comment's end are inside it: `<!-` there opens nothing.
        let html = "<!-- a <!---><script>x</script><!-- b -->";
        assert_eq!(texts(html), [("x", false)]);
    }

    #[test]
    fn reads_a_quoted_value_with_a_greater_than_in_it() {
        assert_eq!(texts("<script data-x='a>b'>c</script>"), [("c", false)]);
    }
}
