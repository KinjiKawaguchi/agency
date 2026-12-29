//! A team's working settings (agency#5253): the lead changes a section with the unit key the root delegated to it, the
//! root's node marks the version, and the team's harness is handed the new sections through `applySettings`, with no one
//! running a command. A harness that does not list `workingSettings` is handed none.
mod common;

use agency_core::harness_settings::{hand_due, Outcome};
use agency_core::unit_delegations;
use agency_proto::agent_unit_keys::AgentDelegation;
use agency_proto::clock::{self, Duration};
use agency_proto::org::{OrgDefinition, SignedOrg};
use agency_proto::runtime::Describe;
use agency_proto::team_settings::{APPLY_SETTINGS_OP, WORKING_SETTINGS_FEATURE};
use agency_proto::working_settings::WorkingSettings;
use agency_proto::{AccountKey, Signed};
use common::{alice, body, id, post, put_org_in_units, Running};
use reqwest::StatusCode;
use serde_json::json;

fn lead_key() -> AccountKey {
    AccountKey::from_seed([0x75; 32])
}

fn describing(features: &[&str]) -> Describe {
    Describe {
        runtimes: vec!["agency-runtime/1".into()],
        ops: ["describe", "view", "decide", APPLY_SETTINGS_OP]
            .map(str::to_owned)
            .to_vec(),
        label: "App".into(),
        version: None,
        features: features.iter().map(|one| (*one).to_owned()).collect(),
    }
}

fn current(alice: &Running) -> SignedOrg {
    alice.node.store().load_org(&id("acme")).unwrap().unwrap()
}

/// alice's org in units: the team `app` under the unit `dev`, which the root delegated to its agent `lead`, with `app`
/// in the delegation's reach.
fn delegate_dev_to_lead(alice: &Running) {
    let node_url = alice.node.config().url;
    put_org_in_units(
        alice,
        json!([
            { "id": "top", "label": "Acme", "head": "alice" },
            { "id": "dev", "label": "Dev", "parent": "top" },
            { "id": "app", "label": "App", "parent": "dev", "team": { "node": node_url } },
        ]),
        json!([{ "id": "lead", "label": "Lead", "unit": "dev" }]),
        &[("alice", "top")],
        "top",
    );
    unit_delegations::set_sequencer_key(&alice.node, &id("acme")).unwrap();
    let until = clock::format(alice.node.now() + Duration::days(30));
    let delegation = AgentDelegation::new(id("dev"), id("lead"), lead_key().public())
        .with_until(Some(until))
        .with_reach(vec![id("app")], vec![id("lead")], vec![]);
    unit_delegations::set_agent_delegation(&alice.node, &id("acme"), delegation).unwrap();
}

/// The next version, signed by the lead's key, with `app` working with `settings`.
fn lead_sets(alice: &Running, settings: WorkingSettings) -> SignedOrg {
    let mut next = OrgDefinition::successor_of(&current(alice), alice.node.now_text());
    for unit in next
        .units_mut()
        .iter_mut()
        .filter(|unit| unit.id == id("app"))
    {
        *unit = unit.clone().with_working_settings(settings.clone());
    }
    Signed::sign_agent_unit(next, id("dev"), id("lead"), None, &lead_key()).unwrap()
}

async fn send(alice: &Running, doc: &SignedOrg) -> (StatusCode, serde_json::Value) {
    let path = "/fed/v1/orgs/acme/unit-versions";
    body(
        post(alice, path, &serde_json::to_value(doc).unwrap())
            .send()
            .await
            .unwrap(),
    )
    .await
}

fn dispatch(mode: &str) -> WorkingSettings {
    WorkingSettings::from([(
        "dispatch".to_owned(),
        json!({ "mode": mode, "reviewers": 2 }),
    )])
}

#[tokio::test]
async fn a_section_the_lead_changes_reaches_the_teams_harness_with_no_command() {
    let (alice, memory) = alice().await;
    delegate_dev_to_lead(&alice);
    memory.lock().unwrap().node_writes.description =
        Some(Ok(describing(&[WORKING_SETTINGS_FEATURE])));
    hand_due(&alice.node).await;
    assert!(memory.lock().unwrap().settings_handed[0]
        .settings
        .working_settings
        .is_empty());

    alice.root_keys.refuse(true);
    let (status, answer) = send(&alice, &lead_sets(&alice, dispatch("pull"))).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "marked without the root key: {answer}"
    );
    let version = current(&alice).body.version;
    hand_due(&alice.node).await;
    {
        let state = memory.lock().unwrap();
        assert_eq!(state.settings_handed.len(), 2);
        let handed = &state.settings_handed[1];
        assert_eq!(handed.version(), version);
        assert_eq!(handed.settings.working_settings, dispatch("pull"));
    }
    let kept = alice
        .node
        .harness_settings()
        .of(&id("acme"), &id("app"))
        .unwrap();
    assert_eq!((kept.version, kept.outcome), (version, Outcome::Applied));

    let (status, answer) = send(&alice, &lead_sets(&alice, dispatch("push"))).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    hand_due(&alice.node).await;
    let state = memory.lock().unwrap();
    assert_eq!(state.settings_handed.len(), 3, "each change is handed");
    assert_eq!(
        state.settings_handed[2].settings.working_settings,
        dispatch("push")
    );
}

#[tokio::test]
async fn a_harness_that_does_not_list_working_settings_is_handed_none() {
    let (alice, memory) = alice().await;
    delegate_dev_to_lead(&alice);
    memory.lock().unwrap().node_writes.description = Some(Ok(describing(&[])));
    let (status, answer) = send(&alice, &lead_sets(&alice, dispatch("pull"))).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    hand_due(&alice.node).await;
    let state = memory.lock().unwrap();
    assert!(state.settings_handed[0]
        .settings
        .working_settings
        .is_empty());
}

#[tokio::test]
async fn settings_the_node_cannot_keep_byte_for_byte_are_refused_from_the_lead() {
    let (alice, _memory) = alice().await;
    delegate_dev_to_lead(&alice);
    let before = current(&alice).body.version;
    let fraction = WorkingSettings::from([("thresholds".to_owned(), json!({ "ratio": 0.5 }))]);
    let (status, answer) = send(&alice, &lead_sets(&alice, fraction)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
    assert_eq!(current(&alice).body.version, before);
}
