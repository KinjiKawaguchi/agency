//! How the org is doing in one read, over the Client API: the evaluation of every team and the funding, added up.
mod common;

use agency_core::config::{FundingConfig, UsageCollector};
use agency_proto::client::FundingKind;
use agency_proto::progress::OrgProgress;
use common::evaluation::{configure, facts};
use common::{alice, id, Running};
use reqwest::Client;
use serde_json::Value;

async fn progress(running: &Running, query: &str) -> (u16, Value) {
    let response = Client::new()
        .get(format!("{}/api/orgs/acme/progress{query}", running.url()))
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

fn source(name: &str, threshold: Option<u32>, is_collected: bool) -> FundingConfig {
    FundingConfig {
        id: id(name),
        label: name.into(),
        kind: FundingKind::Subscription,
        usage_file: None,
        collector: is_collected.then_some(UsageCollector::Claude {
            config_dir: None,
            session_config_dir: None,
            renew: false,
            command: None,
        }),
        seven_day_threshold: threshold,
    }
}

#[tokio::test]
async fn the_route_adds_up_the_teams_over_a_week_and_says_where_the_sources_stand() {
    let (alice, _) = alice().await;
    configure(&alice);
    alice.delivery.0.lock().unwrap().facts = Some(Ok(facts()));
    alice
        .node
        .update_config(|config| {
            config.funding = vec![
                source("max", Some(70), true),
                source("pro", None, true),
                source("file", Some(50), false),
            ]
        })
        .unwrap();
    let (status, answer) = progress(&alice, "").await;
    assert_eq!(status, 200, "{answer}");
    let progress: OrgProgress = serde_json::from_value(answer).unwrap();
    assert_eq!((progress.org.as_str(), progress.days), ("acme", 7));
    assert_eq!(progress.merged.feat, 1);
    assert_eq!(progress.by_team.len(), 1);
    assert_eq!(progress.by_team[0].team, id("app"));
    assert!(progress.unavailable.is_empty());
    let thresholds: Vec<_> = progress
        .thresholds
        .iter()
        .map(|one| (one.source.as_str(), one.seven_day_threshold))
        .collect();
    assert_eq!(
        thresholds,
        [("max", 70), ("pro", 80)],
        "a source of another tool's file has none, and the default is 80"
    );
    assert!(progress.funding.nodes[0].is_home);

    let (_, wider) = progress_with_days(&alice, 30).await;
    assert_eq!(wider["days"], 30);
}

async fn progress_with_days(running: &Running, days: u32) -> (u16, Value) {
    progress(running, &format!("?days={days}")).await
}

#[tokio::test]
async fn a_days_that_is_not_a_number_or_not_from_1_to_90_is_refused() {
    let (alice, _) = alice().await;
    configure(&alice);
    for query in ["?days=many", "?days=0", "?days=91", "?days=-1"] {
        let (status, answer) = progress(&alice, query).await;
        assert_eq!(status, 400, "{query}: {answer}");
    }
    let (status, _) = progress(&alice, "?days=90").await;
    assert_eq!(status, 200);
}

#[tokio::test]
async fn an_org_this_node_is_not_in_is_not_found() {
    let (alice, _) = alice().await;
    let response = Client::new()
        .get(format!("{}/api/orgs/nowhere/progress", alice.url()))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 404);
}

/// Runs `agency progress` against alice's running node, which her data directory says listens where it does.
fn agency_progress(alice: &Running, args: &[&str]) -> std::process::Output {
    let listen = alice.url().trim_start_matches("http://").to_owned();
    alice
        .node
        .update_config(|config| config.listen = listen.clone())
        .unwrap();
    common::agency_in(&alice.data_dir())
        .arg("progress")
        .args(args)
        .output()
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_command_asks_the_running_node_and_prints_a_table_or_the_json() {
    let (alice, _) = alice().await;
    configure(&alice);
    alice.delivery.0.lock().unwrap().facts = Some(Ok(facts()));
    let table = tokio::task::block_in_place(|| agency_progress(&alice, &["--org", "acme"]));
    let said = String::from_utf8_lossy(&table.stdout).into_owned();
    assert!(
        table.status.success(),
        "{said}{}",
        String::from_utf8_lossy(&table.stderr)
    );
    assert!(said.starts_with("acme from "), "{said}");
    assert!(said.contains("Merged: 1 (feat 1,"), "{said}");
    assert!(said.contains("Funding"), "{said}");

    let json = tokio::task::block_in_place(|| {
        agency_progress(&alice, &["--org", "acme", "--days", "30", "--json"])
    });
    let answer: Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(answer["days"], 30);

    let bad =
        tokio::task::block_in_place(|| agency_progress(&alice, &["--org", "acme", "--days", "0"]));
    assert!(!bad.status.success());
    assert!(
        String::from_utf8_lossy(&bad.stderr).contains("refused (400)"),
        "{}",
        String::from_utf8_lossy(&bad.stderr)
    );
}
