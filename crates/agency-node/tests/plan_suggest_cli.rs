//! `agency plan-suggest`: asks the running node for its effort over loopback and prints the plan each team would have.
mod common;

use common::{alice, Running};

fn agency(alice: &Running, args: &[&str]) -> std::process::Output {
    common::agency_in(&alice.data_dir())
        .args(args)
        .output()
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn prints_the_table_of_what_the_node_measured_and_names_a_team_it_could_not_measure() {
    let (alice, _) = alice().await;
    let data = alice.data_dir();
    let output = tokio::task::block_in_place(|| {
        common::agency_in(&data)
            .args(["plan-suggest", "--org", "acme", "--days", "14"])
            .output()
            .unwrap()
    });
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(
        output.status.success(),
        "{text}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        text.contains("acme, 14 days") && text.contains("| Team | Cost |"),
        "{text}"
    );
    assert!(
        text.contains("app: not measured:"),
        "alice's team has no delivery configured: it is named, not zero: {text}"
    );
    assert!(
        !text.contains("agency team-plan"),
        "nothing to sign: {text}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn refuses_a_range_the_node_does_not_serve_before_asking() {
    let (alice, _) = alice().await;
    let output = tokio::task::block_in_place(|| {
        agency(&alice, &["plan-suggest", "--org", "acme", "--days", "91"])
    });
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("91"));
}

#[tokio::test(flavor = "multi_thread")]
async fn prints_the_plans_as_json_that_team_plan_reads() {
    let (alice, _) = alice().await;
    let data = alice.data_dir();
    let output = tokio::task::block_in_place(|| {
        common::agency_in(&data)
            .args(["plan-suggest", "--org", "acme", "--days", "14", "--json"])
            .output()
            .unwrap()
    });
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let said: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        (said["org"].as_str(), said["days"].as_u64()),
        (Some("acme"), Some(14))
    );
    assert_eq!(said["marginPercent"], 25);
    assert_eq!(said["unavailable"][0]["team"], "app", "{said}");
    assert!(said["teams"].as_array().unwrap().is_empty());
}
