//! Who answers for a team and which participant is which, under an agent-held delegation (docs/protocol.md, "A team's
//! owner and participants" and "An agent-held delegation"). The property: a version an agent's unit key signs leaves
//! every unit's `team_parties` as it was, so no run of such versions changes them either. The key never names a team's
//! owner or participants, never changes or clears the ones the root named, never adds a team with them, and never takes
//! away a team the root named them for. `an_accepted_run_of_agent_versions_leaves_the_parties_as_the_root_named_them`
//! draws the root's parties of two teams in the delegation's reach and two versions of edits (a team added among them),
//! and checks the property over every run the check accepts. The production check is `check_agent_change` (its
//! `check_parties`); breaking that line makes the first property fail. Assumed: the delegation fixture of
//! `agent_unit_key_vectors` (`ops` delegated to `scout`, `night` in its reach with the agent `watch`).
mod common;

use agency_proto::agent_unit_keys::check_agent_change;
use agency_proto::keys::AccountKey;
use agency_proto::org::{OrgDefinition, SignedOrg};
use agency_proto::org_units::OrgUnit;
use agency_proto::Id;
use common::agent_unit_key_vectors::*;
use common::*;
use proptest::prelude::*;
use std::collections::BTreeMap;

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

/// A team's owner and participants, as a version names them (`None`: it names neither).
type Parties = Option<(Id, BTreeMap<Id, Id>)>;

fn unit_mut<'a>(body: &'a mut OrgDefinition, unit: &str) -> &'a mut OrgUnit {
    body.units_mut()
        .iter_mut()
        .find(|one| one.id == id(unit))
        .unwrap()
}

/// The root's version after the delegation: `night` a team naming `night`'s parties, and `spare`, a unit the holder
/// added and no agent is in, a team naming `spare`'s.
fn rooted(night: Parties, spare: Parties) -> OrgDefinition {
    let mut body = OrgDefinition::successor_of(&base(), AT.into());
    *unit_mut(&mut body, "night") = unit_mut(&mut body, "night")
        .clone()
        .with_team(NIGHT)
        .with_parties(night);
    body.units_mut().push(
        OrgUnit::new(id("spare"), "Spare")
            .with_parent(Some(id("ops")))
            .with_added_by(Some(id("scout")))
            .with_team(SPARE)
            .with_parties(spare),
    );
    body
}

fn is_taken(before: &OrgDefinition, after: &OrgDefinition) -> bool {
    check_agent_change(before, after, &scout_delegation()).is_ok()
}

/// Parties the definition may name: an owner who is a member, and up to two participants, each a member or an agent
/// in the reach of both teams, none named twice.
fn parties() -> impl Strategy<Value = Parties> {
    let owner = prop_oneof![Just("owner"), Just("bob"), Just("erin")];
    let named = prop::sample::subsequence(vec!["scout", "watch", "bob", "erin"], 0..=2);
    prop::option::of((owner, named).prop_map(|(owner, named)| {
        let participants = ["first", "second"]
            .into_iter()
            .zip(named)
            .map(|(name, one)| (id(name), id(one)))
            .collect();
        (id(owner), participants)
    }))
}

/// One edit an agent's key might make of a team in its reach.
#[derive(Clone, Debug)]
enum Edit {
    Parties(Parties),
    NoTeam,
    Move,
    Remove,
    Label,
    /// The unit added, when it is not there, as a team naming these parties.
    Add(Parties),
}

fn edit() -> impl Strategy<Value = (&'static str, Edit)> {
    let unit = prop_oneof![Just("night"), Just("spare"), Just("fresh")];
    let what = prop_oneof![
        parties().prop_map(Edit::Parties),
        Just(Edit::NoTeam),
        Just(Edit::Move),
        Just(Edit::Remove),
        Just(Edit::Label),
        parties().prop_map(Edit::Add),
    ];
    (unit, what)
}

fn apply(body: &mut OrgDefinition, (unit, edit): &(&'static str, Edit)) {
    let Some(at) = body.units_mut().iter().position(|one| one.id == id(unit)) else {
        if let Edit::Add(named) = edit {
            body.units_mut().push(
                OrgUnit::new(id(unit), "Added")
                    .with_parent(Some(id("ops")))
                    .with_added_by(Some(id("scout")))
                    .with_team(SPARE)
                    .with_parties(named.clone()),
            );
        }
        return;
    };
    let one = body.units_mut()[at].clone();
    let next = match edit {
        Edit::Parties(named) => one.with_parties(named.clone()),
        Edit::NoTeam => one.without_team(),
        Edit::Move => {
            let mut one = one;
            if let Some(team) = one.team.as_mut() {
                team.node = "https://host.example".into();
            }
            one
        }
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

fn named(body: &OrgDefinition) -> [Parties; 3] {
    ["night", "spare", "fresh"].map(|unit| {
        body.team_parties(&id(unit))
            .map(|found| (found.owner.clone(), found.participants.clone()))
    })
}

#[test]
fn an_agents_key_never_names_the_parties_of_a_team_nor_changes_the_roots() {
    let none = rooted(None, None);
    let erin = Some((id("erin"), BTreeMap::new()));
    let named_by_the_root = rooted(erin.clone(), None);
    let cases = [
        ("names an owner", &none, Edit::Parties(erin.clone())),
        ("adds a team with an owner", &none, Edit::Add(erin.clone())),
        (
            "clears the root's owner",
            &named_by_the_root,
            Edit::Parties(None),
        ),
        (
            "names a participant beside the root's owner",
            &named_by_the_root,
            Edit::Parties(Some((
                id("erin"),
                BTreeMap::from([(id("first"), id("scout"))]),
            ))),
        ),
        (
            "takes away the root's team",
            &named_by_the_root,
            Edit::NoTeam,
        ),
    ];
    for (what, before, edit) in cases {
        let unit = if matches!(edit, Edit::Add(_)) {
            "fresh"
        } else {
            "night"
        };
        let mut after = before.clone();
        apply(&mut after, &(unit, edit));
        assert!(!is_taken(before, &after), "{what}");
    }
}

proptest! {
    #[test]
    fn an_accepted_run_of_agent_versions_leaves_the_parties_as_the_root_named_them(
        night in parties(),
        spare in parties(),
        first in prop::collection::vec(edit(), 1..4),
        second in prop::collection::vec(edit(), 1..4),
    ) {
        let before = rooted(night, spare);
        let mut middle = before.clone();
        first.iter().for_each(|one| apply(&mut middle, one));
        let mut after = middle.clone();
        second.iter().for_each(|one| apply(&mut after, one));
        if is_taken(&before, &middle) {
            prop_assert_eq!(named(&middle), named(&before));
            if is_taken(&middle, &after) {
                prop_assert_eq!(named(&after), named(&before));
            }
        }
    }

    #[test]
    fn an_edit_that_keeps_every_teams_parties_is_still_taken(
        first in prop::collection::vec(edit(), 1..4),
    ) {
        // The rule refuses no more than it must: with no parties anywhere, an edit is refused only for a reason other
        // than the parties (removing `night`, which an agent is in), or because it names some.
        let before = rooted(None, None);
        let mut after = before.clone();
        first.iter().for_each(|one| apply(&mut after, one));
        let names_some = named(&after) != named(&before);
        let removes_night = first.iter().any(|(unit, edit)| *unit == "night" && matches!(edit, Edit::Remove));
        prop_assert_eq!(is_taken(&before, &after), !names_some && !removes_night);
    }
}
