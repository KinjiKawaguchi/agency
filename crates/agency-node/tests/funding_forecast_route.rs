//! `GET /api/funding/forecast`, the owner's read of where each of this node's sources is going: the forecast of
//! `agency funding forecast` over the Client API, for the tool `funding_forecast` of `agency mcp`.
mod common;

use agency_core::config::{FundingConfig, HostedTeam, RuntimeCommand, UsageCollector};
use agency_core::orgs;
use agency_proto::client::FundingKind;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::org::TeamPlace;
use agency_proto::runtime::RuntimeError;
use agency_proto::runtime_members::{MemberStandby, RuntimeMember, RuntimeMembers};
use common::{alice, id, Running};
use reqwest::Client;
use serde_json::Value;
use std::sync::{Arc, Mutex};

fn source(name: &str) -> FundingConfig {
    FundingConfig {
        id: id(name),
        label: name.into(),
        kind: FundingKind::Subscription,
        usage_file: None,
        collector: Some(UsageCollector::Claude {
            config_dir: None,
            session_config_dir: None,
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

/// A member of a team: `source` is where it runs, and `standby` whether it waits.
fn member(name: &str, running: bool, source: Option<&str>, standby: bool) -> RuntimeMember {
    RuntimeMember {
        name: name.into(),
        running,
        source: source.map(str::to_owned),
        standby: standby.then(|| MemberStandby {
            reason: "usage".into(),
            since: "2026-12-01T00:00:00Z".into(),
        }),
    }
}

fn members_of(members: Vec<RuntimeMember>) -> Result<RuntimeMembers, RuntimeError> {
    Ok(RuntimeMembers { members })
}

/// The team `web` next to `app`, hosted by the same node.
fn with_a_second_team(alice: &Running) {
    orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id("web"), "web", alice.url()),
    )
    .unwrap();
    alice
        .node
        .update_config(|config| {
            let runtime = RuntimeCommand::of(vec!["/nonexistent".into()]);
            config
                .teams
                .push(HostedTeam::new(id("acme"), id("web"), id("alice"), runtime));
        })
        .unwrap();
}

fn teams_say(
    memory: &Arc<Mutex<agency_adapters::memory::MemoryRuntimeState>>,
    app: Option<Vec<RuntimeMember>>,
    web: Option<Vec<RuntimeMember>>,
) {
    let mut state = memory.lock().unwrap();
    for (team, members) in [("app", app), ("web", web)] {
        if let Some(members) = members {
            state.members.insert(id(team), members_of(members));
        }
    }
}

#[tokio::test]
async fn counts_the_sessions_of_a_source_from_the_members_the_team_reports() {
    let (alice, memory) = alice().await;
    with_readings(&alice);
    teams_say(
        &memory,
        Some(vec![
            member("m1", true, Some("a"), false),
            member("m2", true, Some("a"), false),
            member("m3", true, Some("a"), true),
            member("m4", false, None, false),
            member("m5", true, Some("elsewhere"), false),
            member("m6", true, None, false),
        ]),
        None,
    );

    let (status, answer) = forecast(&alice, "?hours=3&tool=claude").await;

    assert_eq!(status, 200, "{answer}");
    let sessions = &answer[0]["sessions"];
    assert_eq!(
        (
            sessions["running"].as_u64(),
            sessions["percentPerHour"].as_f64()
        ),
        (Some(2), Some(2.5)),
        "two run on a, one waits on standby, the rest are on no source of this node: {answer}"
    );
    assert!(answer[1].get("sessions").is_none(), "{answer}");
}

#[tokio::test]
async fn a_count_the_caller_gives_wins_for_its_source() {
    let (alice, memory) = alice().await;
    with_readings(&alice);
    teams_say(
        &memory,
        Some(vec![member("m1", true, Some("a"), false)]),
        None,
    );

    let (_, answer) = forecast(&alice, "?hours=3&running=a%3D5").await;

    assert_eq!(answer[0]["sessions"]["running"], 5, "{answer}");
}

#[tokio::test]
async fn the_members_of_every_team_are_added_up() {
    let (alice, memory) = alice().await;
    with_readings(&alice);
    with_a_second_team(&alice);
    teams_say(
        &memory,
        Some(vec![member("m1", true, Some("a"), false)]),
        Some(vec![
            member("m2", true, Some("a"), false),
            member("m3", true, Some("a"), false),
        ]),
    );

    let (_, answer) = forecast(&alice, "?hours=3").await;

    assert_eq!(answer[0]["sessions"]["running"], 3, "{answer}");
}

#[tokio::test]
async fn a_team_that_does_not_answer_gives_no_count_at_all() {
    let (alice, memory) = alice().await;
    with_readings(&alice);
    with_a_second_team(&alice);
    // The team web has nothing to say (its runtime does not list members): a sum of app alone would be too low.
    teams_say(
        &memory,
        Some(vec![member("m1", true, Some("a"), false)]),
        None,
    );
    let (_, answer) = forecast(&alice, "?hours=3").await;
    assert!(answer[0].get("sessions").is_none(), "{answer}");

    // Nor when it fails.
    memory.lock().unwrap().members.insert(
        id("web"),
        Err(RuntimeError {
            status: 503,
            message: "it is down".into(),
        }),
    );
    let (status, answer) = forecast(&alice, "?hours=3").await;
    assert_eq!(status, 200, "the forecast itself is still answered");
    assert!(answer[0].get("sessions").is_none(), "{answer}");
    assert_eq!(answer[0]["state"], "ok");

    // The caller's own count does not need the team.
    let (_, answer) = forecast(&alice, "?hours=3&running=a%3D4").await;
    assert_eq!(answer[0]["sessions"]["running"], 4, "{answer}");
}

#[tokio::test]
async fn the_teams_are_not_asked_when_the_caller_counted_every_source() {
    let (alice, memory) = alice().await;
    with_readings(&alice);
    memory.lock().unwrap().members.insert(
        id("app"),
        Err(RuntimeError {
            status: 500,
            message: "asked".into(),
        }),
    );
    // Were it asked, its failure would take the count of b away; both counts are the caller's.
    let (_, answer) = forecast(&alice, "?hours=3&running=a%3D2&running=b%3D1").await;
    assert_eq!(answer[0]["sessions"]["running"], 2, "{answer}");
}

#[tokio::test]
async fn a_team_the_org_no_longer_lists_is_not_asked() {
    let (alice, memory) = alice().await;
    with_readings(&alice);
    // The node's configuration still hosts `old`, and the org's definition has no such team: the node does not serve it.
    alice
        .node
        .update_config(|config| {
            let runtime = RuntimeCommand::of(vec!["/nonexistent".into()]);
            config
                .teams
                .push(HostedTeam::new(id("acme"), id("old"), id("alice"), runtime));
        })
        .unwrap();
    teams_say(
        &memory,
        Some(vec![member("m1", true, Some("a"), false)]),
        None,
    );

    let (_, answer) = forecast(&alice, "?hours=3").await;

    assert_eq!(
        answer[0]["sessions"]["running"], 1,
        "its silence does not take the count away: {answer}"
    );
}
