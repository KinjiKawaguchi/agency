//! What `ask_owner` tells an agent about its page before it sends it (agency#4589): each way the page breaks a rule of
//! docs/request-page-guide.md that a reading of its text can find, where it is, and how to fix it. The node never reads
//! a page and the app draws it under its own rules whatever is written, so this is a teacher, not a boundary: it finds
//! what an agent is likely to write wrong (a limit, an element the app takes out, an option with no place, a colour
//! outside the tokens, a control that looks as if it decided, a script that reaches for what it cannot have).
mod colour;
mod scan;

use agency_proto::agent_tools::AskOption;
use agency_proto::page::{limits, LibraryUrl, Page};
use scan::{line_of, Read, Tag};

/// One thing wrong with a page: where it is, what is wrong, and how to fix it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Problem {
    /// The line of the page, from 1, or none for the page as a whole.
    pub line: Option<usize>,
    /// The named place that holds it, by its `id`.
    pub place: Option<String>,
    pub what: String,
    pub fix: String,
}

impl Problem {
    fn whole(what: impl Into<String>, fix: impl Into<String>) -> Self {
        Self {
            line: None,
            place: None,
            what: what.into(),
            fix: fix.into(),
        }
    }

    fn at(
        html: &str,
        at: usize,
        place: Option<&String>,
        what: impl Into<String>,
        fix: impl Into<String>,
    ) -> Self {
        Self {
            line: Some(line_of(html, at)),
            place: place.cloned(),
            what: what.into(),
            fix: fix.into(),
        }
    }

    /// The problem as one line of the answer.
    pub fn said(&self) -> String {
        let place = self
            .place
            .as_ref()
            .map(|id| format!(" (in #{id})"))
            .unwrap_or_default();
        match self.line {
            Some(line) => format!("line {line}{place}: {} Fix: {}", self.what, self.fix),
            None => format!("{} Fix: {}", self.what, self.fix),
        }
    }
}

/// Elements the app takes out before it draws a page, with what to write instead.
const TAKEN_OUT: [(&str, &str); 14] = [
    ("a", "a link goes nowhere; write the address as text, or use a button that changes what the page shows"),
    ("form", "write the inputs without a form; a script reads them and redraws the page"),
    ("iframe", "write what it shows into the page itself"),
    ("frame", "write what it shows into the page itself"),
    ("frameset", "write what it shows into the page itself"),
    ("object", "draw it as inline SVG or an <img> with a data: URI"),
    ("embed", "draw it as inline SVG or an <img> with a data: URI"),
    ("audio", "describe it in words; a page plays no sound"),
    ("video", "show its frames as images with data: URIs, or describe it in words"),
    ("animate", "animate it with CSS or a script instead"),
    ("animatemotion", "animate it with CSS or a script instead"),
    ("animatetransform", "animate it with CSS or a script instead"),
    ("set", "change it with CSS or a script instead"),
    ("base", "take it out; the page has no address of its own"),
];

/// Attributes that hold an address.
const ADDRESSES: [&str; 8] = [
    "src",
    "href",
    "xlink:href",
    "action",
    "formaction",
    "poster",
    "background",
    "data",
];

/// Words a control that decides would start with.
const DECIDING: [&str; 16] = [
    "approve", "decide", "choose", "select", "accept", "reject", "decline", "submit", "send",
    "confirm", "vote", "pick", "agree", "sign", "ok", "go",
];

/// What a script cannot have in a page, with why.
const UNREACHABLE: [(&str, &str); 16] = [
    ("fetch(", "fetch reaches nothing: write the data into the page"),
    ("XMLHttpRequest", "XMLHttpRequest reaches nothing: write the data into the page"),
    ("WebSocket", "a WebSocket reaches nothing: write the data into the page"),
    ("EventSource", "an EventSource reaches nothing: write the data into the page"),
    ("Worker(", "a worker does not start: do the work in the page's own script, once, at load"),
    ("import(", "a module import reaches nothing: use a library of the list by <script src>"),
    ("importScripts", "importScripts reaches nothing: use a library of the list by <script src>"),
    ("localStorage", "localStorage throws: keep the state in a variable"),
    ("sessionStorage", "sessionStorage throws: keep the state in a variable"),
    ("indexedDB", "indexedDB throws: keep the state in a variable"),
    ("document.cookie", "a page has no cookie: keep the state in a variable"),
    ("alert(", "dialogs do not open: show the text in the page"),
    ("confirm(", "dialogs do not open, and nothing in a page asks the member to agree: show the text in the page"),
    ("prompt(", "dialogs do not open: use an input in the page"),
    ("window.open", "a page opens no window: show it in the page"),
    ("navigator.clipboard", "a page has no clipboard: show the text so that it can be selected"),
];

/// The problems of `page`, for a request with `options`, in the order they are in the page.
pub(super) fn problems(page: &Page, options: &[AskOption]) -> Vec<Problem> {
    let mut found: Vec<Problem> = page
        .check_limits()
        .err()
        .map(|limit| Problem::whole(format!("{limit}."), "keep html within 200000 characters and fallback within 2000, neither empty, with no control character."))
        .into_iter()
        .collect();
    let html = &page.html;
    let read = scan::read(html);
    found.extend(taken_out(html, &read));
    found.extend(libraries(html, &read));
    found.extend(colours(html, &read));
    found.extend(deciding(html, &read, options));
    found.extend(scripts(html, &read, options));
    found.sort_by_key(|problem| problem.line.unwrap_or(0));
    found.extend(places(&read, options));
    found
}

/// The id of the place of the option with `key`, as `page_template` writes it.
pub(super) fn place_of(key: &str) -> String {
    let slug: String = key
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let words: Vec<&str> = slug.split('-').filter(|word| !word.is_empty()).collect();
    format!(
        "option-{}",
        if words.is_empty() {
            "key".to_owned()
        } else {
            words.join("-")
        }
    )
}

fn taken_out(html: &str, read: &Read) -> Vec<Problem> {
    let mut found = Vec::new();
    for tag in &read.tags {
        if let Some((name, fix)) = TAKEN_OUT.iter().find(|(name, _)| *name == tag.name) {
            found.push(Problem::at(
                html,
                tag.at,
                tag.place.as_ref(),
                format!("<{name}> is taken out before the page is drawn."),
                format!("{fix}."),
            ));
            continue;
        }
        if tag.name == "meta" && tag.attribute("http-equiv").is_some() {
            found.push(Problem::at(
                html,
                tag.at,
                tag.place.as_ref(),
                "<meta http-equiv> is taken out before the page is drawn.",
                "take it out.",
            ));
        }
        let is_library = matches!(tag.name.as_str(), "script" | "link");
        for (attribute, value) in &tag.attributes {
            let is_address = ADDRESSES.contains(&attribute.as_str());
            let is_inline =
                value.starts_with("data:") || value.starts_with('#') || value.is_empty();
            if is_address && !is_inline && !(is_library && LibraryUrl::parse(value).is_ok()) {
                found.push(Problem::at(html, tag.at, tag.place.as_ref(), format!("the address in {attribute}=\"{}\" is taken out, and reaches nothing.", shortened(value)), "write the image as inline SVG or a data: URI, the data into the page, and a library only by an address of the list (https://cdn.jsdelivr.net/npm/<name>@<x.y.z>/<file>, https://unpkg.com/<name>@<x.y.z>/<file> or https://cdnjs.cloudflare.com/ajax/libs/<library>/<x.y.z>/<file>)."));
            }
        }
    }
    let sheets = read.styles.iter().chain(&read.style_attributes);
    for raw in sheets {
        for needle in ["url(", "@import"] {
            for (offset, _) in raw.text.match_indices(needle) {
                let rest = raw.text[offset + needle.len()..].trim_start_matches([' ', '\'', '"']);
                if needle == "@import" || !(rest.starts_with("data:") || rest.starts_with('#')) {
                    found.push(Problem::at(html, raw.at + offset, raw.place.as_ref(), format!("{needle} with an address reaches nothing."), "use a data: URI, or a library of the list by <link rel=\"stylesheet\" href>."));
                }
            }
        }
    }
    found
}

fn libraries(html: &str, read: &Read) -> Vec<Problem> {
    let named: Vec<&Tag> = read
        .tags
        .iter()
        .filter(|tag| matches!(tag.name.as_str(), "script" | "link"))
        .filter(|tag| {
            tag.attribute("src")
                .or(tag.attribute("href"))
                .is_some_and(|address| LibraryUrl::parse(address).is_ok())
        })
        .collect();
    match named.get(limits::LIBRARIES) {
        Some(ninth) => vec![Problem::at(
            html,
            ninth.at,
            ninth.place.as_ref(),
            format!(
                "the page names {} libraries, more than {}.",
                named.len(),
                limits::LIBRARIES
            ),
            "keep to the libraries the page needs.",
        )],
        None => vec![],
    }
}

fn colours(html: &str, read: &Read) -> Vec<Problem> {
    let fix = "write every colour as var(--…) of one of the app's tokens (the :root block of the guide), and no other colour value anywhere in the page.";
    let mut found = Vec::new();
    for sheet in &read.styles {
        for (offset, colour) in colour::in_style_sheet(&sheet.text) {
            found.push(Problem::at(
                html,
                sheet.at + offset,
                sheet.place.as_ref(),
                format!("the colour {colour} is not one of the app's tokens."),
                fix,
            ));
        }
    }
    for style in &read.style_attributes {
        for (_, colour) in colour::in_declarations(&style.text) {
            found.push(Problem::at(
                html,
                style.at,
                style.place.as_ref(),
                format!("the colour {colour} in a style attribute is not one of the app's tokens."),
                fix,
            ));
        }
    }
    for tag in &read.tags {
        for (attribute, value) in tag
            .attributes
            .iter()
            .filter(|(name, _)| colour::ATTRIBUTES.contains(&name.as_str()))
        {
            if let Some(colour) = colour::in_attribute(value) {
                found.push(Problem::at(
                    html,
                    tag.at,
                    tag.place.as_ref(),
                    format!(
                        "{attribute}=\"{}\" is not one of the app's tokens.",
                        shortened(&colour)
                    ),
                    fix,
                ));
            }
        }
    }
    let ids: Vec<&str> = read
        .tags
        .iter()
        .filter_map(|tag| tag.attribute("id"))
        .collect();
    for script in &read.scripts {
        let colours = colour::in_script(&script.text)
            .into_iter()
            .filter(|(_, colour)| !ids.contains(&colour.trim_start_matches('#')));
        for (offset, colour) in colours {
            found.push(Problem::at(html, script.at + offset, script.place.as_ref(), format!("the script writes the colour {colour}, which is not one of the app's tokens."), "read a token instead: getComputedStyle(document.documentElement).getPropertyValue('--series-1'), or set the colour as 'var(--series-1)'."));
        }
    }
    found
}

fn deciding(html: &str, read: &Read, options: &[AskOption]) -> Vec<Problem> {
    let mut found = Vec::new();
    for tag in &read.tags {
        let input_type = (tag.name == "input")
            .then(|| tag.attribute("type").unwrap_or("text").to_ascii_lowercase());
        if matches!(input_type.as_deref(), Some("checkbox")) {
            found.push(Problem::at(html, tag.at, tag.place.as_ref(), "a checkbox reads as consent.", "show the choice with a toggle button that changes what the page shows, named for what it shows."));
        }
        let text = match input_type.as_deref() {
            Some("button" | "submit") => tag.attribute("value").map(str::to_owned),
            _ => tag.text.clone(),
        };
        let Some(text) = text else { continue };
        if let Some(why) = decides(&text, options) {
            found.push(Problem::at(html, tag.at, tag.place.as_ref(), format!("the button \"{}\" looks as if it {why}; only the member decides, with the app's own control.", shortened(&text)), "name the button for what it shows (\"Show the costs\", \"What A changes\"), and say which option you propose in words and with the recommend message."));
        }
    }
    found
}

/// Why a control named `text` looks as if it decided, if it does.
fn decides(text: &str, options: &[AskOption]) -> Option<&'static str> {
    let lower = text.trim().to_lowercase();
    let first = lower
        .split(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or("");
    if DECIDING.contains(&first) {
        return Some("decided or sent something");
    }
    options
        .iter()
        .any(|option| {
            lower == option.key.to_lowercase() || lower == option.text.trim().to_lowercase()
        })
        .then_some("chose an option")
}

fn scripts(html: &str, read: &Read, options: &[AskOption]) -> Vec<Problem> {
    let mut found = Vec::new();
    for script in &read.scripts {
        for (needle, why) in UNREACHABLE {
            for (offset, _) in script.text.match_indices(needle) {
                let before = script.text[..offset].chars().next_back();
                let is_own_name =
                    before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '$');
                if !is_own_name {
                    found.push(Problem::at(
                        html,
                        script.at + offset,
                        script.place.as_ref(),
                        format!("{needle} in the script: {why}."),
                        "take it out; the page reads whole without it.",
                    ));
                }
            }
        }
        for (offset, _) in script.text.match_indices("postMessage(") {
            let call = &script.text[offset
                ..script.text[offset..]
                    .find(')')
                    .map_or(script.text.len(), |end| offset + end)];
            if let Some(problem) = message_problem(call, options) {
                found.push(Problem::at(html, script.at + offset, script.place.as_ref(), problem, "send only parent.postMessage({ agency: 'recommend', option: '<an option's key>' }, '*'), once."));
            }
        }
    }
    found
}

/// What is wrong with a `postMessage(…)` call, if anything: the page's one message recommends an option of the request.
fn message_problem(call: &str, options: &[AskOption]) -> Option<String> {
    if !call.contains("recommend") {
        return Some("a message other than the recommend message reaches nothing.".into());
    }
    let after = call
        .split_once("option")?
        .1
        .trim_start_matches([' ', ':', '\'', '"']);
    let key: String = after
        .chars()
        .take_while(|c| !matches!(c, '\'' | '"' | ',' | '}' | ' '))
        .collect();
    let is_literal = call
        .split_once("option")?
        .1
        .trim_start_matches([' ', ':'])
        .starts_with(['\'', '"']);
    let is_known = options.iter().any(|option| option.key == key);
    (is_literal && !options.is_empty() && !is_known).then(|| format!("the recommend message names '{key}', which is not the key of one of the request's options."))
}

fn places(read: &Read, options: &[AskOption]) -> Vec<Problem> {
    let ids: Vec<&str> = read
        .tags
        .iter()
        .filter_map(|tag| tag.attribute("id"))
        .collect();
    if ids.is_empty() {
        return vec![Problem::whole("the page has no named place, so the member cannot comment on a part of it.", "give each part worth a comment (a section, a chart, a table, each option) an element of its own with an id of lowercase words joined by hyphens and a visible heading.")];
    }
    options
        .iter()
        .filter(|option| !ids.iter().any(|id| holds_key(id, &option.key)))
        .map(|option| Problem::whole(format!("the option '{}' has no place of its own in the page.", option.key), format!("give it an element with id=\"{}\" and a heading, which says what choosing it changes.", place_of(&option.key))))
        .collect()
}

/// Whether the id names the option `key`: the key is one of its hyphen-joined words, or the whole id is the option's place.
fn holds_key(id: &str, key: &str) -> bool {
    let place = place_of(key);
    let slug = &place["option-".len()..];
    id == place
        || id == slug
        || id.split('-').any(|word| word.eq_ignore_ascii_case(key))
        || id.contains(&format!("-{slug}"))
}

/// A value as an answer quotes it: at most 60 characters.
fn shortened(value: &str) -> String {
    let mut chars = value.chars();
    let first: String = chars.by_ref().take(60).collect();
    if chars.next().is_some() {
        format!("{first}…")
    } else {
        first
    }
}

#[cfg(test)]
mod tests;
