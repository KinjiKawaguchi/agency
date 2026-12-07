//! A team placed by a unit's key on a node outside the org waits for the root (agency#3525, docs/protocol.md, "An
//! agent-held delegation"). The property: a version an agent's unit key signs is *arming* (held for the owner, never
//! marked, refused by every node that takes it as it is) exactly when one of its teams has a `node` whose origin,
//! compared as an envelope's origin is (`home_node_origin`), is not the origin of a team of the version it follows
//! (`prev`). A move between the org's nodes stays marked; a root version moves a team anywhere; a person's unit key
//! follows the same rule. `which_versions_arm_is_decided_by_prev_s_team_origins_alone` draws the origins of the teams
//! before and after and checks the rule over every draw the check accepts. Assumed: the delegation fixture of
//! `agent_unit_key_vectors` (`ops` delegated to `scout`, `night` in its reach, the team `ios` of the base on
//! `https://host.example`), and that `prev`'s own team origins are origins (`validate` keeps them so).
mod common;

use agency_proto::agent_unit_keys::{check_agent_change, Verdict};
use agency_proto::client::home_node_origin;
use agency_proto::keys::AccountKey;
use agency_proto::org::{verify_successor, OrgDefinition, SignedOrg, Succession};
use agency_proto::org_units::OrgUnit;
use agency_proto::signed::{Kind, Signed};
use common::agent_unit_key_vectors::*;
use common::*;
use proptest::prelude::*;
use std::collections::BTreeSet;

/// The origin of the base's team `ios`: a node of the org in every `prev` here.
const HOST: &str = "https://host.example";
const NIGHT: &str = "https://night.example";
const SPARE: &str = "https://spare.example";
/// A node that runs no team of the org.
const OUTSIDE: &str = "https://outside.example";

fn root() -> AccountKey {
    AccountKey::from_seed([1; 32])
}

fn base() -> SignedOrg {
    static BASE: std::sync::OnceLock<SignedOrg> = std::sync::OnceLock::new();
    BASE.get_or_init(|| agent_delegated(&root(), &genesis(&root())))
        .clone()
}

fn unit_mut<'a>(body: &'a mut OrgDefinition, unit: &str) -> &'a mut OrgUnit {
    body.units_mut()
        .iter_mut()
        .find(|one| one.id == id(unit))
        .unwrap()
}

/// The root's version after the delegation: `night` a team on `night`, and `spare`, a unit the holder added, a team on
/// `spare` (`None` leaves the unit without a team). Neither team's `talk` is set, so a version of the agent may move or
/// take away either.
fn rooted(night: Option<&str>, spare: Option<&str>) -> OrgDefinition {
    let mut body = OrgDefinition::successor_of(&base(), AT.into());
    if let Some(node) = night {
        *unit_mut(&mut body, "night") = unit_mut(&mut body, "night").clone().with_team(node);
    }
    let mut spare_unit = OrgUnit::new(id("spare"), "Spare")
        .with_parent(Some(id("ops")))
        .with_added_by(Some(id("scout")));
    if let Some(node) = spare {
        spare_unit = spare_unit.with_team(node);
    }
    body.units_mut().push(spare_unit);
    body
}

fn edited(before: &OrgDefinition, edit: impl FnOnce(&mut OrgDefinition)) -> OrgDefinition {
    let mut after = before.clone();
    edit(&mut after);
    after
}

fn moved(unit: &'static str, node: &'static str) -> impl FnOnce(&mut OrgDefinition) {
    move |body| unit_mut(body, unit).team.as_mut().unwrap().node = node.into()
}

/// A unit `batch` in the holder's reach, added by it, a team on `node`.
fn added_team(node: &'static str) -> impl FnOnce(&mut OrgDefinition) {
    move |body| {
        body.units_mut().push(
            OrgUnit::new(id("batch"), "Batch")
                .with_parent(Some(id("ops")))
                .with_added_by(Some(id("scout")))
                .with_team(node),
        )
    }
}

fn verdict_of(before: &OrgDefinition, after: &OrgDefinition) -> Verdict {
    check_agent_change(before, after, &scout_delegation())
        .unwrap_or_else(|why| panic!("the rules take the version (held or marked): {why}"))
}

fn is_marked(before: &OrgDefinition, after: &OrgDefinition) -> bool {
    verdict_of(before, after).is_marked()
}

// T1: a move between the org's nodes stays immediate.
#[test]
fn a_move_to_the_node_of_another_team_of_prev_is_marked() {
    let before = rooted(Some(NIGHT), Some(SPARE));
    assert!(
        is_marked(&before, &edited(&before, moved("night", SPARE))),
        "to spare's node"
    );
    assert!(
        is_marked(&before, &edited(&before, moved("night", HOST))),
        "to ios's node"
    );
}

// T2: a move to a node outside the org is held.
#[test]
fn a_move_to_a_node_no_team_of_prev_has_is_held() {
    let before = rooted(Some(NIGHT), Some(SPARE));
    assert!(!is_marked(
        &before,
        &edited(&before, moved("night", OUTSIDE))
    ));
}

// Point 4 of the spec: the owner is told which team goes where.
#[test]
fn the_held_change_names_the_team_and_the_node_it_goes_to() {
    let before = rooted(Some(NIGHT), Some(SPARE));
    let verdict = verdict_of(&before, &edited(&before, moved("night", OUTSIDE)));
    let words: Vec<String> = verdict.arming.iter().map(ToString::to_string).collect();
    assert!(
        words
            .iter()
            .any(|one| one.contains("night") && one.contains(OUTSIDE)),
        "{words:?}"
    );
}

// T3: a team added on a new node, or given one when it had none, is held; on an org node it is marked.
#[test]
fn a_team_added_or_given_a_node_outside_the_org_is_held_and_inside_it_marked() {
    let before = rooted(Some(NIGHT), None);
    assert!(
        !is_marked(&before, &edited(&before, added_team(OUTSIDE))),
        "added, outside"
    );
    assert!(
        is_marked(&before, &edited(&before, added_team(NIGHT))),
        "added, on night's node"
    );
    let given = |node: &'static str| {
        move |body: &mut OrgDefinition| {
            *unit_mut(body, "spare") = unit_mut(body, "spare").clone().with_team(node)
        }
    };
    assert!(
        !is_marked(&before, &edited(&before, given(OUTSIDE))),
        "given, outside"
    );
    assert!(
        is_marked(&before, &edited(&before, given(HOST))),
        "given, on ios's node"
    );
}

// T3 on the base the vectors use: `night` has no team there, so the org's only node is `ios`'s.
#[test]
fn on_the_base_a_team_given_the_node_of_ios_is_marked_and_any_other_is_held() {
    let before = OrgDefinition::successor_of(&base(), AT.into());
    let given = |node: &'static str| {
        move |body: &mut OrgDefinition| {
            *unit_mut(body, "night") = unit_mut(body, "night").clone().with_team(node)
        }
    };
    assert!(is_marked(&before, &edited(&before, given(HOST))));
    assert!(!is_marked(&before, &edited(&before, given(NIGHT))));
}

// A node taken away never waits.
#[test]
fn a_node_taken_away_is_marked() {
    let before = rooted(Some(NIGHT), Some(SPARE));
    let without = edited(&before, |body| {
        *unit_mut(body, "spare") = unit_mut(body, "spare").clone().without_team()
    });
    assert!(is_marked(&before, &without));
}

// T4: a node becomes the org's only through a version that is taken, so the agent alone never makes one.
#[test]
fn the_two_step_through_an_added_team_is_held_at_both_steps() {
    let before = rooted(Some(NIGHT), Some(SPARE));
    let first = edited(&before, added_team(OUTSIDE));
    assert!(
        !is_marked(&before, &first),
        "the team added on the new node"
    );
    // The first is held, so the head is still `before`: the next version follows it, not the held one.
    assert!(
        !is_marked(&before, &edited(&before, moved("night", OUTSIDE))),
        "the move signed after the held version"
    );
    // Once the owner took the first, the node is the org's, and the move is a move between its nodes.
    assert!(is_marked(&first, &edited(&first, moved("night", OUTSIDE))));
}

// T5: only `prev` counts, not the history.
#[test]
fn a_node_that_ran_a_team_only_before_prev_is_outside_the_org() {
    let before = rooted(Some(NIGHT), Some(SPARE));
    let without = edited(&before, |body| {
        *unit_mut(body, "night") = unit_mut(body, "night").clone().without_team()
    });
    assert!(is_marked(&before, &without), "night's team taken away");
    assert!(
        !is_marked(&without, &edited(&without, moved("spare", NIGHT))),
        "night's old node, which no team of prev has"
    );
}

// T6: origins are compared as an envelope's are: the host in lower case, the scheme's default port left out; never
// more loosely.
#[test]
fn an_origin_is_compared_as_an_envelopes_origin_is() {
    let before = rooted(Some(NIGHT), Some(SPARE));
    for same in [
        "https://SPARE.example",
        "https://spare.example:443",
        "https://Spare.Example:443/",
    ] {
        let after = edited(&before, |body| {
            unit_mut(body, "night").team.as_mut().unwrap().node = same.into()
        });
        assert!(is_marked(&before, &after), "{same} is spare's origin");
    }
    for other in [
        "https://spare.example:8443",
        "http://spare.example",
        "https://spare.example.",
        "https://xn--spare.example",
        "https://spare.example.evil.example",
    ] {
        let after = edited(&before, |body| {
            unit_mut(body, "night").team.as_mut().unwrap().node = other.into()
        });
        assert!(!is_marked(&before, &after), "{other} is not spare's origin");
    }
}

// T7: every node classifies the version, so one that the sequencer marked is still refused when taken as it is.
#[test]
fn a_marked_version_that_places_a_team_outside_the_org_is_refused_by_a_reader() {
    let inside = agent_signed(&base(), None, |body| {
        *unit_mut(body, "night") = unit_mut(body, "night").clone().with_team(HOST)
    });
    assert_eq!(
        verify_successor(&base(), &inside),
        Ok(Succession::AgentUnit { unit: id("ops") }),
        "on ios's node: taken"
    );
    let outside = agent_signed(&base(), None, |body| {
        *unit_mut(body, "night") = unit_mut(body, "night").clone().with_team(OUTSIDE)
    });
    assert!(
        verify_successor(&base(), &outside).is_err(),
        "marked, and still refused"
    );
}

// T8: the root's key moves a team anywhere, as before.
#[test]
fn a_root_version_places_a_team_anywhere() {
    let mut body = OrgDefinition::successor_of(&base(), AT.into());
    *unit_mut(&mut body, "night") = unit_mut(&mut body, "night").clone().with_team(OUTSIDE);
    let signed = Signed::sign(Kind::Org, body, id("alice"), &root()).unwrap();
    assert_eq!(verify_successor(&base(), &signed), Ok(Succession::Root));
}

// A person's unit key (decided on #3525: the same rule as an agent's) places no team on any node today: its allowlist
// keeps every team unit below the unit as it was, so a team added, moved or given a node is refused, an org node
// included. This keeps that so: a change that lets it place teams must bring the rule above with it.
#[test]
fn a_persons_unit_key_places_no_team_on_any_node() {
    use common::unit_key_vectors::{add_web, delegated, unit_signed};
    let base = delegated(&root(), &genesis(&root()));
    assert!(team_origins(&base.body).contains(HOST));
    assert_eq!(
        verify_successor(&base, &unit_signed(&base, add_web)),
        Ok(Succession::Unit { unit: id("dev") }),
        "the key signs a unit below it"
    );
    for node in [HOST, OUTSIDE] {
        let added = |body: &mut OrgDefinition| {
            body.units_mut().push(
                OrgUnit::new(id("web"), "Web")
                    .with_parent(Some(id("dev")))
                    .with_team(node),
            )
        };
        assert!(
            verify_successor(&base, &unit_signed(&base, added)).is_err(),
            "added on {node}"
        );
        let with_web = unit_signed(&base, add_web);
        let given = unit_signed(&with_web, |body| {
            *unit_mut(body, "web") = unit_mut(body, "web").clone().with_team(node)
        });
        assert!(
            verify_successor(&with_web, &given).is_err(),
            "given on {node}"
        );
    }
    let move_ios = |body: &mut OrgDefinition| {
        unit_mut(body, "ios").team.as_mut().unwrap().node = OUTSIDE.into()
    };
    assert!(
        verify_successor(&base, &unit_signed(&base, move_ios)).is_err(),
        "ios moved"
    );
}

/// The normalized origins of the teams of `definition`.
fn team_origins(definition: &OrgDefinition) -> BTreeSet<String> {
    definition
        .teams()
        .filter_map(|team| home_node_origin(&team.node))
        .collect()
}

/// Origins a `prev` may have (each an origin, as `validate` keeps them).
const PREV_ORIGINS: [&str; 4] = [
    "https://a.example",
    "https://b.example",
    "https://c.example:8443",
    HOST,
];
/// Origins a version may give, spellings and near misses among them.
const NEXT_ORIGINS: [&str; 10] = [
    "https://a.example",
    "https://A.EXAMPLE",
    "https://a.example:443",
    "https://b.example",
    "https://b.example:8443",
    "https://c.example:8443",
    "https://c.example",
    "http://a.example",
    "https://d.example",
    HOST,
];

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, ..ProptestConfig::default() })]

    #[test]
    fn which_versions_arm_is_decided_by_prev_s_team_origins_alone(
        night_before in proptest::option::of(0..PREV_ORIGINS.len()),
        spare_before in proptest::option::of(0..PREV_ORIGINS.len()),
        night_after in proptest::option::of(0..NEXT_ORIGINS.len()),
        spare_after in proptest::option::of(0..NEXT_ORIGINS.len()),
        batch in proptest::option::of(0..NEXT_ORIGINS.len()),
    ) {
        let before = rooted(night_before.map(|i| PREV_ORIGINS[i]), spare_before.map(|i| PREV_ORIGINS[i]));
        let after = edited(&before, |body| {
            for (unit, choice) in [("night", night_after), ("spare", spare_after)] {
                let one = unit_mut(body, unit).clone();
                *unit_mut(body, unit) = match choice {
                    Some(i) => one.with_team(NEXT_ORIGINS[i]),
                    None => one.without_team(),
                };
            }
            if let Some(i) = batch {
                added_team(NEXT_ORIGINS[i])(body);
            }
        });
        let verdict = check_agent_change(&before, &after, &scout_delegation());
        prop_assume!(verdict.is_ok());
        let org = team_origins(&before);
        let outside = after
            .teams()
            .any(|team| home_node_origin(&team.node).is_none_or(|origin| !org.contains(&origin)));
        prop_assert_eq!(!verdict.unwrap().is_marked(), outside);
    }
}
