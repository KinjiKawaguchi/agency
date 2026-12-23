//! The words of the plugin "delivery numbers", in English and in Japanese, and its panel: the numbers of the last day
//! that has them, or why there are none.
use super::delivery_numbers::OUTPUTS;
use super::development_words::{time_words, Language};
use agency_core::connectors::value_of;
use agency_core::delivery::DayNumbers;
use agency_core::outcomes_config::Metric;
use agency_core::ports::DeliveryDays;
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

/// The panel of a day: a row for each output.
pub(super) fn parts(day: &DayNumbers, language: Language) -> Vec<Part> {
    let date = day.date.as_str();
    let (title, columns) = match language {
        Language::English => (format!("The numbers of {date}"), ["Number", "Value"]),
        Language::Japanese => (format!("{date} の数値"), ["項目", "値"]),
    };
    vec![Part::Table {
        title: Some(title),
        columns: columns.map(str::to_owned).to_vec(),
        rows: OUTPUTS
            .iter()
            .map(|(_, metric)| {
                vec![
                    metric_words(*metric, language).to_owned(),
                    cell(*metric, day, language),
                ]
            })
            .collect(),
        recommended: None,
        tones: None,
    }]
}

/// The panel of a unit whose numbers are not this node's to give.
pub(super) fn unread_parts(read: &DeliveryDays, language: Language) -> Vec<Part> {
    let (english, japanese) = match read {
        DeliveryDays::NoTeam => ("This unit has no team.", "この単位にチームはありません。"),
        DeliveryDays::OnAnotherNode => (
            "This unit's team runs on another node.",
            "この単位のチームは別のノードで動いています。",
        ),
        DeliveryDays::Read(_) | DeliveryDays::NotRead(_) => (
            "No repository is set for this unit's team.",
            "この単位のチームにはリポジトリが設定されていません。",
        ),
    };
    let text = match language {
        Language::English => english,
        Language::Japanese => japanese,
    };
    vec![Part::Text {
        title: None,
        text: text.to_owned(),
        tone: None,
    }]
}
