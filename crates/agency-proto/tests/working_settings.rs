//! A team's working settings (agency#5253). The properties:
//! - an agent-held delegation changes the working settings of a team in its reach, as it does the team's plan and node,
//!   and never those of a team outside it nor of the delegated unit itself, whose record is the root's;
//! - the root key changes any team's;
//! - a definition with any of them uses `teamWorkingSettings`.
//!
//! Assumed: the delegation fixture of `agent_unit_key_vectors` (`ops` delegated to the agent `scout`, which reaches
//! `night`), and that the root's node signs nothing a node of the org lacks the capability for.
mod common;

use agency_proto::about::Capability;
use agency_proto::agent_unit_keys::check_agent_change;
use agency_proto::keys::AccountKey;
use agency_proto::org::{verify_successor, OrgDefinition, SignedOrg, Succession};
use agency_proto::org_units::OrgUnit;
use agency_proto::signed::{Kind, Signed};
use agency_proto::working_settings::WorkingSettings;
use common::agent_unit_key_vectors::{agent_delegated, scout_delegation};
use common::*;

fn root() -> AccountKey {
    AccountKey::from_seed([1; 32])
}

/// The agent-held fixture, with `night` (in the reach) and `ops` (the delegated unit) made teams on the node of `ios`
/// by the root.
fn base() -> SignedOrg {
    static BASE: std::sync::OnceLock<SignedOrg> = std::sync::OnceLock::new();
    BASE.get_or_init(|| {
        let before = agent_delegated(&root(), &genesis(&root()));
        let mut body = OrgDefinition::successor_of(&before, AT.into());
        let node = body
            .units()
            .find(|one| one.id == id("ios"))
            .and_then(|one| one.team)
            .map(|one| one.node)
            .unwrap();
        for team in ["night", "ops"] {
            set_unit(&mut body, team, |unit| unit.with_team(node.clone()));
        }
        let signed = Signed::sign(Kind::Org, body, id("alice"), &root()).unwrap();
        assert_eq!(verify_successor(&before, &signed), Ok(Succession::Root));
        signed
    })
    .clone()
}

fn set_unit(body: &mut OrgDefinition, unit: &str, edit: impl Fn(OrgUnit) -> OrgUnit) {
    for one in body.units_mut() {
        if one.id == id(unit) {
            *one = edit(one.clone());
        }
    }
}

fn dispatch(mode: &str) -> WorkingSettings {
    WorkingSettings::from([("dispatch".to_owned(), serde_json::json!({ "mode": mode }))])
}

fn settings_change(team: &str) -> OrgDefinition {
    let mut body = OrgDefinition::successor_of(&base(), AT.into());
    set_unit(&mut body, team, |unit| {
        unit.with_working_settings(dispatch("pull"))
    });
    body
}

#[test]
fn an_agents_key_changes_the_working_settings_of_a_team_in_its_reach() {
    let verdict = check_agent_change(&base().body, &settings_change("night"), &scout_delegation());
    assert!(verdict.is_ok_and(|verdict| verdict.is_marked()));
}

#[test]
fn an_agents_key_changes_no_working_settings_outside_its_reach_nor_of_its_own_unit() {
    for team in ["ios", "ops"] {
        let refused = check_agent_change(&base().body, &settings_change(team), &scout_delegation());
        assert!(
            refused
                .as_ref()
                .is_err_and(|why| why.contains("changes only what is in its reach")),
            "{team}: {refused:?}"
        );
    }
}

#[test]
fn the_root_key_changes_any_teams_working_settings() {
    for team in ["ios", "ops", "night"] {
        let signed = Signed::sign(Kind::Org, settings_change(team), id("alice"), &root()).unwrap();
        assert_eq!(
            verify_successor(&base(), &signed),
            Ok(Succession::Root),
            "{team}"
        );
    }
}

#[test]
fn a_definition_with_working_settings_uses_the_capability() {
    assert!(!Capability::used_by(&base().body).contains(&Capability::TeamWorkingSettings));
    assert!(
        Capability::used_by(&settings_change("night")).contains(&Capability::TeamWorkingSettings)
    );
}

#[test]
fn a_version_with_settings_out_of_form_is_refused_whoever_signs_it() {
    let mut body = OrgDefinition::successor_of(&base(), AT.into());
    let fraction = WorkingSettings::from([("thresholds".to_owned(), serde_json::json!(0.5))]);
    set_unit(&mut body, "night", |unit| {
        unit.with_working_settings(fraction.clone())
    });
    let signed = Signed::sign(Kind::Org, body.clone(), id("alice"), &root()).unwrap();
    assert!(verify_successor(&base(), &signed).is_err());
    assert!(body.validate().is_err());
}
