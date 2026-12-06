//! The org's signed definition handed to the runtime with `view` (agency#2834): the one the node last offered, for the
//! team's own org only, left out when none was offered, and always the latest.
mod common;

use agency_adapters::runtime::CommandRuntime;
use agency_core::ports::TeamRuntime;
use agency_proto::org::{Root, SignedOrg};
use agency_proto::{AccountKey, Kind, OrgDefinition, Signed};
use common::*;
use serde_json::Value;
use std::sync::Arc;

const DESCRIBE: &str = r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide"],"label":"App"}}"#;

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
