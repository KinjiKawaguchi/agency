use super::*;
use agency_core::ports::UnitUnknown;
use agency_proto::plugin::read_answer;
use agency_proto::{Date, Timestamp};
use std::collections::BTreeMap;

struct Fixed(Result<DeliveryDays, UnitUnknown>);

#[async_trait]
impl DeliveryDaysSource for Fixed {
    async fn days_of(&self, _: &Id, _: &Id) -> Result<DeliveryDays, UnitUnknown> {
        self.0.clone()
    }
}

/// A day with merges, and a day with none, which has no median and no cost.
fn days() -> Vec<DayNumbers> {
    let merged = DayNumbers {
        date: Date::parse("2026-11-22").unwrap(),
        new_features_merged: 2,
        new_feature_pr_lead_median_seconds: Some(3600),
        pr_lead_median_seconds: Some(5400),
        main_red_seconds: 60,
        cost_per_merged_pr_usd: Some(4.78),
    };
    let quiet = DayNumbers {
        date: Date::parse("2026-11-23").unwrap(),
        new_features_merged: 0,
        new_feature_pr_lead_median_seconds: None,
        pr_lead_median_seconds: None,
        main_red_seconds: 0,
        cost_per_merged_pr_usd: None,
    };
    vec![merged, quiet]
}

async fn read(source: Result<DeliveryDays, UnitUnknown>) -> Result<String, PluginFailure> {
    let plugin = DeliveryNumbersPlugin::new(Arc::new(Fixed(source)));
    let request = ReadRequest::new(
        Id::parse("acme").unwrap(),
        Id::parse("app").unwrap(),
        BTreeMap::new(),
        Timestamp::parse("2026-11-24T12:00:00Z").unwrap(),
    );
    let bytes = plugin.read(&request, &[]).await?;
    read_answer(&bytes, &[]).expect("the node takes the answer");
    Ok(String::from_utf8(bytes).unwrap())
}

fn given(answer: &str) -> Vec<(String, String, String)> {
    read_answer(answer.as_bytes(), &[])
        .unwrap()
        .numbers
        .iter()
        .map(|one| {
            (
                one.output.to_string(),
                one.date.as_str().to_owned(),
                one.value.as_str().to_owned(),
            )
        })
        .collect()
}

#[tokio::test]
async fn each_day_gives_the_outputs_it_has_a_number_for_and_no_other() {
    let answer = read(Ok(DeliveryDays::Read(days()))).await.unwrap();
    let row = |output: &str, date: &str, value: &str| {
        (output.to_owned(), date.to_owned(), value.to_owned())
    };
    assert_eq!(
        given(&answer),
        [
            row("new-features-merged", "2026-11-22", "2"),
            row("new-feature-lead-seconds", "2026-11-22", "3600"),
            row("lead-seconds", "2026-11-22", "5400"),
            row("main-red-seconds", "2026-11-22", "60"),
            row("cost-per-merged-pr", "2026-11-22", "4.78"),
            row("new-features-merged", "2026-11-23", "0"),
            row("main-red-seconds", "2026-11-23", "0"),
        ]
    );
}

#[tokio::test]
async fn the_panel_is_the_last_days_and_says_what_it_does_not_know_in_both_languages() {
    let answer = read(Ok(DeliveryDays::Read(days()))).await.unwrap();
    for words in [
        "The numbers of 2026-11-23",
        "not known",
        "2026-11-23 の数値",
        "不明",
    ] {
        assert!(answer.contains(words), "{words}: {answer}");
    }
    assert!(!answer.contains("The numbers of 2026-11-22"));
}

#[tokio::test]
async fn a_unit_whose_numbers_are_not_read_here_gives_none_and_says_why() {
    for (days, words) in [
        (DeliveryDays::NoTeam, "This unit has no team."),
        (DeliveryDays::OnAnotherNode, "runs on another node"),
        (
            DeliveryDays::NotRead(NotRead::NoRepositories),
            "No repository is set",
        ),
    ] {
        let answer = read(Ok(days)).await.unwrap();
        assert!(answer.contains(words), "{words}: {answer}");
        assert!(given(&answer).is_empty());
    }
}

#[tokio::test]
async fn a_source_that_cannot_be_read_or_has_no_day_is_a_failed_call() {
    for source in [
        Ok(DeliveryDays::NotRead(NotRead::NotAvailable)),
        Ok(DeliveryDays::Read(vec![])),
        Err(UnitUnknown),
    ] {
        assert_eq!(read(source).await, Err(PluginFailure::Failed));
    }
}

#[test]
fn every_metric_of_the_connectors_is_an_output_in_its_unit() {
    let plugin = DeliveryNumbersPlugin::new(Arc::new(Fixed(Err(UnitUnknown))));
    let outputs = plugin.describe().outputs;
    assert_eq!(outputs.len(), OUTPUTS.len());
    for (output, (name, metric)) in outputs.iter().zip(OUTPUTS) {
        assert_eq!(output.id.as_str(), name);
        assert_eq!(output.unit, metric.unit());
    }
}
