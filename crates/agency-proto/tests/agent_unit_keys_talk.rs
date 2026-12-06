//! Who may write to a team's agents under an agent-held delegation (docs/protocol.md, "An agent-held delegation" and
//! "Who may write to a team's agents"). The property: a version an agent's unit key signs leaves every unit's
//! `talk_custody` as it was, so no run of such versions changes it either. A team whose `talk` the root set is never
//! taken away by one; a team whose `talk` the root never set may still be moved or taken away.
//! `an_accepted_run_of_agent_versions_leaves_who_may_write_as_the_root_set_it` draws the root's settings of two teams
//! in the delegation's reach and two versions of edits (a team added among them), and checks the property over every
//! run the check accepts. Assumed: the delegation fixture of `agent_unit_key_vectors` (`ops` delegated to `scout`,
//! `night` in its reach).
mod common;

use agency_proto::agent_unit_keys::{check_agent_change, verdict};
use agency_proto::keys::AccountKey;
use agency_proto::org::{verify_successor, Custody, OrgDefinition, SignedOrg, Succession};
use agency_proto::org_units::OrgUnit;
use common::agent_unit_key_vectors::*;
use common::*;
use proptest::prelude::*;

fn root() -> AccountKey {
    AccountKey::from_seed([1; 32])
}

fn base() -> SignedOrg {
    static BASE: std::sync::OnceLock<SignedOrg> = std::sync::OnceLock::new();
    BASE.get_or_init(|| agent_delegated(&root(), &genesis(&root())))
        .clone()
}

const NIGHT: &str = "https://night.example";
const SPARE: &str = "https://spare.example";

fn unit_mut<'a>(body: &'a mut OrgDefinition, unit: &str) -> &'a mut OrgUnit {
    body.units_mut()
        .iter_mut()
        .find(|one| one.id == id(unit))
        .unwrap()
}

/// The root's version after the delegation: `night` (which has the agent `watch`) a team with `night`'s setting, and
/// `spare`, a unit the holder added and no agent is in, a team with `spare`'s.
fn rooted(night: Option<Vec<Custody>>, spare: Option<Vec<Custody>>) -> OrgDefinition {
    let mut body = OrgDefinition::successor_of(&base(), AT.into());
    *unit_mut(&mut body, "night") = unit_mut(&mut body, "night")
        .clone()
        .with_team(NIGHT)
        .with_talk_custody(night);
    body.units_mut().push(
        OrgUnit::new(id("spare"), "Spare")
            .with_parent(Some(id("ops")))
            .with_added_by(Some(id("scout")))
            .with_team(SPARE)
            .with_talk_custody(spare),
    );
    body
}

/// Whether the holder of `ops` may sign `after` after `before`, arming or not.
fn is_taken(before: &OrgDefinition, after: &OrgDefinition) -> bool {
    check_agent_change(before, after, &scout_delegation()).is_ok()
}

fn edited(before: &OrgDefinition, edit: impl FnOnce(&mut OrgDefinition)) -> OrgDefinition {
    let mut after = before.clone();
    edit(&mut after);
    after
}

fn no_team(unit: &'static str) -> impl FnOnce(&mut OrgDefinition) {
    move |body| *unit_mut(body, unit) = unit_mut(body, unit).clone().without_team()
}

fn removed(unit: &'static str) -> impl FnOnce(&mut OrgDefinition) {
    move |body| body.units_mut().retain(|one| one.id != id(unit))
}

fn hardware() -> Option<Vec<Custody>> {
    Some(vec![Custody::Hardware])
}

fn browsers_too() -> Option<Vec<Custody>> {
    Some(vec![Custody::Hardware, Custody::Browser])
}

#[test]
fn an_agents_key_never_takes_away_a_team_whose_talk_the_root_set() {
    for set in [hardware(), browsers_too()] {
        let before = rooted(set.clone(), set.clone());
        assert!(
            !is_taken(&before, &edited(&before, no_team("night"))),
            "{set:?}: no longer a team"
        );
        assert!(
            !is_taken(&before, &edited(&before, removed("spare"))),
            "{set:?}: the unit removed"
        );
    }
}

#[test]
fn an_agents_key_still_moves_a_team_and_takes_away_one_whose_talk_the_root_never_set() {
    let before = rooted(None, None);
    let without = edited(&before, no_team("night"));
    assert!(is_taken(&before, &without), "no longer a team");
    assert!(
        is_taken(
            &without,
            &edited(&without, |body| {
                *unit_mut(body, "night") = unit_mut(body, "night").clone().with_team(NIGHT);
            })
        ),
        "a team again, saying nothing"
    );
    assert!(
        is_taken(&before, &edited(&before, removed("spare"))),
        "the unit removed"
    );
    let set = rooted(hardware(), None);
    let moved = edited(&set, |body| {
        unit_mut(body, "night").team.as_mut().unwrap().node = "https://moved.example".into();
    });
    assert!(is_taken(&set, &moved), "moved, its talk kept");
}

/// The same through the whole succession: after a root version sets a team's `talk`, a version of the agent's key that
/// takes the team away is not a successor.
#[test]
fn a_signed_agent_version_that_takes_away_a_team_whose_talk_the_root_set_is_no_successor() {
    let mut body = OrgDefinition::successor_of(&base(), AT.into());
    *unit_mut(&mut body, "night") = unit_mut(&mut body, "night")
        .clone()
        .with_team(NIGHT)
        .with_talk_custody(hardware());
    let rooted =
        agency_proto::Signed::sign(agency_proto::Kind::Org, body, id("alice"), &root()).unwrap();
    assert_eq!(verify_successor(&base(), &rooted), Ok(Succession::Root));

    let taken_away = agent_signed(&rooted, None, no_team("night"));
    assert!(verify_successor(&rooted, &taken_away).is_err());
    assert!(verdict(&rooted, &taken_away).is_err());

    let moved = agent_signed(&rooted, None, |body| {
        unit_mut(body, "night").team.as_mut().unwrap().node = "https://moved.example".into();
    });
    assert_eq!(
        verify_successor(&rooted, &moved),
        Ok(Succession::AgentUnit { unit: id("ops") })
    );
    assert_eq!(moved.body.talk_custody(&id("night")), hardware());
}

/// One edit an agent's key might make of a team in its reach.
#[derive(Clone, Debug)]
enum Edit {
    NoTeam,
    Team(&'static str),
    Move,
    Talk(Option<Vec<Custody>>),
    Remove,
    Label,
    /// The unit added, when it is not there, as a team with this `talk`.
    Add(Option<Vec<Custody>>),
}

fn setting() -> impl Strategy<Value = Option<Vec<Custody>>> {
    prop_oneof![Just(None), Just(hardware()), Just(browsers_too())]
}

fn edit() -> impl Strategy<Value = (&'static str, Edit)> {
    let unit = prop_oneof![Just("night"), Just("spare"), Just("fresh")];
    let what = prop_oneof![
        Just(Edit::NoTeam),
        prop_oneof![Just(NIGHT), Just(SPARE)].prop_map(Edit::Team),
        Just(Edit::Move),
        setting().prop_map(Edit::Talk),
        Just(Edit::Remove),
        Just(Edit::Label),
        setting().prop_map(Edit::Add),
    ];
    (unit, what)
}

fn apply(body: &mut OrgDefinition, (unit, edit): &(&'static str, Edit)) {
    let Some(at) = body.units_mut().iter().position(|one| one.id == id(unit)) else {
        if let Edit::Add(set) = edit {
            body.units_mut().push(
                OrgUnit::new(id(unit), "Added")
                    .with_parent(Some(id("ops")))
                    .with_added_by(Some(id("scout")))
                    .with_team(SPARE)
                    .with_talk_custody(set.clone()),
            );
        }
        return;
    };
    let one = body.units_mut()[at].clone();
    let next = match edit {
        Edit::NoTeam => one.without_team(),
        Edit::Team(node) if one.team.is_none() => one.with_team(*node),
        Edit::Team(_) => one,
        Edit::Move => {
            let mut one = one;
            if let Some(team) = one.team.as_mut() {
                team.node = "https://moved.example".into();
            }
            one
        }
        Edit::Talk(set) => one.with_talk_custody(set.clone()),
        Edit::Remove => {
            body.units_mut().remove(at);
            return;
        }
        Edit::Add(_) => one,
        Edit::Label => {
            let mut one = one;
            one.label = format!("{} again", one.label);
            one
        }
    };
    body.units_mut()[at] = next;
}

fn settings(body: &OrgDefinition) -> [Option<Vec<Custody>>; 3] {
    ["night", "spare", "fresh"].map(|unit| body.talk_custody(&id(unit)))
}

proptest! {
    #[test]
    fn an_accepted_run_of_agent_versions_leaves_who_may_write_as_the_root_set_it(
        night in setting(),
        spare in setting(),
        first in prop::collection::vec(edit(), 1..4),
        second in prop::collection::vec(edit(), 1..4),
    ) {
        let before = rooted(night, spare);
        let mut middle = before.clone();
        first.iter().for_each(|one| apply(&mut middle, one));
        let mut after = middle.clone();
        second.iter().for_each(|one| apply(&mut after, one));
        if is_taken(&before, &middle) {
            prop_assert_eq!(settings(&middle), settings(&before));
            if is_taken(&middle, &after) {
                prop_assert_eq!(settings(&after), settings(&before));
            }
        }
    }

    #[test]
    fn an_edit_of_a_team_whose_talk_the_root_never_set_is_still_taken_when_it_keeps_the_talk(
        first in prop::collection::vec(edit(), 1..4),
    ) {
        // The rule refuses no more than it must: with no setting anywhere, an edit is refused only for a reason other
        // than `talk` (removing `night`, which an agent is in), or because it sets a `talk`.
        let before = rooted(None, None);
        let mut after = before.clone();
        first.iter().for_each(|one| apply(&mut after, one));
        let sets_a_talk = settings(&after) != settings(&before);
        let removes_night = first.iter().any(|(unit, edit)| *unit == "night" && matches!(edit, Edit::Remove));
        prop_assert_eq!(is_taken(&before, &after), !sets_a_talk && !removes_night);
    }
}
