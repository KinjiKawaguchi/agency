//! The teams below a team that need members, handed to its runtime with `view` (docs/protocol.md, "Teams that need members"):
//! only to a runtime that lists `needsMembersBelow`, only for the team they were offered for, the latest offer alone, and
//! nothing when the list is empty.
mod common;

use agency_adapters::runtime::CommandRuntime;
use agency_core::ports::TeamRuntime;
use agency_proto::needs::NeedsBelow;
use common::*;
use serde_json::{json, Value};

const DESCRIBE: &str = r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide"],"label":"App"}}"#;

const DESCRIBE_BELOW: &str = r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide"],"label":"App","features":["needsMembersBelow"]}}"#;

fn answering(describe: &str) -> Fake {
    let fake = Fake::new();
    fake.answer("describe", describe, 0);
    fake.answer("view", &format!(r#"{{"result":{SAMPLE}}}"#), 0);
    fake
}

fn asked(fake: &Fake) -> Value {
    serde_json::from_str(&fake.read("last-view.json")).unwrap()
}

fn below(team: &str, count: u32) -> Vec<NeedsBelow> {
    serde_json::from_value(json!([{
        "team": team, "label": "Web", "since": "2026-12-19T08:00:00Z",
        "count": count, "longestWaitedHours": 30, "asOf": "2026-12-20T09:00:00Z"
    }]))
    .unwrap()
}

#[tokio::test]
async fn a_view_carries_the_teams_below_only_to_a_runtime_that_lists_the_feature() {
    let listing = answering(DESCRIBE_BELOW);
    let runtime = CommandRuntime::default();
    runtime.offer_needs_below(&listing.team("app"), below("web", 2));
    runtime.view(&listing.team("app")).await.unwrap();
    let call = asked(&listing);
    assert_eq!(call["needsMembersBelow"][0]["team"], "web");
    assert_eq!(call["needsMembersBelow"][0]["count"], 2);
    assert_eq!(call["needsMembersBelow"][0]["asOf"], "2026-12-20T09:00:00Z");

    let plain = answering(DESCRIBE);
    let runtime = CommandRuntime::default();
    runtime.offer_needs_below(&plain.team("app"), below("web", 2));
    runtime.view(&plain.team("app")).await.unwrap();
    assert!(
        asked(&plain).get("needsMembersBelow").is_none(),
        "{}",
        asked(&plain)
    );
}

#[tokio::test]
async fn a_view_carries_none_before_any_were_offered_and_none_for_an_empty_offer() {
    let fake = answering(DESCRIBE_BELOW);
    let runtime = CommandRuntime::default();
    runtime.view(&fake.team("app")).await.unwrap();
    assert!(
        asked(&fake).get("needsMembersBelow").is_none(),
        "{}",
        asked(&fake)
    );

    runtime.offer_needs_below(&fake.team("app"), below("web", 2));
    runtime.offer_needs_below(&fake.team("app"), vec![]);
    runtime.view(&fake.team("app")).await.unwrap();
    assert!(
        asked(&fake).get("needsMembersBelow").is_none(),
        "{}",
        asked(&fake)
    );
}

#[tokio::test]
async fn the_latest_offer_replaces_the_one_before() {
    let fake = answering(DESCRIBE_BELOW);
    let runtime = CommandRuntime::default();
    runtime.offer_needs_below(&fake.team("app"), below("web", 2));
    runtime.offer_needs_below(&fake.team("app"), below("web", 5));
    runtime.view(&fake.team("app")).await.unwrap();
    assert_eq!(asked(&fake)["needsMembersBelow"][0]["count"], 5);
}

#[tokio::test]
async fn what_was_offered_for_one_team_is_never_handed_to_another() {
    let fake = answering(DESCRIBE_BELOW);
    let runtime = CommandRuntime::default();
    runtime.offer_needs_below(&fake.team("app"), below("web", 2));
    // The sample view is the team `app`'s, so the read of `other` is refused after the call was made.
    let _ = runtime.view(&fake.team("other")).await;
    assert!(
        asked(&fake).get("needsMembersBelow").is_none(),
        "{}",
        asked(&fake)
    );
}
