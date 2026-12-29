//! The words of the plugin "development numbers", in English and in Japanese, and the parts that say a unit's teams
//! with them. Both are made from the same numbers, so that the two renderings of a read never disagree.
use agency_core::delivery::DevelopmentNumbers;
use agency_core::ports::{NotRead, TeamNumbers, TeamReading};
use agency_proto::explanation::Part;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    Japanese,
}

struct Words {
    title: &'static str,
    team: &'static str,
    merges: &'static str,
    median: &'static str,
    cost: &'static str,
    not_known: &'static str,
    another_node: &'static str,
    none: &'static str,
}

const ENGLISH: Words = Words {
    title: "The last 7 days",
    team: "Team",
    merges: "Merges",
    median: "Median time to ship",
    cost: "Cost per item",
    not_known: "not known",
    another_node: "on another node",
    none: "No team in this unit.",
};

const JAPANESE: Words = Words {
    title: "直近 7 日",
    team: "チーム",
    merges: "マージ",
    median: "リードタイムの中央値",
    cost: "1 件あたりの費用",
    not_known: "不明",
    another_node: "別のノード",
    none: "このチームに、エージェントのチームはありません。",
};

fn words(language: Language) -> &'static Words {
    match language {
        Language::English => &ENGLISH,
        Language::Japanese => &JAPANESE,
    }
}

/// A time as the people who read it say it: minutes under an hour, hours and minutes under two days, else days and hours.
pub(super) fn time_words(seconds: u64, language: Language) -> String {
    let (day, hour, minute) = match language {
        Language::English => ("d", "h", "min"),
        Language::Japanese => ("日", "時間", "分"),
    };
    let minutes = seconds / 60;
    let (hours, rest) = (minutes / 60, minutes % 60);
    if hours == 0 {
        return format!("{rest} {minute}");
    }
    if hours < 48 {
        return match rest {
            0 => format!("{hours} {hour}"),
            _ => format!("{hours} {hour} {rest} {minute}"),
        };
    }
    match hours % 24 {
        0 => format!("{} {day}", hours / 24),
        left => format!("{} {day} {left} {hour}", hours / 24),
    }
}

fn numbers_row(label: &str, numbers: &DevelopmentNumbers, language: Language) -> Vec<String> {
    let text = words(language);
    vec![
        label.to_owned(),
        numbers.merges.to_string(),
        numbers.median_seconds_to_ship.map_or_else(
            || text.not_known.to_owned(),
            |seconds| time_words(seconds, language),
        ),
        numbers
            .cost_per_item_usd
            .map_or_else(|| text.not_known.to_owned(), |usd| format!("${usd:.2}")),
    ]
}

/// A row whose three numbers are all the same words.
fn same_in_each(label: &str, cell: &str) -> Vec<String> {
    std::iter::once(label.to_owned())
        .chain(std::iter::repeat_n(cell.to_owned(), 3))
        .collect()
}

fn row(team: &TeamNumbers, language: Language) -> Vec<String> {
    let text = words(language);
    match &team.reading {
        TeamReading::Read(numbers) => numbers_row(&team.label, numbers, language),
        TeamReading::OnAnotherNode => same_in_each(&team.label, text.another_node),
        TeamReading::NotRead(_) => same_in_each(&team.label, text.not_known),
    }
}

/// What is said under the table of a team the node did not read, and why.
fn unread_note(teams: &[TeamNumbers], language: Language) -> Option<String> {
    let reasons: Vec<String> = teams
        .iter()
        .filter_map(|team| match &team.reading {
            TeamReading::NotRead(why) => {
                Some(format!("{} ({})", team.label, why_words(*why, language)))
            }
            _ => None,
        })
        .collect();
    if reasons.is_empty() {
        return None;
    }
    Some(match language {
        Language::English => format!("Not read: {}.", reasons.join(", ")),
        Language::Japanese => format!("読めなかったチーム: {}。", reasons.join("、")),
    })
}

fn why_words(why: NotRead, language: Language) -> &'static str {
    match (why, language) {
        (NotRead::NoRepositories, Language::English) => "no repository is set",
        (NotRead::NotAvailable, Language::English) => "its numbers could not be read",
        (NotRead::NoRepositories, Language::Japanese) => "リポジトリが設定されていません",
        (NotRead::NotAvailable, Language::Japanese) => "数字を読めませんでした",
    }
}

/// The parts of a panel for the teams of a unit, in `language`.
pub fn parts(teams: &[TeamNumbers], language: Language) -> Vec<Part> {
    let text = words(language);
    if teams.is_empty() {
        return vec![Part::Text {
            title: None,
            text: text.none.to_owned(),
            tone: None,
        }];
    }
    let table = Part::Table {
        title: Some(text.title.to_owned()),
        columns: [text.team, text.merges, text.median, text.cost]
            .map(str::to_owned)
            .to_vec(),
        rows: teams.iter().map(|team| row(team, language)).collect(),
        recommended: None,
        tones: None,
    };
    let note = unread_note(teams, language).map(|text| Part::Text {
        title: None,
        text,
        tone: None,
    });
    std::iter::once(table).chain(note).collect()
}
