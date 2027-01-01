//! What the item screen draws of a request's `explanation` (protocol.md, "Rich requests"), as the web's `modelOf`
//! (`web/src/entities/explanation/model/model.ts`). The explanation is read as the node gave it, untrusted: a part of a type
//! this app does not know, or that lacks what it is drawn from, is left out, and so is a text with nothing in it, so that
//! one part never takes the open request down with it.
use desktop_client::{printable, printable_text};
use serde_json::{Map, Value};

type Dict = Map<String, Value>;

/// The most characters (UTF-16 units, as the web counts them) of a mock's HTML that the node keeps (protocol.md,
/// "Mocks"); a mock with more, or with none, is told as a text.
pub const MOCK_HTML_LIMIT: usize = 60_000;

/// The most decimals a bar's number is written with.
const MOST_DECIMALS: i64 = 3;

#[derive(Clone, Debug, PartialEq)]
pub struct Explanation {
    pub summary: Option<String>,
    /// What the request's page says in words (protocol.md, "Request pages"). The app draws no HTML, so the page, the
    /// request's main body, is told by its `fallback`, right after the summary as in the explanation's plain text.
    pub page: Option<String>,
    pub background: Background,
    /// In the order the author gave them.
    pub parts: Vec<Part>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Background {
    pub about: Option<String>,
    pub why_now: Option<String>,
    pub if_nobody_decides: Option<String>,
    pub terms: Vec<Term>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Term {
    pub term: String,
    pub meaning: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Text {
        title: Option<String>,
        text: String,
    },
    Delta {
        title: Option<String>,
        rows: Vec<DeltaRow>,
    },
    /// Every row is as wide as `columns`. `recommended` is a column from 1 (the first names the rows).
    Table {
        title: Option<String>,
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
        recommended: Option<usize>,
    },
    Bars {
        title: Option<String>,
        unit: Option<String>,
        items: Vec<Bar>,
    },
    Checklist {
        title: Option<String>,
        items: Vec<Check>,
    },
    /// A mock with HTML to show. The app draws no HTML: it tells the mock in its words, as the web tells one it
    /// could not draw.
    Mock {
        title: Option<String>,
        fallback: String,
    },
    Caution {
        text: String,
    },
    Source {
        text: String,
    },
}

/// A row of a delta: what changes, from what (`before`) and to what (`after`), as display text.
#[derive(Clone, Debug, PartialEq)]
pub struct DeltaRow {
    pub label: String,
    pub before: String,
    pub after: String,
    pub effect: Option<Effect>,
}

/// The author's claim that a change is for the better or for the worse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Better,
    Worse,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub label: String,
    /// The number as it is written: the integer `value` over 10 to the power of the decimals.
    pub number: String,
    /// How much of the bar is filled, from 0 to 1.
    pub fill: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    pub text: String,
    pub is_done: bool,
}

/// A line of the author's: made printable, and nothing when it holds nothing.
fn line_of(value: Option<&Value>) -> Option<String> {
    let text = value?.as_str()?;
    (!text.trim().is_empty()).then(|| printable(text).trim().to_owned())
}

/// A text of the author's, its line breaks kept: made printable, and nothing when it holds nothing.
fn text_of(value: Option<&Value>) -> Option<String> {
    let text = value?.as_str()?;
    (!text.trim().is_empty()).then(|| printable_text(text).trim().to_owned())
}

/// A cell: it may be empty (the first header of a table is), so an empty one is kept as it is.
fn cell_of(value: &Value) -> String {
    value.as_str().map(printable).unwrap_or_default()
}

fn records_of(value: Option<&Value>) -> impl Iterator<Item = &Dict> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
}

/// `value` over 10 to the power of `decimals`, written out from the integer's digits (7.4 is 74 with one decimal).
pub fn number_text(value: u64, decimals: usize) -> String {
    if decimals == 0 {
        return value.to_string();
    }
    let digits = format!("{value:0>width$}", width = decimals + 1);
    let (whole, fraction) = digits.split_at(digits.len() - decimals);
    format!("{whole}.{fraction}")
}

fn bars_of(part: &Dict) -> Option<Part> {
    let raw: Vec<(String, u64)> = records_of(part.get("items"))
        .filter_map(|item| Some((line_of(item.get("label"))?, item.get("value")?.as_u64()?)))
        .collect();
    let largest = raw.iter().map(|(_, value)| *value).max()?;
    let decimals = part
        .get("decimals")
        .and_then(Value::as_i64)
        .map_or(0, |decimals| decimals.clamp(0, MOST_DECIMALS)) as usize;
    // `max` is the value that fills a bar, in the unit of `value`; none (or 0, which the node refuses) scales to the
    // largest item.
    let fills = part
        .get("max")
        .and_then(Value::as_f64)
        .filter(|max| *max > 0.0)
        .unwrap_or(largest as f64);
    let items = raw
        .into_iter()
        .map(|(label, value)| Bar {
            label,
            number: number_text(value, decimals),
            fill: if fills == 0.0 {
                0.0
            } else {
                (value as f64 / fills).min(1.0)
            },
        })
        .collect();
    Some(Part::Bars {
        title: line_of(part.get("title")),
        unit: line_of(part.get("unit")),
        items,
    })
}

fn table_of(part: &Dict) -> Option<Part> {
    let columns: Vec<String> = part
        .get("columns")
        .and_then(Value::as_array)
        .map(|columns| columns.iter().map(cell_of).collect())
        .unwrap_or_default();
    let rows: Vec<Vec<String>> = part
        .get("rows")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_array)
        .filter(|row| row.len() == columns.len())
        .map(|row| row.iter().map(cell_of).collect())
        .collect();
    if columns.is_empty() || rows.is_empty() {
        return None;
    }
    let recommended = part
        .get("recommended")
        .and_then(Value::as_u64)
        .and_then(|marked| usize::try_from(marked).ok())
        .filter(|marked| (1..columns.len()).contains(marked));
    Some(Part::Table {
        title: line_of(part.get("title")),
        columns,
        rows,
        recommended,
    })
}

fn effect_of(value: Option<&Value>) -> Option<Effect> {
    match value?.as_str()? {
        "better" => Some(Effect::Better),
        "worse" => Some(Effect::Worse),
        _ => None,
    }
}

fn delta_of(part: &Dict) -> Option<Part> {
    let rows: Vec<DeltaRow> = records_of(part.get("rows"))
        .filter_map(|row| {
            Some(DeltaRow {
                label: line_of(row.get("label"))?,
                before: line_of(row.get("from"))?,
                after: line_of(row.get("to"))?,
                effect: effect_of(row.get("effect")),
            })
        })
        .collect();
    (!rows.is_empty()).then(|| Part::Delta {
        title: line_of(part.get("title")),
        rows,
    })
}

fn checklist_of(part: &Dict) -> Option<Part> {
    let items: Vec<Check> = records_of(part.get("items"))
        .filter_map(|item| {
            Some(Check {
                text: line_of(item.get("text"))?,
                is_done: item.get("done") == Some(&Value::Bool(true)),
            })
        })
        .collect();
    (!items.is_empty()).then(|| Part::Checklist {
        title: line_of(part.get("title")),
        items,
    })
}

/// A mock is told in its words; one that has no HTML to show, or too much, is a text; one without words is left out.
fn mock_of(part: &Dict) -> Option<Part> {
    let fallback = text_of(part.get("fallback"))?;
    let title = line_of(part.get("title"));
    let has_html = part
        .get("html")
        .and_then(Value::as_str)
        .is_some_and(|html| {
            !html.trim().is_empty() && html.encode_utf16().count() <= MOCK_HTML_LIMIT
        });
    Some(if has_html {
        Part::Mock { title, fallback }
    } else {
        Part::Text {
            title,
            text: fallback,
        }
    })
}

/// One part as it is drawn, or nothing when its type is not known here or it has nothing to draw.
fn part_of(part: &Dict) -> Option<Part> {
    match part.get("type")?.as_str()? {
        "text" => Some(Part::Text {
            title: line_of(part.get("title")),
            text: text_of(part.get("text"))?,
        }),
        "caution" => Some(Part::Caution {
            text: text_of(part.get("text"))?,
        }),
        "source" => Some(Part::Source {
            text: text_of(part.get("text"))?,
        }),
        "delta" => delta_of(part),
        "table" => table_of(part),
        "bars" => bars_of(part),
        "checklist" => checklist_of(part),
        "mock" => mock_of(part),
        _ => None,
    }
}

fn background_of(background: Option<&Value>) -> Background {
    let Some(given) = background.and_then(Value::as_object) else {
        return Background::default();
    };
    let terms = records_of(given.get("terms"))
        .filter_map(|entry| {
            Some(Term {
                term: line_of(entry.get("term"))?,
                meaning: text_of(entry.get("meaning"))?,
            })
        })
        .collect();
    Background {
        about: text_of(given.get("about")),
        why_now: text_of(given.get("whyNow")),
        if_nobody_decides: text_of(given.get("ifNobodyDecides")),
        terms,
    }
}

/// The words of the request's page, or none when it has no page or the page says nothing.
fn page_of(page: Option<&Value>) -> Option<String> {
    text_of(page?.get("fallback"))
}

impl Background {
    fn is_empty(&self) -> bool {
        self.about.is_none()
            && self.why_now.is_none()
            && self.if_nobody_decides.is_none()
            && self.terms.is_empty()
    }
}

impl Explanation {
    /// What is drawn of an explanation, in the order it is given; one with nothing to draw is none, and the screen
    /// keeps the request's `context`.
    pub fn of(explanation: &Value) -> Option<Self> {
        let explanation = explanation.as_object()?;
        let summary = line_of(explanation.get("summary"));
        let page = page_of(explanation.get("page"));
        let background = background_of(explanation.get("background"));
        let parts: Vec<Part> = explanation
            .get("parts")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
            .filter_map(part_of)
            .collect();
        if summary.is_none() && page.is_none() && background.is_empty() && parts.is_empty() {
            return None;
        }
        Some(Self {
            summary,
            page,
            background,
            parts,
        })
    }
}

impl Part {
    /// Text, a table, a mock, a caution and a source take the whole width; the others are small and stand two to a
    /// row where the width allows.
    fn is_wide_kind(&self) -> bool {
        matches!(
            self,
            Self::Text { .. }
                | Self::Table { .. }
                | Self::Mock { .. }
                | Self::Caution { .. }
                | Self::Source { .. }
        )
    }
}

/// For each part, whether it is drawn across the whole width: a small part that stands alone between wide ones would
/// leave half a row empty.
pub fn wide_flags(parts: &[Part]) -> Vec<bool> {
    let is_wide_at = |index: Option<usize>| {
        index
            .and_then(|index| parts.get(index))
            .is_none_or(Part::is_wide_kind)
    };
    (0..parts.len())
        .map(|index| {
            parts[index].is_wide_kind()
                || (is_wide_at(index.checked_sub(1)) && is_wide_at(Some(index + 1)))
        })
        .collect()
}
