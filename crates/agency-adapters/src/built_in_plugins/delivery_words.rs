//! The words of the plugin "delivery numbers", in English and in Japanese, and its panel: the numbers of the last day
//! that has them and the open issues, or why there are none.
use super::delivery_numbers::{IssueCount, ISSUE_OUTPUTS, OUTPUTS};
use super::development_words::{time_words, Language};
use agency_core::connectors::value_of;
use agency_core::delivery::DayNumbers;
use agency_core::outcomes_config::Metric;
use agency_core::ports::{DayWait, DeliveryDays, Issues};
use agency_proto::explanation::Part;

fn metric_words(metric: Metric, language: Language) -> &'static str {
    let (english, japanese) = match metric {
        Metric::NewFeaturesMerged => ("New features merged", "マージした新機能"),
        Metric::NewFeaturePrLeadMedianSeconds => (
            "Median lead time of new features",
            "新機能のリードタイムの中央値",
        ),
        Metric::PrLeadMedianSeconds => (
            "Median lead time of pull requests",
            "プルリクエストのリードタイムの中央値",
        ),
        Metric::MainRedSeconds => (
            "Time main's CI was failing",
            "main の CI が失敗していた時間",
        ),
        Metric::CostPerMergedPrUsd => (
            "Cost per merged pull request",
            "マージしたプルリクエスト 1 件あたりの費用",
        ),
    };
    match language {
        Language::English => english,
        Language::Japanese => japanese,
    }
}

/// A day's number as people read it; a number the day does not have is said to be not known, never 0.
fn cell(metric: Metric, day: &DayNumbers, language: Language) -> String {
    let Some(value) = value_of(metric, day) else {
        return match language {
            Language::English => "not known".to_owned(),
            Language::Japanese => "不明".to_owned(),
        };
    };
    match metric {
        Metric::NewFeaturesMerged => value.to_string(),
        Metric::CostPerMergedPrUsd => format!("${value:.2}"),
        _ => time_words(value as u64, language),
    }
}

fn issue_words(count: IssueCount, language: Language) -> &'static str {
    let (english, japanese) = match count {
        IssueCount::All => ("Open issues", "未解決の issue"),
        IssueCount::Old => (
            "Issues open longer than 14 days",
            "14 日を超えて未解決の issue",
        ),
    };
    match language {
        Language::English => english,
        Language::Japanese => japanese,
    }
}

fn columns(language: Language) -> Vec<String> {
    match language {
        Language::English => ["Number", "Value"],
        Language::Japanese => ["項目", "値"],
    }
    .map(str::to_owned)
    .to_vec()
}

fn text(english: &str, japanese: &str, language: Language) -> Part {
    let text = match language {
        Language::English => english,
        Language::Japanese => japanese,
    };
    Part::Text {
        title: None,
        text: text.to_owned(),
        tone: None,
    }
}

fn table(title: String, rows: Vec<Vec<String>>, language: Language) -> Part {
    Part::Table {
        title: Some(title),
        columns: columns(language),
        rows,
        recommended: None,
        tones: None,
    }
}

/// The open issues now, or why they are not counted.
fn issue_part(issues: Issues, language: Language) -> Part {
    match issues {
        Issues::Counted(counted) => {
            let title = match language {
                Language::English => "Open issues now",
                Language::Japanese => "今の未解決の issue",
            };
            let rows = ISSUE_OUTPUTS
                .iter()
                .map(|(_, count)| {
                    let words = issue_words(*count, language).to_owned();
                    vec![words, count.of(counted).to_string()]
                })
                .collect();
            table(title.to_owned(), rows, language)
        }
        Issues::Shared => text(
            "Open issues are not counted: this team shares its repositories with other teams, so an issue cannot be told as this team's.",
            "このチームはリポジトリをほかのチームと共有していて、issue をこのチームのものと区別できないため、未解決の issue は数えません。",
            language,
        ),
        Issues::NotRead => text(
            "Open issues could not be read.",
            "未解決の issue を読めませんでした。",
            language,
        ),
    }
}

/// How long the requests decided on the last day with a known wait had waited.
pub(super) fn wait_part(latest: Option<&DayWait>, language: Language) -> Part {
    let Some(day) = latest else {
        return text(
            "No decision of the last 30 finished days has a known wait.",
            "直近の終わった 30 日に、待った時間の分かる決定はありません。",
            language,
        );
    };
    let date = day.date.as_str();
    let (title, median, counted) = match language {
        Language::English => (
            format!("The decisions of {date}"),
            "Median wait for a decision",
            "Decisions counted",
        ),
        Language::Japanese => (
            format!("{date} の決定"),
            "決定を待った時間の中央値",
            "数えた決定",
        ),
    };
    let rows = vec![
        vec![
            median.to_owned(),
            time_words(day.wait.median_seconds, language),
        ],
        vec![counted.to_owned(), day.wait.decisions.to_string()],
    ];
    table(title, rows, language)
}

/// The panel of a day, a row for each of its outputs, and of the open issues.
pub(super) fn parts(day: &DayNumbers, issues: Issues, language: Language) -> Vec<Part> {
    let date = day.date.as_str();
    let title = match language {
        Language::English => format!("The numbers of {date}"),
        Language::Japanese => format!("{date} の数値"),
    };
    let rows = OUTPUTS
        .iter()
        .map(|(_, metric)| {
            vec![
                metric_words(*metric, language).to_owned(),
                cell(*metric, day, language),
            ]
        })
        .collect();
    vec![table(title, rows, language), issue_part(issues, language)]
}

/// The panel of a unit whose numbers are not this node's to give.
pub(super) fn unread_parts(read: &DeliveryDays, language: Language) -> Vec<Part> {
    let (english, japanese) = match read {
        DeliveryDays::NoTeam => (
            "This unit has no team.",
            "このチームに、エージェントのチームはありません。",
        ),
        DeliveryDays::OnAnotherNode => (
            "This unit's team runs on another node.",
            "このチームのエージェントのチームは、別のノードで動いています。",
        ),
        DeliveryDays::Read(_) | DeliveryDays::NotRead(_) => (
            "No repository is set for this unit's team.",
            "このチームのエージェントのチームには、リポジトリが設定されていません。",
        ),
    };
    vec![text(english, japanese, language)]
}
