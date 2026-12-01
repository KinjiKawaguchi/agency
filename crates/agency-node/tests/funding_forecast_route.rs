//! `GET /api/funding/forecast`, the owner's read of where each of this node's sources is going: the forecast of
//! `agency funding forecast` over the Client API, for the tool `funding_forecast` of `agency mcp`.
mod common;

use agency_core::config::{FundingConfig, UsageCollector};
use agency_proto::client::FundingKind;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use common::{alice, id, Running};
use reqwest::Client;
use serde_json::Value;

fn source(name: &str) -> FundingConfig {
    FundingConfig {
        id: id(name),
        label: name.into(),
        kind: FundingKind::Subscription,
        usage_file: None,
        collector: Some(UsageCollector::Claude {
            config_dir: None,
            renew: false,
            command: None,
        }),
        seven_day_threshold: None,
    }
}

/// Source `a` at 50 percent now, 40 two hours ago, its window ending in 3 days; source `b` unread.
fn with_readings(alice: &Running) {
    alice
        .node
        .update_config(|config| config.funding = vec![source("a"), source("b")])
        .unwrap();
    let now: OffsetDateTime = alice.node.now();
    let ends = clock::format(now + Duration::days(3));
    let usage = alice.data_dir().join("usage");
    std::fs::create_dir_all(&usage).unwrap();
    std::fs::write(
        usage.join("a.json"),
        format!(r#"{{"seven_day":{{"utilization":50,"resets_at":"{ends}"}}}}"#),
    )
    .unwrap();
    let lines: Vec<String> = [(2, 40), (0, 50)]
        .into_iter()
        .map(|(hours_ago, used)| {
            let at = clock::format(now - Duration::hours(hours_ago));
            format!(r#"{{"at":"{at}","sevenDay":{used},"resetsAt":"{ends}"}}"#)
        })
        .collect();
    std::fs::write(usage.join("a.readings"), lines.join("\n")).unwrap();
}

async fn forecast(running: &Running, query: &str) -> (u16, Value) {
    let response = Client::new()
        .get(format!("{}/api/funding/forecast{query}", running.url()))
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

#[tokio::test]
async fn answers_the_forecast_of_each_source_with_the_counts_it_was_given() {
    let (alice, _) = alice().await;
    with_readings(&alice);
    let (status, answer) = forecast(&alice, "?running=a%3D5&hours=3&tool=claude").await;
    assert_eq!(status, 200, "{answer}");
    let a = &answer[0];
    assert_eq!(
        (a["source"].as_str(), a["state"].as_str()),
        (Some("a"), Some("ok"))
    );
    assert_eq!(a["percentPerHour"], 5.0);
    assert_eq!(a["sessions"]["running"], 5);
    assert_eq!(answer[1]["state"], "unknown");
    let (_, plain) = forecast(&alice, "").await;
    assert!(plain[0].get("sessions").is_none(), "no count, no sessions");
}

#[tokio::test]
async fn the_tool_limits_the_sources_to_the_ones_that_run_it() {
    let (alice, _) = alice().await;
    with_readings(&alice);
    let (_, claude) = forecast(&alice, "?tool=claude").await;
    assert_eq!(claude.as_array().unwrap().len(), 2);
    let (status, codex) = forecast(&alice, "?tool=codex").await;
    assert_eq!(status, 200);
    assert!(
        codex.as_array().unwrap().is_empty(),
        "both sources run claude"
    );
}

#[tokio::test]
async fn hours_decide_the_span_of_the_rate() {
    let (alice, _) = alice().await;
    with_readings(&alice);
    let (_, narrow) = forecast(&alice, "?hours=1").await;
    assert_eq!(narrow[0]["state"], "notEnoughReadings");
    let (_, wide) = forecast(&alice, "?hours=168").await;
    assert_eq!(wide[0]["state"], "ok");
}

#[tokio::test]
async fn a_query_that_is_not_understood_is_refused_with_why() {
    let (alice, _) = alice().await;
    with_readings(&alice);
    for (query, why) in [
        ("?tool=gpt", "tool is claude or codex"),
        ("?hours=0", "hours is from 1 to 168"),
        ("?hours=169", "hours is from 1 to 168"),
        ("?hours=many", "hours must be a number"),
        ("?running=a", "running is <source>=<n>"),
        ("?running=a%3Dmany", "running is <source>=<n>"),
        ("?running=a%3D1&running=a%3D2", "running names \"a\" twice"),
        ("?running=nope%3D1", "no funding source \"nope\""),
        ("?colour=red", "no query \"colour\" here"),
    ] {
        let (status, answer) = forecast(&alice, query).await;
        assert_eq!(status, 400, "{query}: {answer}");
        assert_eq!(answer["error"], why, "{query}");
    }
}
