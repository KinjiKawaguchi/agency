//! The command runtime's `applySettings` op (agency#4218): a harness that does not list it is never run for it, and one
//! that does is handed the team's settings with the definition they come from, and its answer or its failure is read.
mod common;

use agency_adapters::runtime::CommandRuntime;
use agency_core::ports::TeamRuntime;
use agency_proto::conversation::HandedDefinition;
use agency_proto::org::{Custody, Root};
use agency_proto::team_settings::{
    ApplySettings, ParticipantKind, SettingsApplied, SettingsParticipant, TeamSettings,
};
use agency_proto::{AccountKey, Kind, OrgDefinition, Signed};
use common::*;
use serde_json::Value;

const DESCRIBE_WITH: &str = r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide","applySettings"],"label":"App"}}"#;
const DESCRIBE_WITHOUT: &str = r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide"],"label":"App"}}"#;

fn settings() -> ApplySettings {
    let root = AccountKey::from_seed([7u8; 32]);
    let body = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), root.public()),
        "2026-12-13T12:00:00Z".into(),
    );
    ApplySettings {
        settings: TeamSettings {
            owner: id("alice"),
            participants: vec![SettingsParticipant::new(
                "dev",
                ParticipantKind::Agent,
                id("planner"),
            )],
            talk_custody: vec![Custody::Hardware],
            plan: None,
            practices: None,
            working_settings: Default::default(),
        },
        definition: HandedDefinition(Signed::sign(Kind::Org, body, id("alice"), &root).unwrap()),
    }
}

#[tokio::test]
async fn a_harness_that_does_not_list_apply_settings_is_not_run_for_it() {
    let fake = Fake::new();
    fake.answer("describe", DESCRIBE_WITHOUT, 0);
    fake.answer(
        "applySettings",
        r#"{"error":{"status":500,"message":"must not be asked"}}"#,
        1,
    );
    let error = CommandRuntime::default()
        .apply_settings(&fake.team("app"), settings())
        .await
        .unwrap_err();
    assert_eq!(error.status, 404);
    assert_eq!(fake.read("calls"), "describe\n");
}

#[tokio::test]
async fn a_harness_that_lists_it_is_handed_the_settings_and_the_definition_and_answers_the_version()
{
    let fake = Fake::new();
    fake.answer("describe", DESCRIBE_WITH, 0);
    fake.answer("applySettings", r#"{"result":{"applied":1}}"#, 0);
    let applied = CommandRuntime::default()
        .apply_settings(&fake.team("app"), settings())
        .await
        .unwrap();
    assert_eq!(applied, SettingsApplied { applied: 1 });
    let call: Value = serde_json::from_str(&fake.read("last-applySettings.json")).unwrap();
    assert_eq!(call["op"], "applySettings");
    assert_eq!(call["settings"]["owner"], "alice");
    assert_eq!(
        call["settings"]["participants"],
        serde_json::json!([{ "name": "dev", "kind": "agent", "id": "planner" }])
    );
    assert_eq!(
        call["settings"]["talkCustody"],
        serde_json::json!(["hardware"])
    );
    assert!(
        call["settings"].get("plan").is_none(),
        "a team with no plan gets none"
    );
    assert_eq!(call["definition"]["body"]["version"], 1);
}

#[tokio::test]
async fn a_harness_that_cannot_apply_them_answers_why() {
    let fake = Fake::new();
    fake.answer("describe", DESCRIBE_WITH, 0);
    fake.answer(
        "applySettings",
        r#"{"error":{"status":400,"message":"the definition is not signed by the pinned root key"}}"#,
        1,
    );
    let error = CommandRuntime::default()
        .apply_settings(&fake.team("app"), settings())
        .await
        .unwrap_err();
    assert_eq!(error.status, 400);
    assert_eq!(
        error.message,
        "the definition is not signed by the pinned root key"
    );
}
