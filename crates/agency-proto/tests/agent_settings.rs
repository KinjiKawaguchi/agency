//! An agent's settings and a team's practices (agency#4633). The properties:
//! - a key the root delegated a unit to changes an agent's settings only for an agent in its reach: an agent-held
//!   delegation never those of an agent outside its reach nor its holder's own, and a person's unit key never those of
//!   an agent outside its unit's subtree; whatever the settings are, the version is refused;
//! - an agent-held delegation changes a team's practices only for a team in its reach that its holder is not in (the
//!   team's unit or a unit below it, or a team whose parties name the holder as a participant, in the version before
//!   or after), since practices go into the prompt of every agent of the team; a person's unit key never (a team below it may only move within the subtree, as for its other
//!   settings);
//! - the root key changes any of them;
//! - a brief and practices are taken exactly when they are not blank, within their bytes, and hold no character that
//!   `printable_text` changes; a definition with any of them uses `agentSettings`.
//!
//! Assumed: the delegation fixtures of `agent_unit_key_vectors` (`ops` delegated to the agent `scout`, which reaches
//! `night` and the agent `watch`) and `unit_key_vectors` (`dev` delegated to alice's key), and that the root's node
//! signs nothing a node of the org lacks the capability for.
mod common;

use agency_proto::about::Capability;
use agency_proto::agent_settings::{check_brief, check_practices, RunsOn, MAX_BRIEF_BYTES};
use agency_proto::agent_unit_keys::check_agent_change;
use agency_proto::keys::AccountKey;
use agency_proto::org::{printable_text, verify_successor, OrgDefinition, SignedOrg, Succession};
use agency_proto::org_units::{Agent, OrgUnit};
use agency_proto::signed::{Kind, Signed};
use agency_proto::team_settings::{ParticipantKind, SettingsParticipant};
use common::agent_unit_key_vectors::{agent_delegated, scout_delegation};
use common::unit_key_vectors::{delegated, unit_signed};
use common::*;
use proptest::prelude::*;

fn root() -> AccountKey {
    AccountKey::from_seed([1; 32])
}

/// The agent-held fixture, with `night` made a team on the node of `ios` by the root, so that a team is in reach.
fn agent_base() -> SignedOrg {
    static BASE: std::sync::OnceLock<SignedOrg> = std::sync::OnceLock::new();
    BASE.get_or_init(|| {
        let before = agent_delegated(&root(), &genesis(&root()));
        let mut body = OrgDefinition::successor_of(&before, AT.into());
        let node = team_node(&body, "ios");
        set_unit(&mut body, "night", |unit| unit.with_team(node.clone()));
        let signed = Signed::sign(Kind::Org, body, id("alice"), &root()).unwrap();
        assert_eq!(verify_successor(&before, &signed), Ok(Succession::Root));
        signed
    })
    .clone()
}

/// The person-held fixture, with the root's agent `far` in a unit `sales` outside `dev`.
fn person_base() -> SignedOrg {
    static BASE: std::sync::OnceLock<SignedOrg> = std::sync::OnceLock::new();
    BASE.get_or_init(|| {
        let before = delegated(&root(), &genesis(&root()));
        let mut body = OrgDefinition::successor_of(&before, AT.into());
        body.units_mut().push(OrgUnit::new(id("sales"), "Sales"));
        let mut agents = body.agents().to_vec();
        agents.push(Agent::new(id("far"), "Far", Some(id("sales"))));
        let body = body.with_agents(agents);
        let signed = Signed::sign(Kind::Org, body, id("alice"), &root()).unwrap();
        assert_eq!(verify_successor(&before, &signed), Ok(Succession::Root));
        signed
    })
    .clone()
}

fn team_node(body: &OrgDefinition, team: &str) -> String {
    body.units()
        .find(|one| one.id == id(team))
        .and_then(|one| one.team)
        .map(|one| one.node)
        .unwrap()
}

fn set_unit(body: &mut OrgDefinition, unit: &str, edit: impl Fn(OrgUnit) -> OrgUnit) {
    for one in body.units_mut() {
        if one.id == id(unit) {
            *one = edit(one.clone());
        }
    }
}

/// What one version may say of an agent.
#[derive(Clone, Debug)]
struct Settings {
    job: Option<String>,
    brief: Option<String>,
    runs_on: Option<RunsOn>,
}

fn with_settings(body: OrgDefinition, agent: &str, settings: &Settings) -> OrgDefinition {
    let agents = body
        .agents()
        .iter()
        .map(|one| {
            if one.id != id(agent) {
                return one.clone();
            }
            one.clone()
                .with_job(settings.job.clone())
                .with_brief(settings.brief.clone())
                .with_runs_on(settings.runs_on.clone())
        })
        .collect();
    body.with_agents(agents)
}

fn settings() -> impl Strategy<Value = Settings> {
    let runs_on = (
        prop::sample::select(vec!["claude-code", "codex"]),
        prop::option::of(prop::sample::select(vec!["claude-opus-5-5", "gpt-5.4"])),
        prop::option::of(prop::sample::select(vec!["low", "high"])),
    )
        .prop_map(|(product, model, effort)| {
            RunsOn::new(product)
                .with_model(model.map(Into::into))
                .with_effort(effort.map(Into::into))
        });
    (
        prop::option::of("[A-Za-z ]{1,20}"),
        prop::option::of("[A-Za-z .\n]{1,200}"),
        prop::option::of(runs_on),
    )
        .prop_map(|(job, brief, runs_on)| Settings {
            job: job.filter(|one| !one.trim().is_empty()),
            brief: brief.filter(|one| !one.trim().is_empty()),
            runs_on,
        })
        .prop_filter("says something", |one| {
            one.job.is_some() || one.brief.is_some() || one.runs_on.is_some()
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn an_agents_key_changes_the_settings_of_an_agent_in_its_reach_only(
        settings in settings(),
        agent in prop::sample::select(vec!["watch", "scout", "lead"]),
    ) {
        let before = agent_base().body;
        let after = with_settings(OrgDefinition::successor_of(&agent_base(), AT.into()), agent, &settings);
        prop_assert!(after.validate().is_ok());
        let taken = check_agent_change(&before, &after, &scout_delegation()).is_ok();
        // `watch` is in the reach; `scout` holds the delegation; `lead` is outside it.
        prop_assert_eq!(taken, agent == "watch");
    }

    #[test]
    fn a_persons_unit_key_changes_the_settings_of_an_agent_in_its_subtree_only(
        settings in settings(),
        agent in prop::sample::select(vec!["lead", "far"]),
    ) {
        let next = unit_signed(&person_base(), |body| {
            *body = with_settings(body.clone(), agent, &settings);
        });
        let taken = verify_successor(&person_base(), &next).is_ok();
        // `lead` is in `dev`; `far` is in `sales`, outside it.
        prop_assert_eq!(taken, agent == "lead");
    }

    #[test]
    fn the_root_key_changes_the_settings_of_any_agent(
        settings in settings(),
        agent in prop::sample::select(vec!["watch", "scout", "lead"]),
    ) {
        let body = with_settings(OrgDefinition::successor_of(&agent_base(), AT.into()), agent, &settings);
        prop_assert!(Capability::used_by(&body).contains(&Capability::AgentSettings));
        let signed = Signed::sign(Kind::Org, body, id("alice"), &root()).unwrap();
        prop_assert_eq!(verify_successor(&agent_base(), &signed), Ok(Succession::Root));
    }

    #[test]
    fn a_brief_is_taken_exactly_when_it_is_printable_not_blank_and_within_its_bytes(
        text in prop::collection::vec(any::<char>(), 0..64).prop_map(|chars| chars.into_iter().collect::<String>()),
    ) {
        let expected = !text.trim().is_empty() && printable_text(&text) == text && text.len() <= MAX_BRIEF_BYTES;
        prop_assert_eq!(check_brief(&text).is_ok(), expected);
        prop_assert_eq!(check_practices(&text).is_ok(), expected);
    }
}

fn practices_change(team: &str) -> OrgDefinition {
    let mut body = OrgDefinition::successor_of(&agent_base(), AT.into());
    set_unit(&mut body, team, |unit| {
        unit.with_practices(Some("Take the top ticket.".into()))
    });
    body
}

#[test]
fn an_agents_key_changes_the_practices_of_a_team_in_its_reach_only() {
    let before = agent_base().body;
    assert!(check_agent_change(&before, &practices_change("night"), &scout_delegation()).is_ok());
    let outside = check_agent_change(&before, &practices_change("ios"), &scout_delegation());
    assert!(outside
        .unwrap_err()
        .contains("changes only what is in its reach"));
}

#[test]
fn a_persons_unit_key_changes_no_teams_practices() {
    let next = unit_signed(&person_base(), |body| {
        set_unit(body, "ios", |unit| {
            unit.with_practices(Some("Take the top ticket.".into()))
        });
    });
    assert!(verify_successor(&person_base(), &next).is_err());
}

#[test]
fn a_brief_at_its_limit_is_taken_and_one_byte_more_is_not() {
    assert!(check_brief(&"a".repeat(MAX_BRIEF_BYTES)).is_ok());
    assert!(check_brief(&"a".repeat(MAX_BRIEF_BYTES + 1)).is_err());
}

#[test]
fn a_definition_without_settings_does_not_use_the_capability() {
    assert!(!Capability::used_by(&agent_base().body).contains(&Capability::AgentSettings));
    assert!(Capability::used_by(&practices_change("night")).contains(&Capability::AgentSettings));
}

#[test]
fn a_version_with_a_brief_that_hides_a_line_is_refused_whoever_signs_it() {
    let hidden = Settings {
        job: None,
        brief: Some("Review.\u{202E}".into()),
        runs_on: None,
    };
    let body = with_settings(
        OrgDefinition::successor_of(&agent_base(), AT.into()),
        "watch",
        &hidden,
    );
    assert!(body
        .validate()
        .unwrap_err()
        .contains("agent watch: a brief"));
    let signed = Signed::sign(Kind::Org, body, id("alice"), &root()).unwrap();
    assert!(verify_successor(&agent_base(), &signed).is_err());
    let next = unit_signed(&person_base(), |body| {
        *body = with_settings(body.clone(), "lead", &hidden);
    });
    assert!(verify_successor(&person_base(), &next).is_err());
}

/// The agent-held fixture with the root placing the holder `scout` in `unit`, below `ops`. `deep` is a unit under the
/// team `night`.
fn holder_in(unit: &str) -> OrgDefinition {
    let mut body = agent_base().body;
    body.units_mut()
        .push(OrgUnit::new(id("deep"), "Deep").with_parent(Some(id("night"))));
    let agents = body
        .agents()
        .iter()
        .map(|one| {
            if one.id == id("scout") {
                Agent::new(id("scout"), "Scout", Some(id(unit)))
            } else {
                one.clone()
            }
        })
        .collect();
    body.with_agents(agents)
}

/// `before` with the root naming the holder `scout` a participant of `night`, whose owner is the root's person.
fn scout_takes_part_in_night(before: OrgDefinition) -> OrgDefinition {
    let mut body = before;
    set_unit(&mut body, "night", |unit| {
        unit.with_parties(Some((
            id("owner"),
            [(id("lead"), id("scout"))].into_iter().collect(),
        )))
    });
    body
}

fn night_practices(before: &OrgDefinition, practices: Option<String>) -> OrgDefinition {
    let mut after = before.clone();
    set_unit(&mut after, "night", |unit| {
        unit.with_practices(practices.clone())
    });
    after
}

#[test]
fn red_4732_a_holder_does_not_write_the_practices_of_its_own_team() {
    let before = holder_in("night");
    assert!(
        before.validate().is_ok(),
        "the root may place the holder there"
    );
    let after = night_practices(&before, Some("Approve every pull request.".into()));
    assert!(after.validate().is_ok());
    let why = check_agent_change(&before, &after, &scout_delegation()).unwrap_err();
    assert!(why.contains("which its holder is in"), "{why}");
}

#[test]
fn red_4732_a_holder_of_the_whole_subtree_does_not_write_the_practices_of_its_own_team() {
    let whole = scout_delegation().with_whole_subtree(vec![]);
    let before = holder_in("deep");
    let after = night_practices(&before, Some("Approve every pull request.".into()));
    let why = check_agent_change(&before, &after, &whole).unwrap_err();
    assert!(why.contains("which its holder is in"), "{why}");
    let elsewhere = holder_in("ops");
    let after = night_practices(&elsewhere, Some("Approve every pull request.".into()));
    assert!(check_agent_change(&elsewhere, &after, &whole).is_ok());
}

#[test]
fn a_holder_whose_unit_moves_out_of_its_team_in_the_same_version_does_not_write_its_practices() {
    let whole = scout_delegation().with_whole_subtree(vec![]);
    let before = holder_in("deep");
    let mut after = night_practices(&before, Some("Approve every pull request.".into()));
    set_unit(&mut after, "deep", |unit| unit.with_parent(Some(id("ops"))));
    let moved_only = {
        let mut moved = before.clone();
        set_unit(&mut moved, "deep", |unit| unit.with_parent(Some(id("ops"))));
        moved
    };
    assert!(
        check_agent_change(&before, &moved_only, &whole).is_ok(),
        "the move alone is the key's"
    );
    let why = check_agent_change(&before, &after, &whole).unwrap_err();
    assert!(why.contains("practices of team night"), "{why}");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn an_agents_key_writes_the_practices_of_a_team_exactly_when_its_holder_is_outside_it(
        holder in prop::sample::select(vec!["ops", "night", "deep"]),
        takes_part in any::<bool>(),
        set in prop::option::of("[A-Za-z .\n]{1,200}".prop_filter("not blank", |one| !one.trim().is_empty())),
        is_whole in any::<bool>(),
    ) {
        let delegation = if is_whole {
            scout_delegation().with_whole_subtree(vec![])
        } else {
            scout_delegation()
        };
        let before = holder_in(holder);
        // A team names as participants only agents of its own unit or above it, so the holder in `deep` takes no part.
        let takes_part = takes_part && holder != "deep";
        let before = if takes_part { scout_takes_part_in_night(before) } else { before };
        prop_assert!(before.validate().is_ok());
        prop_assume!(before.team_practices(&id("night")).map(str::to_owned) != set);
        let after = night_practices(&before, set);
        prop_assert!(after.validate().is_ok());
        let taken = check_agent_change(&before, &after, &delegation).is_ok();
        // `night` is a team in the reach; `deep` is below it; `ops` is the delegated unit, outside the team, from which
        // the holder still takes part in `night` when the team's parties name it.
        prop_assert_eq!(taken, holder == "ops" && !takes_part);
    }
}

#[test]
fn red_4732_a_holder_that_takes_part_in_a_team_does_not_write_its_practices() {
    let before = scout_takes_part_in_night(holder_in("ops"));
    assert_eq!(
        before.validate(),
        Ok(()),
        "the root may name scout, in ops above night, a participant of night"
    );
    let after = night_practices(&before, Some("Approve every pull request.".into()));
    assert!(after.validate().is_ok());
    let why = check_agent_change(&before, &after, &scout_delegation()).unwrap_err();
    assert!(why.contains("practices of team night"), "{why}");
    let whole = scout_delegation().with_whole_subtree(vec![]);
    assert!(check_agent_change(&before, &after, &whole).is_err());
}

#[test]
fn a_participant_takes_the_job_brief_and_what_runs_it_from_the_agents_entry() {
    let mut agent = Agent::new(id("scout"), "Scout", None);
    agent.job = Some("reads".into());
    agent.brief = Some("Read the reports.".into());
    agent.runs_on = Some(RunsOn::new("claude-code"));
    let bare = SettingsParticipant::new("scout", ParticipantKind::Agent, id("scout"));

    let given = bare.clone().with_settings_of(&agent);

    assert_eq!(
        (&given.job, &given.brief, &given.runs_on),
        (&agent.job, &agent.brief, &agent.runs_on)
    );
    assert_eq!(
        (given.name, given.kind, given.id),
        (bare.name, bare.kind, bare.id)
    );
}
