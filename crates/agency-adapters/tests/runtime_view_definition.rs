//! The org's signed definition handed to the runtime with `view` (agency#2834): the one the node last offered, for the
//! team's own org only, left out when none was offered, and always the latest.
mod common;

use agency_adapters::runtime::CommandRuntime;
use agency_core::ports::TeamRuntime;
use agency_proto::figures::KpiFigure;
use agency_proto::org::{Root, SignedOrg};
use agency_proto::{AccountKey, Kind, OrgDefinition, Signed};
use common::*;
use serde_json::Value;
use std::sync::Arc;

const DESCRIBE: &str = r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide"],"label":"App"}}"#;

const DESCRIBE_FIGURES: &str = r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide"],"label":"App","features":["figures"]}}"#;

fn definition(org: &str, label: &str) -> Arc<SignedOrg> {
    let root = AccountKey::from_seed([7u8; 32]);
    let body = OrgDefinition::new(
        id(org),
        label.into(),
        Root::new(id("alice"), root.public()),
        "2026-11-24T12:00:00Z".into(),
    );
    Arc::new(Signed::sign(Kind::Org, body, id("alice"), &root).unwrap())
}

fn answering() -> Fake {
    let fake = Fake::new();
    fake.answer("describe", DESCRIBE, 0);
    fake.answer("view", &format!(r#"{{"result":{SAMPLE}}}"#), 0);
    fake
}

fn asked(fake: &Fake) -> Value {
    serde_json::from_str(&fake.read("last-view.json")).unwrap()
}

#[tokio::test]
async fn a_view_carries_the_definition_the_node_offered_for_the_teams_org() {
    let fake = answering();
    let runtime = CommandRuntime::default();
    runtime.offer_definition(definition("acme", "Acme"));
    runtime.view(&fake.team("app")).await.unwrap();
    let call = asked(&fake);
    assert_eq!(call["op"], "view");
    assert_eq!(call["definition"]["body"]["org"], "acme");
    assert_eq!(call["definition"]["body"]["label"], "Acme");
    assert_eq!(call["teamTurn"], true);
}

#[tokio::test]
async fn a_view_carries_none_before_one_was_offered_and_none_of_another_org() {
    let fake = answering();
    let runtime = CommandRuntime::default();
    runtime.view(&fake.team("app")).await.unwrap();
    assert!(asked(&fake).get("definition").is_none(), "{}", asked(&fake));

    let other = answering();
    let runtime = CommandRuntime::default();
    runtime.offer_definition(definition("elsewhere", "Elsewhere"));
    runtime.view(&other.team("app")).await.unwrap();
    assert!(
        asked(&other).get("definition").is_none(),
        "the definition of another org is never handed to this team's runtime: {}",
        asked(&other)
    );
}

#[tokio::test]
async fn the_latest_definition_offered_is_the_one_handed_over() {
    let fake = answering();
    let runtime = CommandRuntime::default();
    runtime.offer_definition(definition("acme", "First"));
    runtime.offer_definition(definition("acme", "Second"));
    runtime.view(&fake.team("app")).await.unwrap();
    assert_eq!(asked(&fake)["definition"]["body"]["label"], "Second");
}

fn offered_figures() -> Vec<KpiFigure> {
    vec![
        KpiFigure::withheld(id("revenue")),
        KpiFigure::unmeasured(id("latency")),
    ]
}

fn answering_with_figures() -> Fake {
    let fake = Fake::new();
    fake.answer("describe", DESCRIBE_FIGURES, 0);
    fake.answer("view", &format!(r#"{{"result":{SAMPLE}}}"#), 0);
    fake
}

#[tokio::test]
async fn a_view_carries_the_figures_offered_for_the_team_and_the_time_only_to_a_runtime_that_lists_them(
) {
    let fake = answering_with_figures();
    let runtime = CommandRuntime::default();
    let team = fake.team("app");
    runtime.offer_figures(&team, "2026-12-19T12:00:00Z".into(), offered_figures());
    runtime.view(&team).await.unwrap();
    let call = asked(&fake);
    assert_eq!(call["asOf"], "2026-12-19T12:00:00Z");
    assert_eq!(
        call["figures"],
        serde_json::json!([{ "kpi": "revenue", "withheld": true }, { "kpi": "latency" }])
    );

    let plain = answering();
    let runtime = CommandRuntime::default();
    let team = plain.team("app");
    runtime.offer_figures(&team, "2026-12-19T12:00:00Z".into(), offered_figures());
    runtime.view(&team).await.unwrap();
    assert!(asked(&plain).get("figures").is_none(), "{}", asked(&plain));
    assert!(asked(&plain).get("asOf").is_none(), "{}", asked(&plain));
}

#[tokio::test]
async fn a_view_carries_none_before_any_were_offered() {
    let fake = answering_with_figures();
    let runtime = CommandRuntime::default();
    runtime.view(&fake.team("app")).await.unwrap();
    assert!(asked(&fake).get("figures").is_none(), "{}", asked(&fake));
    assert!(asked(&fake).get("asOf").is_none(), "{}", asked(&fake));
}

#[tokio::test]
async fn the_latest_offer_replaces_the_one_before_and_an_empty_list_says_the_team_has_no_aim() {
    let fake = answering_with_figures();
    let runtime = CommandRuntime::default();
    let team = fake.team("app");
    runtime.offer_figures(&team, "2026-12-19T12:00:00Z".into(), offered_figures());
    runtime.offer_figures(&team, "2026-12-19T12:00:30Z".into(), vec![]);
    runtime.view(&team).await.unwrap();
    let call = asked(&fake);
    assert_eq!(call["asOf"], "2026-12-19T12:00:30Z");
    assert_eq!(call["figures"], serde_json::json!([]));
}

#[tokio::test]
async fn the_figures_of_one_team_are_never_handed_to_another() {
    let fake = answering_with_figures();
    let runtime = CommandRuntime::default();
    runtime.offer_figures(
        &fake.team("app"),
        "2026-12-19T12:00:00Z".into(),
        offered_figures(),
    );
    // The sample view is the team `app`'s, so the read of `web` is refused after the call was made.
    let _ = runtime.view(&fake.team("web")).await;
    assert!(asked(&fake).get("figures").is_none(), "{}", asked(&fake));
}
