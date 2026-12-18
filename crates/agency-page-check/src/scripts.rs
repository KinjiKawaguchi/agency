//! The scripts of a request's page that a browser runs from the page's own text: each `<script>` element with no
//! `src`, of a JavaScript type or `module`, that the HTML tokenizer reads as an element. It steps over every tag with
//! its attributes (a value quoted or not), every comment (ended at its first `-->` or `--!>`, or at once as `<!-->` or
//! `<!--->`) and declaration, and the text of the elements the tokenizer reads as text (`title`, `textarea`, `style`,
//! `xmp`, `iframe`, `noembed`, `noframes`, `noscript` to their end tag, `plaintext` to the page's end). A script
//! inside a `<template>` is not taken (its content is inert, except a declarative shadow root's, which is left too),
//! nor a classic script marked `nomodule`, which a browser that runs modules skips. A tag name is matched without
//! case, and a script's text ends at the first `</script` followed by a space, `/` or `>`. It keeps where each script
//! starts in the page, so that a finding names a line of the page.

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

/// The elements whose content the tokenizer reads as text up to their own end tag (raw text and RCDATA, with
/// `noscript` as a browser that runs scripts reads it): a `<script` in them is text, never a script.
const TEXT_ELEMENTS: [&[u8]; 8] = [
    b"iframe",
    b"noembed",
    b"noframes",
    b"noscript",
    b"style",
    b"textarea",
    b"title",
    b"xmp",
];

/// The scripts of `html`, in the order they appear. Every tag is stepped over with its attributes, so a `<script`
/// in an attribute's value, a comment or the text of the elements above is not one.
pub fn scripts(html: &str) -> Vec<Script<'_>> {
    let bytes = html.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    // The `<template>` elements open around the tag being read: a script among their content never runs.
    let mut templates: usize = 0;
    while let Some(open) = find_byte(bytes, b'<', at) {
        at = match bytes.get(open + 1) {
            Some(b'!') => declaration_end(bytes, open),
            Some(b'?') => bogus_comment_end(bytes, open + 2),
            Some(b'/') if bytes.get(open + 2).is_some_and(u8::is_ascii_alphabetic) => {
                if is_tag(bytes, open + 2, b"template") {
                    templates = templates.saturating_sub(1);
                }
                start_tag(bytes, name_end(bytes, open + 2)).end
            }
            Some(b'/') => bogus_comment_end(bytes, open + 2),
            Some(first) if first.is_ascii_alphabetic() => {
                let is_inert = templates > 0;
                if is_tag(bytes, open + 1, b"template") {
                    templates += 1;
                }
                element(html, open, is_inert, &mut found)
            }
            _ => open + 1,
        };
    }
    found
}

/// Reads the element whose start tag opens at `open`, takes it when it is a script the browser runs (never when it
/// `is_inert`, in a template's content), and gives the byte to read on from: after its start tag, or after its text
/// for a script and the elements read as text.
fn element<'a>(html: &'a str, open: usize, is_inert: bool, found: &mut Vec<Script<'a>>) -> usize {
    let bytes = html.as_bytes();
    let name_start = open + 1;
    let name_end = name_end(bytes, name_start);
    let name = bytes[name_start..name_end].to_ascii_lowercase();
    let tag = start_tag(bytes, name_end);
    if name == b"plaintext" {
        return bytes.len();
    }
    if name == b"script" {
        let text_end = text_end(bytes, tag.end, b"script");
        if let Some(is_module) = tag.runs_inline().filter(|_| !is_inert) {
            found.push(Script {
                text: &html[tag.end..text_end],
                start: tag.end,
                is_module,
            });
        }
        return text_end;
    }
    if TEXT_ELEMENTS.contains(&name.as_slice()) {
        return text_end(bytes, tag.end, &name);
    }
    tag.end
}

/// The byte after a tag's name that starts at `at`: the name ends at a space, `/` or `>`.
fn name_end(bytes: &[u8], at: usize) -> usize {
    let mut end = at;
    while end < bytes.len() && !matches!(bytes[end], b'/' | b'>') && !is_space(bytes[end] as char) {
        end += 1;
    }
    end
}

/// The byte after what `<!` at `open` opens: a comment ends at its first `-->` or `--!>`, or at once as `<!-->` or
/// `<!--->`; a doctype or any other declaration at its first `>`.
fn declaration_end(bytes: &[u8], open: usize) -> usize {
    let rest = &bytes[open..];
    if !rest.starts_with(b"<!--") {
        return bogus_comment_end(bytes, open + 2);
    }
    if rest.starts_with(b"<!-->") {
        return open + 5;
    }
    if rest.starts_with(b"<!--->") {
        return open + 6;
    }
    let closed = after(bytes, b"-->", open + 4);
    let banged = after(bytes, b"--!>", open + 4);
    match (closed, banged) {
        (Some(closed), Some(banged)) => closed.min(banged),
        (closed, banged) => closed.or(banged).unwrap_or(bytes.len()),
    }
}

/// The byte after the first `needle` from `from`, if there is one.
fn after(bytes: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    find(bytes, needle, from).map(|at| at + needle.len())
}

/// Where to read on after `<?…>`, `</ …>` or a declaration that starts before `at`: its `>` (no tag opens there), or
/// the page's end.
fn bogus_comment_end(bytes: &[u8], at: usize) -> usize {
    find_byte(bytes, b'>', at).unwrap_or(bytes.len())
}

/// What a script's start tag says, and the byte after its `>` (or the page's end when it has none).
struct StartTag {
    end: usize,
    kind: Option<String>,
    language: Option<String>,
    has_src: bool,
    has_nomodule: bool,
}

impl StartTag {
    /// Whether the browser runs the element's own text, and then whether as a module.
    fn runs_inline(&self) -> Option<bool> {
        if self.has_src {
            return None;
        }
        // With no `type`, a `language` that is not empty names the type `text/` and its value (the HTML standard).
        let kind = match (&self.kind, &self.language) {
            (Some(kind), _) => kind.trim_matches(is_space).to_ascii_lowercase(),
            (None, Some(language)) if !language.is_empty() => {
                format!("text/{}", language.to_ascii_lowercase())
            }
            (None, _) => return (!self.has_nomodule).then_some(false),
        };
        // A browser that runs modules skips a classic script marked `nomodule`; a module ignores the attribute.
        if kind.is_empty() || CLASSIC_TYPES.contains(&kind.as_str()) {
            return (!self.has_nomodule).then_some(false);
        }
        (kind == "module").then_some(true)
    }
}

/// Reads the attributes of a start tag from `at`, the byte after its name.
fn start_tag(bytes: &[u8], mut at: usize) -> StartTag {
    let mut tag = StartTag {
        end: bytes.len(),
        kind: None,
        language: None,
        has_src: false,
        has_nomodule: false,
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
            b"nomodule" => tag.has_nomodule = true,
            b"type" if tag.kind.is_none() => {
                tag.kind = Some(String::from_utf8_lossy(value.unwrap_or_default()).into_owned());
            }
            b"language" if tag.language.is_none() => {
                tag.language =
                    Some(String::from_utf8_lossy(value.unwrap_or_default()).into_owned());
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

/// The byte where the text of an element `name` that starts at `at` ends: its end tag `</name`, or the page's end.
fn text_end(bytes: &[u8], mut at: usize, name: &[u8]) -> usize {
    while let Some(close) = find(bytes, b"</", at) {
        if is_tag(bytes, close + 2, name) {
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
    fn leaves_what_the_tokenizer_reads_as_text_or_a_value() {
        for html in [
            "<title><script>while(1){}</script></title>",
            "<div title=\"<script>while(1){}</script>\">a</div>",
            "<div title='<script>'>a</div>while(1){}</script>",
            "<textarea><script>while(1){}</script></textarea>",
            "<style>/* <script>while(1){}</script> */</style>",
            "<noscript><script>while(1){}</script></noscript>",
            "<xmp><script>while(1){}</script></xmp>",
            "<iframe><script>while(1){}</script></iframe>",
            "<noembed><script>while(1){}</script></noembed>",
            "<noframes><script>while(1){}</script></noframes>",
            "<plaintext></plaintext><script>while(1){}</script>",
            "<script language=\"json\">while(1){}</script>",
            "<!-- a --!> <!-- <script>while(1){}</script> -->",
            "<!DOCTYPE html <script>>while(1){}</script>",
            "<?xml <script>?>while(1){}</script>",
        ] {
            assert_eq!(texts(html), [], "{html}");
        }
    }

    #[test]
    fn takes_a_script_after_an_element_read_as_text_or_a_comment_closed_at_once() {
        for html in [
            "<!--><script>a</script>",
            "<!---><script>a</script>",
            "<!-- x --!><script>a</script>",
            "<TITLE>t</Title ><script>a</script>",
            "<textarea>x</textarea title=\">\"><script>a</script>",
            "<script language=\"JavaScript\">a</script>",
            "<script language=\"\">a</script>",
            "<script type=\"\" language=\"json\">a</script>",
        ] {
            assert_eq!(texts(html), [("a", false)], "{html}");
        }
    }

    #[test]
    fn reads_an_end_tag_and_what_only_looks_like_one_as_the_tokenizer_does() {
        // An end tag's attributes are read as a start tag's: a quoted value holds a `>`.
        assert_eq!(texts("</div title=\"><script>a</script>\">"), []);
        assert_eq!(texts("aaaaaaaaaa</div title=\"><script>a</script>\">"), []);
        // `</` not followed by a letter is a bogus comment, ended by the first `>`, quoted or not.
        assert_eq!(
            texts("</ <script>a</script><script>b</script>"),
            [("b", false)]
        );
        assert_eq!(
            texts("aaaaaaaaaa</ a=\"><script>b</script>\">"),
            [("b", false)]
        );
        assert_eq!(texts("<b></ <script>a</script>"), []);
        assert_eq!(texts("<b></><script>a</script>"), [("a", false)]);
        // `<` not followed by a letter opens nothing.
        assert_eq!(texts("<<script>a</script>"), [("a", false)]);
        assert_eq!(texts("a < b <script>c</script>"), [("c", false)]);
    }

    #[test]
    fn reads_a_declaration_and_a_processing_instruction_to_their_end() {
        assert_eq!(
            texts("aaaaaaaaaaaaaaaaaaaa<?x><script>b</script>"),
            [("b", false)]
        );
        assert_eq!(
            texts("aaaaaaaaaaaaaaaaaaaa<!x><script>b</script>"),
            [("b", false)]
        );
        assert_eq!(texts("aaaa<!-- --!><script>a</script>"), [("a", false)]);
        assert_eq!(texts("<!-- <a=\"--!><script>b</script>"), [("b", false)]);
        assert_eq!(texts("<!-- <a=\"--><script>b</script>"), [("b", false)]);
    }

    #[test]
    fn reads_a_page_that_ends_inside_a_tag_name() {
        assert_eq!(texts("<div"), []);
        assert_eq!(texts("</div"), []);
        assert_eq!(texts("<script"), [("", false)]);
    }

    #[test]
    fn takes_the_first_language_as_it_takes_the_first_type() {
        assert_eq!(
            texts("<script language=json language=javascript>a</script>"),
            []
        );
    }

    #[test]
    fn leaves_a_script_in_a_template_counting_nested_ones() {
        let html = concat!(
            "<template><script>a</script>",
            "<TEMPLATE id=x><script>b</script></template>",
            "<script>c</script></template >",
            "<script>d</script>",
        );
        assert_eq!(texts(html), [("d", false)]);
    }

    #[test]
    fn reads_a_template_end_tag_only_where_the_tokenizer_reads_a_tag() {
        let html = concat!(
            "</template><script>a</script>",
            "<template><!--</template>--><textarea></template></textarea><script>b</script></template>",
            "<templates><script>c</script></templates>",
            "<template/><script>d</script></template><script>e</script>",
        );
        assert_eq!(texts(html), [("a", false), ("c", false), ("e", false)]);
    }

    #[test]
    fn leaves_a_classic_script_marked_nomodule_and_takes_a_module() {
        let html = concat!(
            "<script nomodule>a</script>",
            "<script NOMODULE=\"\" type=text/javascript>b</script>",
            "<script language=javascript nomodule>c</script>",
            "<script type=module nomodule>d</script>",
            "<script data-nomodule>e</script>",
        );
        assert_eq!(texts(html), [("d", true), ("e", false)]);
    }

    #[test]
    fn reads_a_quoted_value_with_a_greater_than_in_it() {
        assert_eq!(texts("<script data-x='a>b'>c</script>"), [("c", false)]);
    }
}
