use super::*;
use agency_core::ports::{Issues, OpenIssues, TeamDays, UnitUnknown};
use agency_proto::plugin::read_answer;
use agency_proto::{Date, Timestamp};
use std::collections::BTreeMap;

struct Fixed(Result<DeliveryDays, UnitUnknown>);

#[async_trait]
impl DeliveryDaysSource for Fixed {
    async fn days_of(&self, org: &Id, unit: &Id) -> Result<DeliveryDays, UnitUnknown> {
        // The org and unit of the request, and no other.
        assert_eq!((org.as_str(), unit.as_str()), ("acme", "app"));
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

/// The team read on the 24th, with these days and issues.
fn team(days: Vec<DayNumbers>, issues: Issues) -> Result<DeliveryDays, UnitUnknown> {
    Ok(DeliveryDays::Read(TeamDays {
        days,
        today: Date::parse("2026-11-24").unwrap(),
        issues,
    }))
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
    let answer = read(team(days(), Issues::NotRead)).await.unwrap();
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
    let answer = read(team(days(), Issues::NotRead)).await.unwrap();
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
        team(vec![], Issues::NotRead),
        Err(UnitUnknown),
    ] {
        assert_eq!(read(source).await, Err(PluginFailure::Failed));
    }
}

#[tokio::test]
async fn the_open_issues_are_todays_numbers_and_their_own_table() {
    let counted = Issues::Counted(OpenIssues { open: 5, older: 2 });
    let answer = read(team(days(), counted)).await.unwrap();
    let issues: Vec<_> = given(&answer)
        .into_iter()
        .filter(|(output, ..)| output.starts_with("open-issues"))
        .collect();
    let row =
        |output: &str, value: &str| (output.to_owned(), "2026-11-24".to_owned(), value.to_owned());
    assert_eq!(
        issues,
        [
            row("open-issues", "5"),
            row("open-issues-over-14-days", "2")
        ]
    );
    for words in ["Open issues now", "今の未解決の issue"] {
        assert!(answer.contains(words), "{words}: {answer}");
    }
}

#[tokio::test]
async fn open_issues_that_are_not_counted_give_no_number_and_say_why() {
    for (issues, words) in [
        (Issues::Shared, "shares its repositories with other teams"),
        (Issues::NotRead, "Open issues could not be read."),
    ] {
        let answer = read(team(days(), issues)).await.unwrap();
        assert!(answer.contains(words), "{words}: {answer}");
        let outputs = given(&answer);
        assert!(outputs.iter().all(|one| !one.0.starts_with("open-issues")));
    }
}

#[test]
fn every_metric_of_the_connectors_is_an_output_in_its_unit() {
    let plugin = DeliveryNumbersPlugin::new(Arc::new(Fixed(Err(UnitUnknown))));
    let outputs = plugin.describe().outputs;
    assert_eq!(outputs.len(), OUTPUTS.len() + ISSUE_OUTPUTS.len());
    for (output, (name, metric)) in outputs.iter().zip(OUTPUTS) {
        assert_eq!(output.id.as_str(), name);
        assert_eq!(output.unit, metric.unit());
    }
}
