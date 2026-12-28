//! `agency funding forecast`: each source's rate from the readings its collector kept, through the `agency` binary.
mod common;

use agency_core::config::{FundingConfig, UsageCollector};
use agency_proto::client::FundingKind;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use common::{alice, id, Running};
use serde_json::Value;

fn agency(alice: &Running, args: &[&str]) -> std::process::Output {
    common::agency_in(&alice.data_dir())
        .args(args)
        .output()
        .unwrap()
}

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

fn text(at: OffsetDateTime) -> String {
    clock::format(at)
}

/// Gives the node source `a`, read now at 50 percent, with readings that say it was at 40 two hours ago, and a
/// source `b` that nothing was read of. Its window ends in 3 days.
fn with_readings(alice: &Running) {
    alice
        .node
        .update_config(|config| config.funding = vec![source("a"), source("b")])
        .unwrap();
    let now = OffsetDateTime::now_utc();
    let ends = text(now + Duration::days(3));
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
            let at = text(now - Duration::hours(hours_ago));
            format!(r#"{{"at":"{at}","sevenDay":{used},"resetsAt":"{ends}"}}"#)
        })
        .collect();
    std::fs::write(usage.join("a.readings"), lines.join("\n")).unwrap();
}

fn json_of(output: &std::process::Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[tokio::test]
async fn prints_the_rate_the_threshold_time_and_the_sessions_a_source_can_carry() {
    let (alice, _) = alice().await;
    with_readings(&alice);
    let said = json_of(&agency(
        &alice,
        &[
            "funding",
            "forecast",
            "--running",
            "a=5",
            "--running",
            "b=2",
        ],
    ));
    let sources = said.as_array().unwrap();
    assert_eq!(sources.len(), 2);
    let a = &sources[0];
    assert_eq!(a["source"], "a");
    assert_eq!(a["state"], "ok");
    assert_eq!(a["used"], 50);
    assert_eq!(a["percentPerHour"], 5.0, "10 percent in 2 hours");
    assert_eq!(
        a["reachesThresholdBeforeReset"], true,
        "6 hours, and the reset is 3 days off"
    );
    assert!(a["reachesThresholdAt"].is_string());
    assert_eq!(a["sessions"]["running"], 5);
    assert!(a["summary"].as_str().unwrap().contains("before the reset"));
    let b = &sources[1];
    assert_eq!(
        (b["source"].as_str(), b["state"].as_str()),
        (Some("b"), Some("unknown"))
    );
    assert!(
        b.get("sessions").is_none(),
        "nothing to say of sessions of a source that cannot be read"
    );
}

#[tokio::test]
async fn a_wider_lookback_changes_the_rate_and_a_bad_argument_is_refused() {
    let (alice, _) = alice().await;
    with_readings(&alice);
    let narrow = json_of(&agency(&alice, &["funding", "forecast", "--hours", "1"]));
    assert_eq!(
        narrow[0]["state"], "notEnoughReadings",
        "one reading in the last hour"
    );
    let wide = json_of(&agency(&alice, &["funding", "forecast", "--hours", "3"]));
    assert_eq!(wide[0]["percentPerHour"], 5.0);

    for args in [
        &["funding", "forecast", "--hours", "0"][..],
        &["funding", "forecast", "--running", "a"],
        &["funding", "forecast", "--running", "a=many"],
        &["funding", "forecast", "--running", "nope=2"],
        &[
            "funding",
            "forecast",
            "--running",
            "a=2",
            "--running",
            "a=3",
        ],
    ] {
        let refused = agency(&alice, args);
        assert!(!refused.status.success(), "{args:?}");
    }
}

#[tokio::test]
async fn a_source_named_twice_says_so() {
    let (alice, _) = alice().await;
    with_readings(&alice);
    let refused = agency(
        &alice,
        &[
            "funding",
            "forecast",
            "--running",
            "a=2",
            "--running",
            "a=3",
        ],
    );
    assert!(!refused.status.success());
    assert!(
        String::from_utf8_lossy(&refused.stderr).contains("--running names \"a\" twice"),
        "{}",
        String::from_utf8_lossy(&refused.stderr)
    );
}

const MEMBERS: &str = r#"[
  {"name": "AgencyRed", "running": true, "state": "idle", "source": "a", "standby": null},
  {"name": "AgencyWeb", "running": true, "state": "busy", "source": "a", "standby": null},
  {"name": "AgencyCore", "running": true, "state": "idle", "source": "a", "standby": {"reason": "usage", "since": "2026-12-01T00:00:00Z"}},
  {"name": "AgencyLead", "running": false, "state": "not running", "source": "a", "standby": null},
  {"name": "AgencyOps", "running": true, "state": "busy", "source": "on-another-node", "standby": null}
]"#;

#[tokio::test]
async fn the_members_the_harness_lists_are_counted_for_the_sources_this_node_has() {
    let (alice, _) = alice().await;
    with_readings(&alice);
    let list = alice.data_dir().join("members.json");
    std::fs::write(&list, MEMBERS).unwrap();
    let said = json_of(&agency(
        &alice,
        &[
            "funding",
            "forecast",
            "--running-from",
            list.to_str().unwrap(),
        ],
    ));
    assert_eq!(
        said[0]["sessions"]["running"], 2,
        "two run; standby and stopped do not; the other node's is left out"
    );
    assert!(said[1].get("sessions").is_none());
}

#[tokio::test]
async fn the_list_can_come_on_the_standard_input() {
    use std::io::Write;
    let (alice, _) = alice().await;
    with_readings(&alice);
    let mut child = common::agency_in(&alice.data_dir())
        .args(["funding", "forecast", "--running-from", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(MEMBERS.as_bytes())
        .unwrap();
    let said = json_of(&child.wait_with_output().unwrap());
    assert_eq!(said[0]["sessions"]["running"], 2);
}

#[tokio::test]
async fn a_source_in_both_ways_a_missing_file_and_a_bad_list_are_refused() {
    let (alice, _) = alice().await;
    with_readings(&alice);
    let list = alice.data_dir().join("members.json");
    std::fs::write(&list, MEMBERS).unwrap();
    let both = agency(
        &alice,
        &[
            "funding",
            "forecast",
            "--running",
            "a=1",
            "--running-from",
            list.to_str().unwrap(),
        ],
    );
    assert!(!both.status.success());
    assert!(
        String::from_utf8_lossy(&both.stderr).contains("is in --running and in the list"),
        "{}",
        String::from_utf8_lossy(&both.stderr)
    );
    let missing = agency(
        &alice,
        &[
            "funding",
            "forecast",
            "--running-from",
            "/nonexistent/members.json",
        ],
    );
    assert!(!missing.status.success());
    std::fs::write(&list, "not json").unwrap();
    let bad = agency(
        &alice,
        &[
            "funding",
            "forecast",
            "--running-from",
            list.to_str().unwrap(),
        ],
    );
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("not a JSON array"));
    let other_source = std::fs::write(&list, r#"[{"running":true,"source":"b"}]"#);
    other_source.unwrap();
    let ok = agency(
        &alice,
        &[
            "funding",
            "forecast",
            "--running",
            "a=3",
            "--running-from",
            list.to_str().unwrap(),
        ],
    );
    assert!(ok.status.success(), "different sources do not clash");
}

/// Signs a version of `org`, written in units, whose entry for alice's node sets a 7-day threshold of `percent`.
fn sign_threshold(alice: &Running, org: &str, percent: u8) {
    use agency_proto::org_nodes::{NodeFundingRules, OrgNode};
    let origin = agency_proto::client::home_node_origin(&alice.node.config().url).unwrap();
    let entry = OrgNode::new(origin, "Alice's").with_funding(Some(
        NodeFundingRules::new().with_seven_day_threshold(Some(percent)),
    ));
    agency_core::orgs::amend(&alice.node, &id(org), |body| {
        let lifted = if body.is_in_units() {
            body.clone()
        } else {
            agency_proto::org_units::lift(body).map_err(agency_core::Error::bad_request)?
        };
        *body = lifted.with_nodes(vec![entry]);
        Ok(())
    })
    .unwrap();
}

fn thresholds(alice: &Running) -> Vec<u64> {
    json_of(&agency(alice, &["funding", "list"]))
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["sevenDayThreshold"].as_u64().unwrap())
        .collect()
}

#[tokio::test]
async fn the_list_takes_the_threshold_of_the_home_orgs_entry_and_no_other_orgs() {
    let (alice, _) = alice().await;
    with_readings(&alice);
    alice
        .node
        .update_config(|config| config.funding[0].seven_day_threshold = Some(70))
        .unwrap();
    assert_eq!(
        thresholds(&alice),
        vec![70, 80],
        "each source's own, before any entry"
    );

    agency_core::orgs::create(&alice.node, id("beta"), "Beta".into()).unwrap();
    sign_threshold(&alice, "beta", 60);
    alice
        .node
        .update_config(|config| config.home_org = Some(id("acme")))
        .unwrap();
    assert_eq!(thresholds(&alice), vec![70, 80], "beta is not the home org");

    sign_threshold(&alice, "acme", 95);
    assert_eq!(
        thresholds(&alice),
        vec![95, 95],
        "the home org's threshold, for every source"
    );
}
