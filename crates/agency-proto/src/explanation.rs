//! The typed explanation of a request (`Request.explanation`, agency#1181): a summary, the background a reader with no
//! context needs, and parts from a closed catalog that the apps draw themselves. It is plain data: text, booleans and
//! non-negative integers, no markup, no links, no images, and no floats, so its canonical JSON is the same on every
//! client and node. The one exception is the page of a `mock` part, which the apps draw only in a sandbox. See "Rich
//! requests" and "Mocks" in docs/protocol.md.
use crate::org::{has_hidden, hidden_in};
use crate::page::Page;
use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

/// The limits, in characters for text. A view that has an explanation beyond them keeps the request and leaves the
/// explanation out (`TeamView::settled`).
pub mod limits {
    /// The sentence that says what is to be decided.
    pub const SUMMARY: usize = 300;
    /// Each of the three texts of the background.
    pub const BACKGROUND: usize = 1_000;
    pub const TERMS: usize = 20;
    pub const TERM: usize = 80;
    pub const MEANING: usize = 300;
    pub const PARTS: usize = 20;
    /// The title of a part.
    pub const TITLE: usize = 100;
    /// A `text` part.
    pub const TEXT: usize = 2_000;
    /// A `caution` part.
    pub const CAUTION: usize = 1_000;
    /// A `source` part.
    pub const SOURCE: usize = 300;
    pub const DELTA_ROWS: usize = 12;
    pub const DELTA_LABEL: usize = 100;
    /// What a delta row changes from and to.
    pub const DELTA_VALUE: usize = 60;
    pub const TABLE_COLUMNS: usize = 6;
    pub const TABLE_ROWS: usize = 30;
    pub const TABLE_CELL: usize = 120;
    pub const BARS_ITEMS: usize = 20;
    pub const BARS_LABEL: usize = 60;
    pub const BARS_UNIT: usize = 12;
    /// A value of `bars` has at most this many decimals.
    pub const BARS_DECIMALS: u8 = 3;
    pub const CHECKLIST_ITEMS: usize = 30;
    pub const CHECKLIST_TEXT: usize = 200;
    /// The page of a `mock` part. It is not counted in `WHOLE`.
    pub const MOCK_HTML: usize = 60_000;
    /// At most this many `mock` parts in an explanation.
    pub const MOCKS: usize = 2;
    /// One `data:` source of an `audio` in a mock's page, in characters of the attribute. The page is the author's and the node
    /// never reads it: a client takes out a source beyond this (`docs/protocol.md`, "Mocks", "Sound").
    pub const MOCK_AUDIO_SOURCE: usize = 40_000;
    /// The only types a mock's `data:` audio source may have; a client takes out a source of another type. The type is a label: a media
    /// element picks its decoder by the bytes, so this does not narrow what is decoded (`docs/protocol.md`, "Sound").
    pub const MOCK_AUDIO_TYPES: [&str; 2] = ["audio/mp4", "audio/ogg"];
    /// The pages of the mocks of one view together, in bytes of canonical JSON, so that a view with many stays well
    /// within what a node takes from another (2 MiB): a view's mocks beyond it are left out, in the order of its
    /// requests.
    pub const MOCKS_IN_VIEW_BYTES: usize = 512 * 1024;
    /// What a `mock` part shows, said in words.
    pub const MOCK_FALLBACK: usize = 1_000;
    /// The whole explanation, as canonical JSON.
    pub const WHOLE: usize = 30_000;
}

/// The part types this release draws. A part of another type is dropped when a view is read, and refused when a
/// request is filed.
pub const PART_TYPES: [&str; 8] = [
    "text",
    "delta",
    "table",
    "bars",
    "checklist",
    "caution",
    "source",
    "mock",
];

/// What a reader with no context needs to decide. `summary` and the three texts of the background are required
/// members and may be empty: a node checks the shape and the limits, and a stricter rule belongs to where a
/// request is filed, so that requests already kept stay as they are.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Explanation {
    /// One sentence: what is to be decided.
    pub summary: String,
    pub background: Background,
    /// In the order to draw. A part of a type this release does not know is left out when the view is read.
    #[serde(deserialize_with = "known_parts")]
    pub parts: Vec<Part>,
    /// The request's main body as a page the clients draw in a frame of its own (capability `requestPages`, see
    /// "Request pages" in protocol.md). A page that does not parse is read as none, and the rest stays.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::page::page_or_none"
    )]
    #[ts(optional)]
    pub page: Option<Page>,
}

/// What it is about, why it is asked now, what happens if nobody decides, and the words used.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct Background {
    pub about: String,
    pub why_now: String,
    pub if_nobody_decides: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terms: Option<Vec<Term>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Term {
    pub term: String,
    pub meaning: String,
}

/// How a client draws a text part or a table cell: one of two words the node checks, never a colour and never a word of
/// a plugin's. A client draws nothing special for a part that has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Tone {
    /// What is kept, or well.
    Good,
    /// What needs the owner's eye.
    Warn,
}

/// The tone of one cell of a table part's rows (the header is never toned): `row` counts the rows from 0, `column` the
/// columns from 0, the first included.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CellTone {
    pub row: u32,
    pub column: u32,
    pub tone: Tone,
}

/// One part of an explanation, by `type`. Texts are plain: a client draws them as text, never as markup. The one
/// exception is a mock's `html`, which a client draws only in the sandbox of "Mocks" in protocol.md.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub enum Part {
    /// A paragraph.
    Text {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        text: String,
        /// Only a plugin's panel sets it ("Plugins" in docs/protocol.md); a request's explanation has none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tone: Option<Tone>,
    },
    /// Numbers that change: a row says what changes, from what and to what.
    Delta {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        rows: Vec<DeltaRow>,
    },
    /// Cells in rows under columns. The first column holds the names of the rows and its header may be empty.
    /// `recommended` is the index (from 0, counting that first column, so at least 1) of the column of the option
    /// the author recommends.
    Table {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        recommended: Option<u32>,
        /// The tones of cells, at most one for a cell. Only a plugin's panel sets it; a request's explanation has none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tones: Option<Vec<CellTone>>,
    },
    /// Values to compare by length. A value is `value` divided by 10 to the power of `decimals`, so that it is
    /// an integer on the wire. `max` is the value that fills a bar (the largest value when absent).
    Bars {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        items: Vec<BarsItem>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        decimals: Option<u8>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
    },
    /// What is done and what is not.
    Checklist {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        items: Vec<ChecklistItem>,
    },
    /// Something to take care of before deciding.
    Caution { text: String },
    /// Where the numbers or the claims come from.
    Source { text: String },
    /// A static page that shows what a design would look like: an HTML document with its CSS inline and its images as
    /// `data:` URIs. `fallback` says in words what it shows, for a reader that does not draw it, and is in the
    /// request's plain text.
    Mock {
        title: String,
        html: String,
        fallback: String,
    },
}

/// A row of a `delta` part. The values are display text (`±8.0%`, `$4`), since the unit differs by row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct DeltaRow {
    pub label: String,
    pub from: String,
    pub to: String,
    /// Whether the change is good or bad news. Absent is neutral, and so is a word a later release adds.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "known_effect"
    )]
    pub effect: Option<Effect>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Effect {
    Better,
    Worse,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BarsItem {
    pub label: String,
    pub value: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChecklistItem {
    pub text: String,
    pub done: bool,
}

/// The parts of the types this release knows. A part of a known type that does not parse fails the whole read, as
/// any malformed field does; a part of another type (a newer release's) is left out, and the explanation stays.
fn known_parts<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Part>, D::Error> {
    use serde::de::Error;
    let values = Vec::<serde_json::Value>::deserialize(deserializer)?;
    let mut parts = Vec::new();
    for value in values {
        let kind = value
            .get("type")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| D::Error::custom("a part has no type"))?;
        if PART_TYPES.contains(&kind) {
            parts.push(serde_json::from_value(value).map_err(D::Error::custom)?);
        }
    }
    Ok(parts)
}

/// An `effect` this release knows, or none: a later release may add a word, and a row must still be read.
fn known_effect<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Effect>, D::Error> {
    let word = Option::<String>::deserialize(deserializer)?;
    Ok(match word.as_deref() {
        Some("better") => Some(Effect::Better),
        Some("worse") => Some(Effect::Worse),
        _ => None,
    })
}

/// The path to the first thing in `written` that `kept` does not have as it is, or `None`. A name in the path is cut to
/// 40 characters and made printable, since the agent chose it.
fn first_difference(
    written: &serde_json::Value,
    kept: &serde_json::Value,
    path: &str,
) -> Option<String> {
    use serde_json::Value;
    match (written, kept) {
        (Value::Object(written), Value::Object(kept)) => {
            written.iter().find_map(|(name, value)| {
                let name: String = name.chars().take(40).collect();
                let here = format!("{path}.{}", crate::org::printable(&name));
                match kept.get(name.as_str()) {
                    Some(one) => first_difference(value, one, &here),
                    None => Some(here),
                }
            })
        }
        (Value::Array(written), Value::Array(kept)) if written.len() == kept.len() => written
            .iter()
            .zip(kept)
            .enumerate()
            .find_map(|(at, (written, kept))| {
                first_difference(written, kept, &format!("{path}[{at}]"))
            }),
        (written, kept) if written == kept => None,
        _ => Some(path.to_owned()),
    }
}

fn within(what: &str, text: &str, limit: usize) -> Result<(), String> {
    if text.chars().count() > limit {
        return Err(format!("{what} is longer than {limit} characters"));
    }
    Ok(())
}

fn at_most<T>(what: &str, items: &[T], limit: usize) -> Result<(), String> {
    if items.len() > limit {
        return Err(format!("{what} has more than {limit} entries"));
    }
    Ok(())
}

/// A line of text: within the limit, with no hidden character (a control character, a newline included).
fn line(what: &str, text: &str, limit: usize) -> Result<(), String> {
    within(what, text, limit)?;
    if has_hidden(text) {
        return Err(format!("{what} holds a control or hidden character"));
    }
    Ok(())
}

/// A paragraph: a line that may also hold newlines.
fn paragraph(what: &str, text: &str, limit: usize) -> Result<(), String> {
    within(what, text, limit)?;
    if hidden_in(text).iter().any(|c| *c != '\n') {
        return Err(format!("{what} holds a control or hidden character"));
    }
    Ok(())
}

impl Explanation {
    /// An explanation as an agent wrote it, read for the entry that files a request: strictly, so that a part of a type
    /// that is not in the catalog (a typo is likely) is refused with the types there are, and not left out as a view
    /// leaves out a newer release's.
    ///
    /// Nothing the read leaves out is let through: a member no type has (a typo in an optional member is the likely
    /// one), an `effect` word this release does not read, or any other difference between what was written and what
    /// the typed explanation writes out again is refused, naming it.
    pub fn from_value_strictly(value: &serde_json::Value) -> Result<Self, String> {
        let explanation = Self::read_strictly(value)?;
        let kept = serde_json::to_value(&explanation)
            .map_err(|error| format!("the explanation does not encode: {error}"))?;
        match first_difference(value, &kept, "explanation") {
            Some(path) => Err(format!(
                "{path} is not understood: no such member, or a word this release does not read"
            )),
            None => Ok(explanation),
        }
    }

    fn read_strictly(value: &serde_json::Value) -> Result<Self, String> {
        let parts = value
            .get("parts")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten();
        for part in parts {
            match part.get("type").and_then(serde_json::Value::as_str) {
                Some(kind) if PART_TYPES.contains(&kind) => {}
                Some(_) => {
                    return Err(format!(
                        "a part has a type that is none of {}",
                        PART_TYPES.join(", ")
                    ))
                }
                None => return Err("a part has no type".into()),
            }
        }
        serde_json::from_value(value.clone()).map_err(|error| format!("the explanation: {error}"))
    }

    /// The text that stands for the explanation where a reader knows no parts: the summary, then the three texts of the
    /// background that are not empty, then the text of each `caution` part, then the fallback of each `mock` part, then
    /// each term as `term: meaning`, one to a line. It stops before the piece that would take it beyond `context_limit`
    /// characters, so the summary is always there, and a caution comes before the terms but after the background: a
    /// background that fills the limit leaves it out.
    pub fn plain_text(&self, context_limit: usize) -> String {
        let background = &self.background;
        let terms = background.terms.iter().flatten();
        let page = self.page.iter().map(|page| page.fallback.clone());
        let pieces = std::iter::once(self.summary.clone())
            .chain(page)
            .chain(
                [
                    &background.about,
                    &background.why_now,
                    &background.if_nobody_decides,
                ]
                .into_iter()
                .cloned(),
            )
            .chain(self.parts.iter().filter_map(|part| match part {
                Part::Caution { text } => Some(text.clone()),
                _ => None,
            }))
            .chain(self.parts.iter().filter_map(|part| match part {
                Part::Mock { fallback, .. } => Some(fallback.clone()),
                _ => None,
            }))
            .chain(terms.map(|term| format!("{}: {}", term.term, term.meaning)))
            .filter(|piece| !piece.is_empty());
        let mut text = String::new();
        let mut count = 0;
        for piece in pieces {
            let size = piece.chars().count() + usize::from(!text.is_empty());
            if count + size > context_limit {
                break;
            }
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&piece);
            count += size;
        }
        text
    }

    /// The request's `context` begins with the summary, once the white space before each is left out, so that an app
    /// that draws the explanation and one that shows only `context` never read different texts.
    pub fn check_context(&self, context: &str) -> Result<(), String> {
        if context.trim_start().starts_with(self.summary.trim_start()) {
            return Ok(());
        }
        Err("the request's context does not begin with the summary of its explanation".into())
    }

    /// Checks the explanation against `limits`, and says what is over.
    pub fn check_limits(&self) -> Result<(), String> {
        line("the summary", &self.summary, limits::SUMMARY)?;
        let background = &self.background;
        paragraph(
            "the background's about",
            &background.about,
            limits::BACKGROUND,
        )?;
        paragraph(
            "the background's whyNow",
            &background.why_now,
            limits::BACKGROUND,
        )?;
        paragraph(
            "the background's ifNobodyDecides",
            &background.if_nobody_decides,
            limits::BACKGROUND,
        )?;
        let terms = background.terms.as_deref().unwrap_or_default();
        at_most("the background's terms", terms, limits::TERMS)?;
        for term in terms {
            line("a term", &term.term, limits::TERM)?;
            line("a term's meaning", &term.meaning, limits::MEANING)?;
        }
        at_most("an explanation's parts", &self.parts, limits::PARTS)?;
        self.parts.iter().try_for_each(Part::check_limits)?;
        if self.parts.iter().any(Part::has_tone) {
            return Err("a request's explanation has no tone: only a plugin's panel does".into());
        }
        self.check_mocks()?;
        if let Some(page) = &self.page {
            page.check_limits()?;
        }
        let whole = crate::canonical::canonical_of(&self.with_empty_pages())
            .map_err(|error| format!("an explanation does not encode: {error}"))?;
        within("an explanation", &whole, limits::WHOLE)
    }

    fn pages(&self) -> impl Iterator<Item = &String> {
        self.parts.iter().filter_map(|part| match part {
            Part::Mock { html, .. } => Some(html),
            _ => None,
        })
    }

    fn check_mocks(&self) -> Result<(), String> {
        if self.pages().count() > limits::MOCKS {
            return Err(format!(
                "an explanation has more than {} mock parts",
                limits::MOCKS
            ));
        }
        Ok(())
    }

    /// The explanation with the page of each mock and its own page's HTML empty: what `WHOLE` counts.
    fn with_empty_pages(&self) -> Self {
        let parts = self
            .parts
            .iter()
            .map(|part| match part {
                Part::Mock {
                    title, fallback, ..
                } => Part::Mock {
                    title: title.clone(),
                    html: String::new(),
                    fallback: fallback.clone(),
                },
                other => other.clone(),
            })
            .collect();
        let page = self.page.as_ref().map(|page| Page {
            html: String::new(),
            fallback: page.fallback.clone(),
        });
        Self {
            parts,
            page,
            ..self.clone()
        }
    }

    /// The bytes that its page takes in canonical JSON, which a view counts against `PAGES_IN_VIEW_BYTES`.
    pub fn page_bytes(&self) -> usize {
        self.page.as_ref().map_or(0, Page::bytes)
    }

    /// The explanation without its page: the fallback stays in the request's `context`.
    #[must_use]
    pub fn without_page(self) -> Self {
        Self { page: None, ..self }
    }

    /// The bytes that the pages of its mocks take in canonical JSON, which a view counts against
    /// `MOCKS_IN_VIEW_BYTES`.
    pub fn mock_bytes(&self) -> usize {
        self.pages()
            .map(|html| crate::canonical::canonical_of(html).map_or(usize::MAX, |text| text.len()))
            .fold(0, usize::saturating_add)
    }

    /// The explanation without its mock parts: their fallbacks stay in the request's `context`.
    #[must_use]
    pub fn without_mocks(self) -> Self {
        let parts = self
            .parts
            .into_iter()
            .filter(|part| !matches!(part, Part::Mock { .. }))
            .collect();
        Self { parts, ..self }
    }
}

impl Part {
    /// Checks the part against `limits`, and says what is over.
    pub(crate) fn check_limits(&self) -> Result<(), String> {
        match self {
            Part::Text { title, text, .. } => {
                check_title(title)?;
                paragraph("a text part", text, limits::TEXT)
            }
            Part::Delta { title, rows } => {
                check_title(title)?;
                at_most("a delta part's rows", rows, limits::DELTA_ROWS)?;
                for row in rows {
                    line("a delta row's label", &row.label, limits::DELTA_LABEL)?;
                    line("a delta row's from", &row.from, limits::DELTA_VALUE)?;
                    line("a delta row's to", &row.to, limits::DELTA_VALUE)?;
                }
                Ok(())
            }
            Part::Table {
                title,
                columns,
                rows,
                recommended,
                tones,
            } => check_table(title, columns, rows, *recommended, tones.as_deref()),
            Part::Bars {
                title,
                items,
                decimals,
                max,
                unit,
            } => check_bars(title, items, *decimals, *max, unit),
            Part::Checklist { title, items } => {
                check_title(title)?;
                at_most("a checklist's items", items, limits::CHECKLIST_ITEMS)?;
                items.iter().try_for_each(|item| {
                    line("a checklist item", &item.text, limits::CHECKLIST_TEXT)
                })
            }
            Part::Caution { text } => paragraph("a caution part", text, limits::CAUTION),
            Part::Source { text } => line("a source part", text, limits::SOURCE),
            Part::Mock {
                title,
                html,
                fallback,
            } => check_mock(title, html, fallback),
        }
    }
}

impl Part {
    /// Whether the part carries a tone (a text part's, or any cell's of a table).
    pub fn has_tone(&self) -> bool {
        match self {
            Part::Text { tone, .. } => tone.is_some(),
            Part::Table { tones, .. } => tones.as_ref().is_some_and(|tones| !tones.is_empty()),
            _ => false,
        }
    }
}

fn check_title(title: &Option<String>) -> Result<(), String> {
    title
        .as_deref()
        .map_or(Ok(()), |title| line("a part's title", title, limits::TITLE))
}

fn check_table(
    title: &Option<String>,
    columns: &[String],
    rows: &[Vec<String>],
    recommended: Option<u32>,
    tones: Option<&[CellTone]>,
) -> Result<(), String> {
    check_title(title)?;
    at_most("a table's columns", columns, limits::TABLE_COLUMNS)?;
    at_most("a table's rows", rows, limits::TABLE_ROWS)?;
    if columns.is_empty() {
        return Err("a table has no column".into());
    }
    for cell in columns.iter().chain(rows.iter().flatten()) {
        line("a table's cell", cell, limits::TABLE_CELL)?;
    }
    if rows.iter().any(|row| row.len() != columns.len()) {
        return Err("a table's row has as many cells as the table has columns".into());
    }
    if recommended.is_some_and(|index| index == 0 || index as usize >= columns.len()) {
        return Err("a table's recommended column is not one of its option columns".into());
    }
    check_tones(rows.len(), columns.len(), tones.unwrap_or_default())
}

/// Each tone names a cell of the table, and a cell has at most one.
fn check_tones(rows: usize, columns: usize, tones: &[CellTone]) -> Result<(), String> {
    let mut seen = std::collections::HashSet::new();
    for one in tones {
        if one.row as usize >= rows || one.column as usize >= columns {
            return Err("a table's tone is not of a cell of the table".into());
        }
        if !seen.insert((one.row, one.column)) {
            return Err("a table's cell has two tones".into());
        }
    }
    Ok(())
}

fn check_bars(
    title: &Option<String>,
    items: &[BarsItem],
    decimals: Option<u8>,
    max: Option<u32>,
    unit: &Option<String>,
) -> Result<(), String> {
    check_title(title)?;
    at_most("a bars part's items", items, limits::BARS_ITEMS)?;
    for item in items {
        line("a bars item's label", &item.label, limits::BARS_LABEL)?;
    }
    if decimals.is_some_and(|decimals| decimals > limits::BARS_DECIMALS) {
        return Err(format!(
            "a bars part has more than {} decimals",
            limits::BARS_DECIMALS
        ));
    }
    if max == Some(0) {
        return Err("a bars part's max is 0".into());
    }
    unit.as_deref().map_or(Ok(()), |unit| {
        line("a bars part's unit", unit, limits::BARS_UNIT)
    })
}

/// A mock has a title, a page and a fallback, none of them empty. The page may hold newlines and tabs, as HTML does, and
/// nothing else hidden; the node checks no more of it, since a client draws it only in its sandbox.
fn check_mock(title: &str, html: &str, fallback: &str) -> Result<(), String> {
    line("a mock part's title", title, limits::TITLE)?;
    within("a mock part's html", html, limits::MOCK_HTML)?;
    if hidden_in(html).iter().any(|c| !matches!(c, '\n' | '\t')) {
        return Err("a mock part's html holds a control or hidden character".into());
    }
    paragraph("a mock part's fallback", fallback, limits::MOCK_FALLBACK)?;
    if title.trim().is_empty() || html.trim().is_empty() || fallback.trim().is_empty() {
        return Err("a mock part has an empty title, html or fallback".into());
    }
    Ok(())
}
