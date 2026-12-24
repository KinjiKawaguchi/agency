//! What a read of the maintenance plugin answers: a table with a row for each repository, a line for the halves that
//! could not be read, and the two measures the rules are evaluated on, each with its figure for every repository. A half
//! that could not be read is shown as that and never as 0, and a measure that depends on one is left out, so that its
//! rule is `unknown`.
use super::repository::Repository;
use super::spec::{OLDEST_UPDATE, URGENT_ALERTS};
use agency_proto::explanation::{CellTone, Part, Tone};
use agency_proto::plugin::{Measure, MeasureItem, ReadAnswer, Translations};
use agency_proto::target::TargetValue;
use agency_proto::Id;
use time::OffsetDateTime;

/// The open Dependabot alerts of a repository, by severity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Alerts {
    pub critical: u64,
    pub high: u64,
    pub medium: u64,
    pub low: u64,
}

/// The open dependency-update pull requests of a repository: how many, and when the oldest was opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Updates {
    pub open: u64,
    pub oldest: Option<OffsetDateTime>,
}

/// What was read of one repository; each half is read on its own and is `None` when it could not be.
#[derive(Debug)]
pub struct RepositoryRead {
    pub repository: Repository,
    pub alerts: Option<Alerts>,
    pub updates: Option<Updates>,
}

const FIRST_URGENT_COLUMN: u32 = 1;
/// `Critical` and `High`: the cells that carry a tone.
const URGENT_COLUMNS: u32 = 2;

/// The language a rendering of the parts is in. The figures, the tones and the measures are the same in both.
#[derive(Clone, Copy)]
enum Tongue {
    English,
    Japanese,
}

impl Tongue {
    fn title(self) -> &'static str {
        match self {
            Self::English => "Maintenance state",
            Self::Japanese => "保守の状態",
        }
    }

    fn columns(self) -> Vec<String> {
        let columns = match self {
            Self::English => ["Repository", "Critical", "High", "Medium", "Low", "Updates"],
            Self::Japanese => ["リポジトリ", "緊急", "高", "中", "低", "更新"],
        };
        columns.map(str::to_owned).to_vec()
    }

    fn cannot_be_read(self) -> &'static str {
        match self {
            Self::English => "cannot be read",
            Self::Japanese => "読めません",
        }
    }

    fn updates(self, open: u64, oldest_days: Option<u64>) -> String {
        match (self, oldest_days) {
            (_, None) => open.to_string(),
            (Self::English, Some(days)) => format!("{open}, oldest {days} d"),
            (Self::Japanese, Some(days)) => format!("{open} 件、最古は {days} 日前"),
        }
    }

    fn unreadable_note(self, alerts: usize, updates: usize, of: usize) -> String {
        match self {
            Self::English => format!(
                "Alerts of {alerts} and update pull requests of {updates} of the {of} repositories could not be read; they are not counted as 0."
            ),
            Self::Japanese => format!(
                "{of} 件のリポジトリのうち、アラートを読めなかったのは {alerts} 件、更新のプルリクエストを読めなかったのは {updates} 件です。0 とは数えていません。"
            ),
        }
    }
}

/// The answer: the parts in English and in Japanese from the one read, and the measures once.
pub fn answer(reads: &[RepositoryRead], now: OffsetDateTime) -> ReadAnswer {
    ReadAnswer {
        parts: parts(reads, now, Tongue::English),
        translations: Some(Translations {
            ja: parts(reads, now, Tongue::Japanese),
        }),
        measures: measures(reads, now),
        numbers: vec![],
        unread: vec![],
        nothing_to_count: vec![],
        counted_elsewhere: vec![],
        no_team_or_repository: vec![],
        shared_repository: vec![],
    }
}

fn parts(reads: &[RepositoryRead], now: OffsetDateTime, tongue: Tongue) -> Vec<Part> {
    let table = Part::Table {
        title: Some(tongue.title().to_owned()),
        columns: tongue.columns(),
        rows: reads.iter().map(|one| row(one, now, tongue)).collect(),
        recommended: None,
        tones: Some(tones(reads)),
    };
    let mut parts = vec![table];
    if let Some(text) = unreadable_note(reads, tongue) {
        parts.push(Part::Text {
            title: None,
            text,
            tone: Some(Tone::Warn),
        });
    }
    parts
}

fn row(one: &RepositoryRead, now: OffsetDateTime, tongue: Tongue) -> Vec<String> {
    let mut cells = vec![one.repository.full_name()];
    match &one.alerts {
        Some(alerts) => cells.extend(
            [alerts.critical, alerts.high, alerts.medium, alerts.low].map(|n| n.to_string()),
        ),
        None => cells.extend(std::iter::repeat_n(tongue.cannot_be_read().to_owned(), 4)),
    }
    cells.push(match &one.updates {
        Some(updates) => updates_cell(updates, now, tongue),
        None => tongue.cannot_be_read().to_owned(),
    });
    cells
}

fn updates_cell(updates: &Updates, now: OffsetDateTime, tongue: Tongue) -> String {
    let oldest_days = updates
        .oldest
        .map(|oldest| age_seconds(oldest, now) / 86_400);
    tongue.updates(updates.open, oldest_days)
}

/// The tones of the `Critical` and `High` cells: `good` for none open, `warn` for any open and for a cell that could
/// not be read. The other cells are not toned.
fn tones(reads: &[RepositoryRead]) -> Vec<CellTone> {
    let counts = |alerts: &Alerts| [alerts.critical, alerts.high];
    reads
        .iter()
        .enumerate()
        .flat_map(|(row, one)| {
            (0..URGENT_COLUMNS).map(move |offset| {
                let count = one
                    .alerts
                    .as_ref()
                    .map(|alerts| counts(alerts)[offset as usize]);
                CellTone {
                    row: u32::try_from(row).unwrap_or(u32::MAX),
                    column: FIRST_URGENT_COLUMN + offset,
                    tone: if count == Some(0) {
                        Tone::Good
                    } else {
                        Tone::Warn
                    },
                }
            })
        })
        .collect()
}

fn unreadable_note(reads: &[RepositoryRead], tongue: Tongue) -> Option<String> {
    let alerts = reads.iter().filter(|one| one.alerts.is_none()).count();
    let updates = reads.iter().filter(|one| one.updates.is_none()).count();
    (alerts + updates > 0).then(|| tongue.unreadable_note(alerts, updates, reads.len()))
}

/// Whole seconds from `then` to `now`, never below 0.
fn age_seconds(then: OffsetDateTime, now: OffsetDateTime) -> u64 {
    u64::try_from((now - then).whole_seconds()).unwrap_or(0)
}

/// The two measures with the figure of each repository, each left out when a repository's half it depends on could not
/// be read, and both when there is no repository: nothing was read then, and a rule is never kept by that.
fn measures(reads: &[RepositoryRead], now: OffsetDateTime) -> Vec<Measure> {
    if reads.is_empty() {
        return vec![];
    }
    let urgent = reads
        .iter()
        .map(|one| {
            let alerts = one.alerts.as_ref()?;
            Some((one.repository.full_name(), alerts.critical + alerts.high))
        })
        .collect::<Option<Vec<_>>>();
    let oldest = reads
        .iter()
        .map(|one| {
            let updates = one.updates.as_ref()?;
            let age = updates.oldest.map_or(0, |at| age_seconds(at, now));
            Some((one.repository.full_name(), age))
        })
        .collect::<Option<Vec<_>>>();
    [
        (URGENT_ALERTS, urgent, Total::Sum),
        (OLDEST_UPDATE, oldest, Total::Largest),
    ]
    .into_iter()
    .filter_map(|(name, figures, total)| Some(measure(name, &figures?, total)))
    .collect()
}

/// How the figures of the repositories make the one of the measure.
#[derive(Clone, Copy)]
enum Total {
    Sum,
    Largest,
}

fn measure(name: &str, figures: &[(String, u64)], total: Total) -> Measure {
    let values = figures.iter().map(|(_, value)| *value);
    let value = match total {
        Total::Sum => values.sum(),
        Total::Largest => values.max().unwrap_or(0),
    };
    let items = figures
        .iter()
        .map(|(repository, value)| MeasureItem::new(repository.clone(), target(*value)))
        .collect();
    Measure::new(
        Id::parse(name).expect("a built-in measure is an id"),
        target(value),
    )
    .with_items(items)
}

fn target(value: u64) -> TargetValue {
    TargetValue::parse(&value.to_string()).expect("a count is a target value")
}
