use super::*;
use agency_core::ports::{DayWait, Issues, OpenIssues, TeamDays, UnitUnknown, Wait};
use agency_proto::plugin::read_answer;
use agency_proto::{Date, Timestamp};
use std::collections::BTreeMap;

struct Fixed(Result<DeliveryDays, UnitUnknown>, Vec<DayWait>);

#[async_trait]
impl DeliveryDaysSource for Fixed {
    async fn days_of(&self, org: &Id, unit: &Id) -> Result<DeliveryDays, UnitUnknown> {
        // The org and unit of the request, and no other.
        assert_eq!((org.as_str(), unit.as_str()), ("acme", "app"));
        self.0.clone()
    }

    async fn waits_of(&self, org: &Id, unit: &Id) -> Result<Vec<DayWait>, UnitUnknown> {
        assert_eq!((org.as_str(), unit.as_str()), ("acme", "app"));
        Ok(self.1.clone())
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
    read_with(source, vec![]).await
}

async fn read_with(
    source: Result<DeliveryDays, UnitUnknown>,
    waits: Vec<DayWait>,
) -> Result<String, PluginFailure> {
    let plugin = DeliveryNumbersPlugin::new(Arc::new(Fixed(source, waits)));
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
async fn the_open_issues_of_shared_repositories_are_listed_as_shared_and_no_other_output() {
    let counted = Issues::Counted(OpenIssues { open: 5, older: 2 });
    for (issues, shared) in [
        (
            Issues::Shared,
            json!(["open-issues", "open-issues-over-14-days"]),
        ),
        (Issues::NotRead, json!([])),
        (counted, json!([])),
    ] {
        let answer = read(team(days(), issues)).await.unwrap();
        let answer: serde_json::Value = serde_json::from_str(&answer).unwrap();
        assert_eq!(answer["sharedRepository"], shared, "{issues:?}");
    }
}

#[tokio::test]
async fn an_output_without_a_number_is_listed_with_why() {
    let every = [
        "new-features-merged",
        "new-feature-lead-seconds",
        "lead-seconds",
        "main-red-seconds",
        "cost-per-merged-pr",
        "open-issues",
        "open-issues-over-14-days",
        "decision-wait-seconds",
    ];
    let needing_a_repository = &every[..every.len() - 1];
    for (days, nothing, elsewhere) in [
        (DeliveryDays::NoTeam, &every[..], &every[..0]),
        (DeliveryDays::OnAnotherNode, &every[..0], &every[..]),
        (
            DeliveryDays::NotRead(NotRead::NoRepositories),
            needing_a_repository,
            &every[..0],
        ),
    ] {
        let answer = read(Ok(days.clone())).await.unwrap();
        let answer: serde_json::Value = serde_json::from_str(&answer).unwrap();
        assert_eq!(answer["noTeamOrRepository"], json!(nothing), "{days:?}");
        assert_eq!(answer["countedElsewhere"], json!(elsewhere), "{days:?}");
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

fn waited(date: &str, median_seconds: u64, decisions: u32) -> DayWait {
    DayWait {
        date: Date::parse(date).unwrap(),
        wait: Wait {
            median_seconds,
            decisions,
        },
    }
}

#[tokio::test]
async fn each_day_with_a_known_wait_gives_its_median_with_and_without_a_repository() {
    let waits = vec![waited("2026-11-21", 60, 1), waited("2026-11-23", 3_600, 4)];
    let unread = Ok(DeliveryDays::NotRead(NotRead::NoRepositories));
    for source in [team(days(), Issues::NotRead), unread] {
        let answer = read_with(source, waits.clone()).await.unwrap();
        let medians: Vec<_> = given(&answer)
            .into_iter()
            .filter(|(output, ..)| output == WAIT)
            .map(|(_, date, value)| (date, value))
            .collect();
        let on = |date: &str, value: &str| (date.to_owned(), value.to_owned());
        assert_eq!(medians, [on("2026-11-21", "60"), on("2026-11-23", "3600")]);
        for words in ["The decisions of 2026-11-23", "2026-11-23 の決定"] {
            assert!(answer.contains(words), "{words}: {answer}");
        }
    }
}

#[tokio::test]
async fn a_team_with_no_known_wait_gives_no_number_and_says_so() {
    let answer = read(team(days(), Issues::NotRead)).await.unwrap();
    assert!(answer.contains("has a known wait"), "{answer}");
    assert!(given(&answer).iter().all(|one| one.0 != WAIT));
}

#[test]
fn every_metric_of_the_connectors_is_an_output_in_its_unit() {
    let plugin = DeliveryNumbersPlugin::new(Arc::new(Fixed(Err(UnitUnknown), vec![])));
    let outputs = plugin.describe().outputs;
    assert_eq!(outputs.len(), OUTPUTS.len() + ISSUE_OUTPUTS.len() + 1);
    let wait = outputs.last().unwrap();
    assert_eq!(
        (wait.id.as_str(), wait.unit.clone()),
        (WAIT, KpiUnit::Seconds)
    );
    for (output, (name, metric)) in outputs.iter().zip(OUTPUTS) {
        assert_eq!(output.id.as_str(), name);
        assert_eq!(output.unit, metric.unit());
    }
}

#[tokio::test]
async fn the_open_issues_are_named_unread_only_when_they_could_not_be_counted() {
    let counted = Issues::Counted(OpenIssues { open: 5, older: 2 });
    for (issues, unread) in [
        (
            Issues::NotRead,
            json!(["open-issues", "open-issues-over-14-days"]),
        ),
        (Issues::Shared, json!([])),
        (counted, json!([])),
    ] {
        let answer = read(team(days(), issues)).await.unwrap();
        let answer: serde_json::Value = serde_json::from_str(&answer).unwrap();
        assert_eq!(answer["unread"], unread, "{issues:?}");
    }
}
