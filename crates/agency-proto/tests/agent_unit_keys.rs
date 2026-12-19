//! An agent-held delegation (agency#2024). The property: a version an agent's unit key signs, and that no arming
//! change makes, changes nothing but what is in the delegation's reach. It never changes the root, the owner, a
//! member's account, role or keys, the node of a team outside the reach, or a budget or a target outside it, and never takes the
//! weekly budgets of its subtree past the ceiling. `an_accepted_version_leaves_what_is_outside_the_reach_as_it_was`
//! applies every edit of a catalogue, alone and two at a time, and checks that for each one the check accepted.
mod common;

use agency_proto::agent_unit_keys::{
    check_agent_change, note_ok, taken_back, verdict, AgentDelegation, Arming, Verdict,
};
use agency_proto::keys::AccountKey;
use agency_proto::org::{
    verify_successor, Custody, OrgDefinition, Person, Role, SignedOrg, Succession,
};
use agency_proto::org_units::{Agent, OrgUnit};
use agency_proto::seat::{External, Seat};
use agency_proto::target::{Target, TargetValue};
use agency_proto::timestamp::Date;
use common::agent_unit_key_vectors::*;
use common::*;

type Edit = Box<dyn Fn(&mut OrgDefinition)>;

fn root() -> AccountKey {
    AccountKey::from_seed([1; 32])
}

fn base() -> SignedOrg {
    static BASE: std::sync::OnceLock<SignedOrg> = std::sync::OnceLock::new();
    BASE.get_or_init(|| agent_delegated(&root(), &genesis(&root())))
        .clone()
}

fn next_of(edit: &dyn Fn(&mut OrgDefinition)) -> OrgDefinition {
    let mut body = OrgDefinition::successor_of(&base(), AT.into());
    edit(&mut body);
    body
}

fn set_agents(body: &mut OrgDefinition, edit: impl FnOnce(&mut Vec<Agent>)) {
    let mut agents = body.agents().to_vec();
    edit(&mut agents);
    *body = body.clone().with_agents(agents);
}

fn unit_mut<'a>(body: &'a mut OrgDefinition, unit: &str) -> &'a mut OrgUnit {
    body.units_mut()
        .iter_mut()
        .find(|one| one.id == id(unit))
        .unwrap()
}

fn person_mut<'a>(body: &'a mut OrgDefinition, person: &str) -> &'a mut Person {
    body.people
        .iter_mut()
        .find(|one| one.id == id(person))
        .unwrap()
}

/// What `check_agent_change` makes of an edit of `base`.
#[derive(Debug, PartialEq)]
enum Outcome {
    Marked,
    Arming,
    Refused,
}

fn outcome(edit: &dyn Fn(&mut OrgDefinition)) -> Outcome {
    match check_agent_change(&base().body, &next_of(edit), &scout_delegation()) {
        Err(_) => Outcome::Refused,
        Ok(found) if found.arming.is_empty() => Outcome::Marked,
        Ok(_) => Outcome::Arming,
    }
}

/// The delegation handed on to `watch`, replaced by `next`.
fn set_watch(body: &mut OrgDefinition, next: agency_proto::agent_unit_keys::AgentDelegation) {
    body.root.agent_delegations = vec![scout_delegation(), next];
}

fn add_units(body: &mut OrgDefinition, count: usize) {
    for n in 0..count {
        body.units_mut().push(
            OrgUnit::new(id(&format!("w{n}")), "W")
                .with_parent(Some(id("ops")))
                .with_added_by(Some(id("scout"))),
        );
    }
}

fn add_agents(body: &mut OrgDefinition, count: usize) {
    set_agents(body, |agents| {
        for n in 0..count {
            let label = format!("Worker {n}");
            agents.push(agent_labelled(&format!("x{n}"), &label, "ops"));
        }
    });
}

fn add_externals(body: &mut OrgDefinition, count: usize) {
    for n in 0..count {
        body.externals.push(External {
            id: id(&format!("e{n}")),
            label: format!("Party {n}"),
            ask_about: vec![],
            relays: vec![id("erin")],
            added_by: Some(id("scout")),
        });
    }
}

fn units_of(definition: &OrgDefinition) -> Vec<OrgUnit> {
    definition.clone().units_mut().clone()
}

fn person(raw: &str) -> Person {
    Person::new(
        id(raw),
        raw,
        id(raw),
        AccountKey::from_seed([0x50; 32]).public(),
    )
}

fn agent_labelled(raw: &str, label: &str, unit: &str) -> Agent {
    Agent::new(id(raw), label, Some(id(unit))).with_added_by(Some(id("scout")))
}

/// Gives `unit` a target for the KPI `activation`.
fn set_target(body: &mut OrgDefinition, unit: &str) {
    let target = Target::new(
        id("activation"),
        TargetValue::parse("41.5").unwrap(),
        Date::parse("2027-03-31").unwrap(),
    );
    let set = unit_mut(body, unit).clone().with_targets(vec![target]);
    *unit_mut(body, unit) = set;
}

fn catalogue() -> Vec<(&'static str, Outcome, Edit)> {
    use Outcome::{Arming, Marked, Refused};
    let mut entries: Vec<(&'static str, Outcome, Edit)> = vec![];
    let mut add = |name, outcome, edit: Edit| entries.push((name, outcome, edit));
    add(
        "adds a helper, a unit and an external party",
        Marked,
        Box::new(add_helper),
    );
    add(
        "renames the unit night",
        Marked,
        Box::new(|b| unit_mut(b, "night").label = "Nights".into()),
    );
    add(
        "sets a weekly budget inside the ceiling",
        Marked,
        Box::new(|b| unit_mut(b, "night").weekly_budget_usd = Some(100)),
    );
    add(
        "sets a target of a unit inside its reach",
        Marked,
        Box::new(|b| set_target(b, "night")),
    );
    add(
        "heads night by its agent",
        Marked,
        Box::new(|b| unit_mut(b, "night").head = Some(id("watch"))),
    );
    add(
        "adds an agent with a plain label",
        Marked,
        Box::new(|b| set_agents(b, |a| a.push(agent_labelled("runner", "Runner", "ops")))),
    );
    add(
        "sets a team's node in the reach, on a node a team of the org runs on",
        Marked,
        Box::new(|b| {
            *unit_mut(b, "night") = unit_mut(b, "night")
                .clone()
                .with_team("https://host.example")
        }),
    );
    add(
        "sets a team's node in the reach, on a node no team of the org runs on",
        Arming,
        Box::new(|b| {
            *unit_mut(b, "night") = unit_mut(b, "night")
                .clone()
                .with_team("https://night.example")
        }),
    );
    add(
        "sets a team's node outside the reach",
        Refused,
        Box::new(|b| {
            *unit_mut(b, "dev") = unit_mut(b, "dev").clone().with_team("https://dev.example")
        }),
    );
    add(
        "lets browsers write to the agents of a team in the reach",
        Refused,
        Box::new(|b| {
            *unit_mut(b, "night") = unit_mut(b, "night")
                .clone()
                .with_team("https://night.example")
                .with_talk_custody(Some(vec![Custody::Hardware, Custody::Browser]))
        }),
    );
    add(
        "says the default of who writes to a team's agents, which the root alone says",
        Refused,
        Box::new(|b| {
            *unit_mut(b, "night") = unit_mut(b, "night")
                .clone()
                .with_team("https://night.example")
                .with_talk_custody(Some(vec![Custody::Hardware]))
        }),
    );
    add(
        "names the owner of a team in the reach, which the root alone names",
        Refused,
        Box::new(|b| {
            *unit_mut(b, "night") = unit_mut(b, "night")
                .clone()
                .with_team("https://night.example")
                .with_parties(Some((id("erin"), Default::default())))
        }),
    );
    add(
        "makes a participant of a team in the reach its own agent",
        Refused,
        Box::new(|b| {
            *unit_mut(b, "night") = unit_mut(b, "night")
                .clone()
                .with_team("https://night.example")
                .with_parties(Some((
                    id("erin"),
                    std::collections::BTreeMap::from([(id("lead"), id("scout"))]),
                )))
        }),
    );
    add(
        "adds a member in its place",
        Arming,
        Box::new(|b| {
            let one = b.person_in(person("dana"), Some(id("ops")));
            b.people.push(one);
        }),
    );
    add(
        "changes the delegation handed on",
        Arming,
        Box::new(|b| set_watch(b, watch_delegation().with_limits(1, 10, 0, 0))),
    );
    add(
        "takes the delegation handed on away",
        Marked,
        Box::new(|b| b.root.agent_delegations.truncate(1)),
    );
    add(
        "sets a budget past the ceiling",
        Refused,
        Box::new(|b| unit_mut(b, "night").weekly_budget_usd = Some(101)),
    );
    add(
        "changes the record of the delegated unit",
        Refused,
        Box::new(|b| unit_mut(b, "ops").label = "Ops".into()),
    );
    add(
        "changes the org's label",
        Refused,
        Box::new(|b| b.label = "Other".into()),
    );
    add(
        "revokes a key",
        Refused,
        Box::new(|b| b.revoked.push(AccountKey::from_seed([0x51; 32]).public())),
    );
    add(
        "changes the owner's role",
        Refused,
        Box::new(|b| person_mut(b, "owner").role = Role::Answerer),
    );
    add(
        "changes a member's role",
        Refused,
        Box::new(|b| person_mut(b, "bob").role = Role::Answerer),
    );
    add(
        "moves a member into its place",
        Refused,
        Box::new(|b| {
            let bob = person_mut(b, "bob").clone();
            let moved = b.person_in(bob, Some(id("ops")));
            *person_mut(b, "bob") = moved;
        }),
    );
    add(
        "changes a unit outside its reach",
        Refused,
        Box::new(|b| unit_mut(b, "dev").label = "Dev".into()),
    );
    add(
        "sets a target of a unit outside its reach",
        Refused,
        Box::new(|b| set_target(b, "app")),
    );
    add(
        "sets a budget outside its reach",
        Refused,
        Box::new(|b| unit_mut(b, "app").weekly_budget_usd = Some(1)),
    );
    add(
        "removes a unit outside its reach",
        Refused,
        Box::new(|b| b.units_mut().retain(|one| one.id != id("ios"))),
    );
    add(
        "moves a unit out",
        Refused,
        Box::new(|b| unit_mut(b, "night").parent = Some(id("dev"))),
    );
    add(
        "heads night by a member outside it",
        Refused,
        Box::new(|b| unit_mut(b, "night").head = Some(id("bob"))),
    );
    add(
        "changes its own delegation",
        Refused,
        Box::new(|b| b.root.agent_delegations = vec![scout_delegation().with_ceiling(1_000)]),
    );
    add(
        "removes the holder",
        Refused,
        Box::new(|b| set_agents(b, |a| a.retain(|one| one.id != id("scout")))),
    );
    add(
        "moves the holder",
        Refused,
        Box::new(|b| set_agents(b, |a| a[1].unit = Some(id("dev")))),
    );
    add(
        "changes the sequencer key",
        Refused,
        Box::new(|b| b.root.sequencer = Some(AccountKey::from_seed([0x52; 32]).public())),
    );
    add(
        "names the owner a relay of an external party",
        Refused,
        Box::new(|b| b.externals[0].relays = vec![id("owner")]),
    ); // the owner's id appears
    add(
        "adds an external party relayed by the owner",
        Refused,
        Box::new(|b| {
            b.externals.push(External {
                id: id("agent-ext"),
                label: "Ext".into(),
                ask_about: vec![],
                relays: vec![id("owner")],
                added_by: Some(id("scout")),
            })
        }),
    );
    add(
        "adds a seat the owner relays",
        Refused,
        Box::new(|b| {
            let seat = Seat::new(id("chair"), "Chair");
            let mut seat = b.seat_in(seat, Some(id("ops")));
            seat.relays = vec![id("owner")];
            b.seats.push(seat);
        }),
    );
    add(
        "adds an agent that looks like a member",
        Refused,
        Box::new(|b| set_agents(b, |a| a.push(agent_labelled("bobby", "Bоb", "ops")))),
    );
    add(
        "adds an agent that looks like a reserved word",
        Refused,
        Box::new(|b| set_agents(b, |a| a.push(agent_labelled("boss", "0wner", "ops")))),
    );
    add(
        "adds an agent that looks like another agent",
        Refused,
        Box::new(|b| set_agents(b, |a| a.push(agent_labelled("scout2", "Scοut", "ops")))),
    );
    add(
        "adds an agent that looks like an external party",
        Refused,
        Box::new(|b| set_agents(b, |a| a.push(agent_labelled("v", "Vend0r", "ops")))),
    );
    add(
        "adds an agent outside the unit",
        Refused,
        Box::new(|b| set_agents(b, |a| a.push(agent_labelled("far", "Far", "dev")))),
    );
    add(
        "adds an agent with another holder's name on it",
        Refused,
        Box::new(|b| {
            set_agents(b, |a| {
                a.push(Agent::new(id("anon"), "Anon", Some(id("ops"))))
            })
        }),
    );
    add(
        "adds a retired id again",
        Refused,
        Box::new(|b| {
            *b = b.clone().with_retired_agents(vec![id("old")]);
            set_agents(b, |a| a.push(agent_labelled("old", "Old", "ops")));
        }),
    );
    add(
        "retires an id that was not removed",
        Refused,
        Box::new(|b| *b = b.clone().with_retired_agents(vec![id("lead")])),
    );
    add(
        "adds 51 units",
        Refused,
        Box::new(|b| {
            for n in 0..51 {
                b.units_mut().push(
                    OrgUnit::new(id(&format!("u{n}")), "U")
                        .with_parent(Some(id("ops")))
                        .with_added_by(Some(id("scout"))),
                );
            }
        }),
    );
    add(
        "removes the lead agent of dev",
        Refused,
        Box::new(|b| set_agents(b, |a| a.retain(|one| one.id != id("lead")))),
    );
    add(
        "adds an agent whose label is only punctuation",
        Refused,
        Box::new(|b| set_agents(b, |a| a.push(agent_labelled("dots", "- . -", "ops")))),
    );
    add(
        "adds an agent named for a reserved word",
        Refused,
        Box::new(|b| set_agents(b, |a| a.push(agent_labelled("adm", "Ａdmin", "ops")))),
    );
    add(
        "adds an agent named for another reserved word",
        Refused,
        Box::new(|b| set_agents(b, |a| a.push(agent_labelled("sec", "Sec urity", "ops")))),
    );
    add("adds 50 units", Marked, Box::new(|b| add_units(b, 50)));
    add("adds 200 agents", Marked, Box::new(|b| add_agents(b, 200)));
    add("adds 201 agents", Refused, Box::new(|b| add_agents(b, 201)));
    add(
        "adds 20 external parties",
        Marked,
        Box::new(|b| add_externals(b, 20)),
    );
    add(
        "adds 21 external parties",
        Refused,
        Box::new(|b| add_externals(b, 21)),
    );
    entries
}

#[test]
fn every_edit_of_the_catalogue_is_marked_held_or_refused_as_named() {
    for (name, expected, edit) in catalogue() {
        assert_eq!(outcome(&*edit), expected, "{name}");
    }
}

/// What a version the check accepted without an arming change left as it was.
fn assert_outside_the_reach_unchanged(before: &OrgDefinition, after: &OrgDefinition, what: &str) {
    let reach = [id("ops"), id("night")];
    let in_reach =
        |unit: &Option<agency_proto::Id>| unit.as_ref().is_some_and(|one| reach.contains(one));
    let (root_before, root_after) = (&before.root, &after.root);
    assert_eq!(
        (
            &root_before.account,
            &root_before.public_key,
            &root_before.recovery,
            &root_before.pending,
            &root_before.sequencer,
            &root_before.delegations
        ),
        (
            &root_after.account,
            &root_after.public_key,
            &root_after.recovery,
            &root_after.pending,
            &root_after.sequencer,
            &root_after.delegations
        ),
        "{what}: the root"
    );
    assert_eq!(
        root_before.agent_delegations.first(),
        root_after.agent_delegations.first(),
        "{what}: its own delegation"
    );
    assert_eq!(
        (&before.label, &before.revoked, &before.kpis),
        (&after.label, &after.revoked, &after.kpis),
        "{what}: the org's own words"
    );
    for old in &before.people {
        let Some(now) = after.people.iter().find(|one| one.id == old.id) else {
            assert!(
                old.account != before.root.account,
                "{what}: the owner stays"
            );
            continue;
        };
        assert_eq!(
            (
                &old.account,
                old.role,
                &old.public_key,
                &old.devices,
                &old.label
            ),
            (
                &now.account,
                now.role,
                &now.public_key,
                &now.devices,
                &now.label
            ),
            "{what}: a member's account, role and keys"
        );
    }
    for now in &after.people {
        let is_new = !before.people.iter().any(|one| one.id == now.id);
        assert!(!is_new, "{what}: a member added without the owner");
    }
    let (units_before, units_after) = (units_of(before), units_of(after));
    for old in &units_before {
        let now = units_after.iter().find(|one| one.id == old.id);
        let node = |unit: Option<&OrgUnit>| unit.and_then(|one| one.team.clone());
        if !reach.contains(&old.id) {
            assert_eq!(node(Some(old)), node(now), "{what}: the node of {}", old.id);
        }
        if !reach.contains(&old.id) && old.id != id("night") {
            assert_eq!(Some(old), now, "{what}: unit {} outside the reach", old.id);
        }
    }
    let total = |definition: &OrgDefinition| -> u64 {
        units_of(definition)
            .iter()
            .filter(|one| reach.contains(&one.id) || in_reach(&one.parent))
            .map(|one| u64::from(one.weekly_budget_usd.unwrap_or(0)))
            .sum()
    };
    assert!(
        total(after) <= total(before).max(100),
        "{what}: budgets past the ceiling"
    );
}

#[test]
fn an_accepted_version_leaves_what_is_outside_the_reach_as_it_was() {
    accepted_versions_leave_what_is_outside_the_reach(&scout_delegation());
}

#[test]
fn an_accepted_version_of_a_whole_subtree_delegation_leaves_what_is_outside_the_subtree_as_it_was()
{
    accepted_versions_leave_what_is_outside_the_reach(&scout_whole_delegation());
}

fn accepted_versions_leave_what_is_outside_the_reach(delegation: &AgentDelegation) {
    let entries = catalogue();
    let mut accepted = 0;
    for (first_name, _, first) in &entries {
        for (second_name, _, second) in std::iter::once(&(
            "",
            Outcome::Marked,
            Box::new(|_: &mut OrgDefinition| {}) as Edit,
        ))
        .chain(entries.iter())
        {
            let mut body = OrgDefinition::successor_of(&base(), AT.into());
            first(&mut body);
            second(&mut body);
            let what = format!("{first_name} + {second_name}");
            let Ok(found) = check_agent_change(&base().body, &body, delegation) else {
                continue;
            };
            if found.arming.is_empty() {
                accepted += 1;
                assert_outside_the_reach_unchanged(&base().body, &body, &what);
            }
        }
    }
    assert!(
        accepted > 20,
        "the property is not vacuous: {accepted} accepted"
    );
}

#[test]
fn a_held_change_is_named_for_the_owner() {
    let held = |edit: &dyn Fn(&mut OrgDefinition)| {
        check_agent_change(&base().body, &next_of(edit), &scout_delegation())
            .unwrap()
            .arming
    };
    let added = held(&|b| {
        let one = b.person_in(person("dana"), Some(id("ops")));
        b.people.push(one);
    });
    assert_eq!(added, vec![Arming::PersonAdded(id("dana"))]);
    let delegation = held(&|b| set_watch(b, watch_delegation().with_limits(1, 10, 0, 0)));
    assert_eq!(delegation, vec![Arming::DelegationSet(id("night"))]);
}

#[test]
fn the_removals_of_a_version_are_counted_for_the_limits() {
    let counted = |edit: &dyn Fn(&mut OrgDefinition)| {
        check_agent_change(&base().body, &next_of(edit), &scout_delegation())
            .unwrap()
            .removals
    };
    assert_eq!(counted(&|b| b.root.agent_delegations.truncate(1)), 1);
    assert_eq!(counted(&remove_vendor), 1);
    assert_eq!(
        outcome(&|b| b.units_mut().retain(|one| one.id != id("night"))),
        Outcome::Refused,
        "a unit with an agent in it cannot go"
    );
}

fn signed_with(edit: impl FnOnce(&mut OrgDefinition), note: Option<&str>) -> SignedOrg {
    agent_signed(&base(), note, edit)
}

#[test]
fn a_version_of_the_agents_key_is_taken_when_it_is_signed_and_marked_and_in_reach() {
    let next = signed_with(add_helper, Some("for the nightly run"));
    assert_eq!(
        verify_successor(&base(), &next),
        Ok(Succession::AgentUnit { unit: id("ops") })
    );
    let (unit, found) = verdict(&base(), &next).unwrap();
    assert_eq!((unit, found.is_marked()), (id("ops"), true));
}

#[test]
fn a_version_unmarked_unsigned_or_with_another_note_is_refused() {
    let refused = |next: &SignedOrg| verify_successor(&base(), next).unwrap_err();
    let next = signed_with(add_helper, Some("for the nightly run"));
    let unmarked = SignedOrg {
        sequence: None,
        ..next.clone()
    };
    assert!(refused(&unmarked).contains("marked"));
    let other_note = SignedOrg {
        note: Some("another".into()),
        ..next.clone()
    };
    assert!(refused(&other_note).contains("not signed by the key"));
    let no_note = SignedOrg {
        note: None,
        ..next.clone()
    };
    assert!(refused(&no_note).contains("not signed by the key"));
    let other_unit = SignedOrg {
        unit: Some(id("night")),
        ..next.clone()
    };
    assert!(
        refused(&other_unit).contains("not signed by the key")
            || refused(&other_unit).contains("not delegated")
    );
    let long = "x".repeat(201);
    let too_long = signed_with(add_helper, Some(&long));
    assert!(refused(&too_long).contains("note"));
    let line_break = signed_with(add_helper, Some("two\nlines"));
    assert!(refused(&line_break).contains("note"));
    let by_person_key = SignedOrg {
        signer: id("alice"),
        ..next
    };
    assert!(refused(&by_person_key).contains("not signed by the key"));
}

#[test]
fn a_version_after_the_end_of_the_delegation_is_refused() {
    let mut body = OrgDefinition::successor_of(&base(), "2027-02-01T00:00:00Z".into());
    add_helper(&mut body);
    let late = agent_signed_body(body, None);
    assert!(verify_successor(&base(), &late)
        .unwrap_err()
        .contains("ended"));
    let mut body = OrgDefinition::successor_of(&base(), UNTIL.into());
    add_helper(&mut body);
    assert!(
        verify_successor(&base(), &agent_signed_body(body, None)).is_ok(),
        "the end itself is within"
    );
}

#[test]
fn a_delegation_with_no_end_signs_whenever_the_delegator_leaves_it_so() {
    let no_end = |body: &mut OrgDefinition| {
        body.root.agent_delegations[0] = scout_delegation().with_until(None);
        body.root.agent_delegations[1] = watch_delegation().with_until(None);
    };
    taken_root_version(no_end);
    let mut without_end = OrgDefinition::successor_of(&base(), AT.into());
    no_end(&mut without_end);
    let current = agency_proto::signed::Signed::sign(
        agency_proto::signed::Kind::Org,
        without_end,
        id("alice"),
        &root(),
    )
    .unwrap();
    let mut body = OrgDefinition::successor_of(&current, "2040-01-01T00:00:00Z".into());
    add_helper(&mut body);
    let answer = verdict(&current, &agent_signed_body(body, None));
    assert!(answer.is_ok(), "{answer:?}");
    let below_an_end = |b: &mut OrgDefinition| {
        b.root.agent_delegations[1] = watch_delegation().with_until(None);
    };
    assert!(refused_root_version(below_an_end).contains("wider"));
}

#[test]
fn a_version_that_arms_is_refused_where_it_is_taken() {
    let armed = signed_with(
        |b| {
            let one = b.person_in(person("dana"), Some(id("ops")));
            b.people.push(one);
        },
        None,
    );
    assert!(verify_successor(&base(), &armed)
        .unwrap_err()
        .contains("never does this"));
}

fn root_version(edit: impl FnOnce(&mut OrgDefinition)) -> SignedOrg {
    let mut body = OrgDefinition::successor_of(&base(), AT.into());
    edit(&mut body);
    agency_proto::signed::Signed::sign(agency_proto::signed::Kind::Org, body, id("alice"), &root())
        .unwrap()
}

fn refused_root_version(edit: impl FnOnce(&mut OrgDefinition)) -> String {
    verify_successor(&base(), &root_version(edit)).unwrap_err()
}

fn taken_root_version(edit: impl FnOnce(&mut OrgDefinition)) {
    if let Err(error) = verify_successor(&base(), &root_version(edit)) {
        panic!("the root's version is refused: {error}");
    }
}

#[test]
fn a_delegation_the_root_writes_keeps_to_its_rules() {
    use agency_proto::agent_unit_keys::AgentDelegation;
    let key = || AccountKey::from_seed([0x60; 32]).public();
    let delegate = |unit: &str, agent: &str| {
        AgentDelegation::new(id(unit), id(agent), key())
            .with_until(Some(UNTIL.into()))
            .with_reach(vec![], vec![id(agent)], vec![])
            .with_limits(1, 1, 0, 0)
    };
    let with =
        |one: AgentDelegation| move |b: &mut OrgDefinition| b.root.agent_delegations.push(one);
    assert!(refused_root_version(with(delegate("ops", "scout"))).contains("twice"));
    let keys = |b: &mut OrgDefinition| {
        b.root.agent_delegations[1] = watch_delegation();
        b.root.agent_delegations[0] =
            AgentDelegation::new(id("ops"), id("scout"), watch_key().public())
                .with_until(Some(UNTIL.into()))
                .with_reach(
                    vec![id("night")],
                    vec![id("scout"), id("watch")],
                    vec![id("vendor")],
                )
                .with_ceiling(100)
                .with_limits(5, 50, 2, 4);
    };
    assert!(refused_root_version(keys).contains("key"));
    let wider =
        |b: &mut OrgDefinition| b.root.agent_delegations[1] = watch_delegation().with_ceiling(101);
    assert!(refused_root_version(wider).contains("wider"));
    let longer = |b: &mut OrgDefinition| {
        b.root.agent_delegations[1] =
            AgentDelegation::new(id("night"), id("watch"), watch_key().public())
                .with_until(Some("2027-03-01T00:00:00Z".into()))
                .with_under(Some(id("ops")))
                .with_reach(vec![], vec![id("watch")], vec![])
    };
    assert!(refused_root_version(longer).contains("wider"));
    let never_ends = |b: &mut OrgDefinition| {
        b.root.agent_delegations[1] = watch_delegation().with_until(None);
    };
    assert!(
        refused_root_version(never_ends).contains("wider"),
        "no end under an end"
    );
    let reach_out = |b: &mut OrgDefinition| {
        b.root.agent_delegations[1] =
            watch_delegation().with_reach(vec![], vec![id("watch"), id("scout")], vec![])
    };
    assert!(refused_root_version(reach_out).contains("subtree"));
    let beyond_parent = |b: &mut OrgDefinition| {
        set_agents(b, |a| {
            a.push(Agent::new(id("extra"), "Extra", Some(id("night"))))
        });
        b.root.agent_delegations[1] =
            watch_delegation().with_reach(vec![], vec![id("watch"), id("extra")], vec![]);
    };
    assert!(refused_root_version(beyond_parent).contains("wider"));
    let not_under =
        |b: &mut OrgDefinition| b.root.agent_delegations[1] = watch_delegation().with_under(None);
    assert!(refused_root_version(not_under).contains("nearest"));
    let holder_outside = |b: &mut OrgDefinition| {
        b.root.agent_delegations[0] = scout_delegation().with_reach(vec![], vec![], vec![])
    };
    assert!(refused_root_version(holder_outside).contains("not in it"));
    let day_under_hour = |b: &mut OrgDefinition| {
        b.root.agent_delegations[0] = scout_delegation().with_limits(5, 4, 2, 4)
    };
    assert!(refused_root_version(day_under_hour).contains("limits"));
    let no_hour = |b: &mut OrgDefinition| {
        b.root.agent_delegations[0] = scout_delegation().with_limits(0, 50, 2, 4)
    };
    assert!(refused_root_version(no_hour).contains("limits"));
    let no_day = |b: &mut OrgDefinition| {
        b.root.agent_delegations[0] =
            scout_delegation().with_optional_limits(None, Some(0), None, None)
    };
    assert!(refused_root_version(no_day).contains("limits"));
    let when = |b: &mut OrgDefinition| b.root.agent_delegations[0].until = Some("soon".into());
    assert!(refused_root_version(when).contains("limits or the end"));
    let no_sequencer = |b: &mut OrgDefinition| b.root.sequencer = None;
    assert!(refused_root_version(no_sequencer).contains("sequencer"));
    let removed_holder =
        |b: &mut OrgDefinition| set_agents(b, |a| a.retain(|one| one.id != id("watch")));
    assert!(refused_root_version(removed_holder).contains("not in it"));
    let retired_and_current =
        |b: &mut OrgDefinition| *b = b.clone().with_retired_agents(vec![id("scout")]);
    assert!(refused_root_version(retired_and_current).contains("retired"));
    let retired_twice =
        |b: &mut OrgDefinition| *b = b.clone().with_retired_agents(vec![id("gone"), id("gone")]);
    assert!(refused_root_version(retired_twice).contains("retired"));
}

#[test]
fn a_delegation_that_nests_in_a_person_s_is_refused() {
    let person_inside = |b: &mut OrgDefinition| {
        b.root.delegations = vec![agency_proto::unit_keys::Delegation {
            unit: id("night"),
            account: id("alice"),
            public_key: AccountKey::from_seed([0x61; 32]).public(),
            units: 1,
            agents: 1,
        }];
    };
    assert!(refused_root_version(person_inside).contains("person"));
}

#[test]
fn the_end_of_a_delegation_above_ends_the_one_below() {
    let mut body = OrgDefinition::successor_of(&base(), "2027-01-31T12:00:01Z".into());
    set_agents(&mut body, |a| {
        a.push(agent_labelled("fresh", "Fresh", "night"))
    });
    let signed = agency_proto::signed::Signed::sign_agent_unit(
        body,
        id("night"),
        id("watch"),
        None,
        &watch_key(),
    )
    .unwrap();
    let marked = agency_proto::unit_keys::mark(signed, &agent_sequencer());
    assert!(verify_successor(&base(), &marked)
        .unwrap_err()
        .contains("ended"));
}

#[test]
fn a_version_of_a_delegation_handed_on_keeps_inside_its_own_reach() {
    let sign = |body: OrgDefinition| {
        agency_proto::unit_keys::mark(
            agency_proto::signed::Signed::sign_agent_unit(
                body,
                id("night"),
                id("watch"),
                None,
                &watch_key(),
            )
            .unwrap(),
            &agent_sequencer(),
        )
    };
    let mut inside = OrgDefinition::successor_of(&base(), AT.into());
    inside.units_mut().push(
        OrgUnit::new(id("late"), "Late")
            .with_parent(Some(id("night")))
            .with_added_by(Some(id("watch"))),
    );
    assert_eq!(
        verify_successor(&base(), &sign(inside)),
        Ok(Succession::AgentUnit { unit: id("night") })
    );
    let mut outside = OrgDefinition::successor_of(&base(), AT.into());
    outside.units_mut().push(
        OrgUnit::new(id("early"), "Early")
            .with_parent(Some(id("ops")))
            .with_added_by(Some(id("watch"))),
    );
    assert!(verify_successor(&base(), &sign(outside)).is_err());
}

#[test]
fn a_total_already_past_the_ceiling_may_be_lowered_and_never_raised() {
    let mut past = OrgDefinition::successor_of(&base(), AT.into());
    unit_mut(&mut past, "night").weekly_budget_usd = Some(150);
    let from_past = |night: u32| {
        let mut next = OrgDefinition::successor_of(&base(), AT.into());
        next.root = past.root.clone();
        *next.units_mut() = past.clone().units_mut().clone();
        unit_mut(&mut next, "night").weekly_budget_usd = Some(night);
        check_agent_change(&past, &next, &scout_delegation())
    };
    assert!(from_past(120).is_ok(), "lowered, still past the ceiling");
    assert!(from_past(150).is_ok(), "left as it was");
    assert!(from_past(151).unwrap_err().contains("ceiling"));
}

#[test]
fn an_id_the_definition_retired_is_never_added_back_by_the_agents_key() {
    let before = {
        let body = OrgDefinition::successor_of(&base(), AT.into());
        body.with_retired_agents(vec![id("old")])
    };
    let after = |raw: &str| {
        let mut next = OrgDefinition::successor_of(&base(), AT.into());
        next = next.with_retired_agents(vec![id("old")]);
        set_agents(&mut next, |agents| {
            agents.push(agent_labelled(raw, "Newcomer", "ops"));
        });
        next
    };
    let delegation = scout_delegation();
    assert!(check_agent_change(&before, &after("fresh"), &delegation).is_ok());
    let error = check_agent_change(&before, &after("old"), &delegation).unwrap_err();
    assert!(error.contains("retired"), "{error}");
}

#[test]
fn no_version_of_the_agents_key_is_taken_while_a_recovery_waits() {
    use agency_proto::org::PendingRoot;
    use agency_proto::signed::{Kind, Signed};
    let recovery = AccountKey::from_seed([0x62; 32]);
    let mut armed = OrgDefinition::successor_of(&base(), AT.into());
    armed.root.recovery = Some(recovery.public());
    let armed = Signed::sign(Kind::Org, armed, id("alice"), &root()).unwrap();
    let mut started = OrgDefinition::successor_of(&armed, AT.into());
    started.root.pending =
        Some(PendingRoot::new().with_sequencer(Some(AccountKey::from_seed([0x63; 32]).public())));
    let started = Signed::sign(Kind::Org, started, id("alice"), &recovery).unwrap();
    assert_eq!(
        verify_successor(&armed, &started),
        Ok(Succession::RecoveryStart)
    );
    let during = agent_signed(&started, None, add_helper);
    let error = verify_successor(&started, &during).unwrap_err();
    assert!(error.contains("recovery waits"), "{error}");
    let before = agent_signed(&armed, None, add_helper);
    assert!(
        verify_successor(&armed, &before).is_ok(),
        "the same version without a pending recovery"
    );
}

/// The delegations of `ops`, `night` and the units under it, handed on one from the other, `count` of them.
fn chain_of(count: usize) -> impl FnOnce(&mut OrgDefinition) {
    use agency_proto::agent_unit_keys::AgentDelegation;
    move |body| {
        let units = ["ops", "night", "n2", "n3", "n4"];
        let holders = ["scout", "watch", "a2", "a3", "a4"];
        for n in 2..units.len() {
            let unit = OrgUnit::new(id(units[n]), units[n]).with_parent(Some(id(units[n - 1])));
            body.units_mut().push(unit);
            set_agents(body, |all| {
                all.push(Agent::new(id(holders[n]), holders[n], Some(id(units[n]))));
            });
        }
        let ids = |names: &[&str]| names.iter().map(|one| id(one)).collect::<Vec<_>>();
        let mut delegations =
            vec![scout_delegation().with_reach(ids(&units[1..]), ids(&holders), ids(&["vendor"]))];
        for level in 1..count {
            let key = AccountKey::from_seed([0x70 + level as u8; 32]).public();
            let one = AgentDelegation::new(id(units[level]), id(holders[level]), key)
                .with_until(Some(UNTIL.into()))
                .with_under(Some(id(units[level - 1])))
                .with_reach(ids(&units[level + 1..]), ids(&holders[level..]), vec![])
                .with_ceiling(50)
                .with_limits(2, 20, 1, 2);
            delegations.push(one);
        }
        body.root.agent_delegations = delegations;
    }
}

#[test]
fn delegations_are_handed_on_four_deep_and_no_further() {
    use agency_proto::signed::{Kind, Signed};
    let taken = |count: usize| {
        let mut body = OrgDefinition::successor_of(&base(), AT.into());
        chain_of(count)(&mut body);
        let signed = Signed::sign(Kind::Org, body, id("alice"), &root()).unwrap();
        verify_successor(&base(), &signed)
    };
    assert_eq!(taken(4), Ok(Succession::Root));
    assert!(taken(5).unwrap_err().contains("too deep"));
}

#[test]
fn the_agents_key_takes_no_id_out_of_the_retired_ones() {
    let before =
        OrgDefinition::successor_of(&base(), AT.into()).with_retired_agents(vec![id("old")]);
    let kept = OrgDefinition::successor_of(&base(), AT.into()).with_retired_agents(vec![id("old")]);
    let emptied = OrgDefinition::successor_of(&base(), AT.into());
    let delegation = scout_delegation();
    assert!(check_agent_change(&before, &kept, &delegation).is_ok());
    let error = check_agent_change(&before, &emptied, &delegation).unwrap_err();
    assert!(error.contains("retires the ids"), "{error}");
}

#[test]
fn a_seat_is_relayed_by_members_of_the_unit_only() {
    let mut before = OrgDefinition::successor_of(&base(), AT.into());
    let dana = before.person_in(person("dana"), Some(id("ops")));
    before.people.push(dana);
    let seated = |relays: Vec<&str>, label: &str| {
        let mut next = before.clone();
        let seat = next.seat_in(Seat::new(id("chair"), label), Some(id("ops")));
        let mut seat = seat;
        seat.relays = relays.into_iter().map(id).collect();
        next.seats.push(seat);
        check_agent_change(&before, &next, &scout_delegation())
    };
    assert!(
        seated(vec!["dana"], "Chair").is_ok(),
        "a member of the unit relays"
    );
    let outside = seated(vec!["bob"], "Chair").unwrap_err();
    assert!(outside.contains("not a member of the unit"), "{outside}");
    let mixed = seated(vec!["dana", "bob"], "Chair").unwrap_err();
    assert!(mixed.contains("not a member of the unit"), "{mixed}");
    assert!(seated(vec![], "Chair").is_ok(), "a seat with no relay");
    assert!(
        seated(vec!["dana"], "Owner").is_err(),
        "the label rule holds for a relayed seat"
    );
}

#[test]
fn a_seat_that_keeps_its_label_and_relays_is_not_checked_again() {
    let mut before = OrgDefinition::successor_of(&base(), AT.into());
    let seat = before.seat_in(Seat::new(id("chair"), "Bob"), Some(id("ops")));
    let mut seat = seat;
    seat.relays = vec![id("bob")];
    before.seats.push(seat);
    let mut next = before.clone();
    next.seats
        .iter_mut()
        .find(|one| one.id == id("chair"))
        .unwrap()
        .ask_about = vec!["rotas".into()];
    let answer = check_agent_change(&before, &next, &scout_delegation());
    assert!(answer.is_ok(), "{answer:?}");
}

#[test]
fn an_external_party_renamed_by_the_agents_key_meets_the_label_rule() {
    let renamed = |label: &str| {
        outcome(&|b| {
            b.externals
                .iter_mut()
                .find(|one| one.id == id("vendor"))
                .unwrap()
                .label = label.into();
        })
    };
    assert_eq!(renamed("Vendors Ltd"), Outcome::Marked);
    assert_eq!(renamed("Owner"), Outcome::Refused);
    assert_eq!(renamed("Bоb"), Outcome::Refused);
}

#[test]
fn a_seat_goes_with_its_unit_and_both_are_counted() {
    let mut before = OrgDefinition::successor_of(&base(), AT.into());
    before.units_mut().push(
        OrgUnit::new(id("w"), "W")
            .with_parent(Some(id("ops")))
            .with_added_by(Some(id("scout"))),
    );
    let seat = before.seat_in(Seat::new(id("chair"), "Chair"), Some(id("w")));
    before.seats.push(seat);
    let mut after = before.clone();
    after.units_mut().retain(|one| one.id != id("w"));
    after.seats.retain(|one| one.id != id("chair"));
    let counted = check_agent_change(&before, &after, &scout_delegation())
        .unwrap()
        .removals;
    assert_eq!(counted, 2, "the unit and its seat");
}

#[test]
fn an_external_party_is_relayed_by_members_of_the_unit_only() {
    let relayed = |relays: Vec<&str>| {
        outcome(&|b| {
            b.externals.push(External {
                id: id("counsel"),
                label: "Counsel".into(),
                ask_about: vec![],
                relays: relays.iter().map(|one| id(one)).collect(),
                added_by: Some(id("scout")),
            });
        })
    };
    assert_eq!(relayed(vec!["erin"]), Outcome::Marked);
    assert_eq!(relayed(vec!["bob"]), Outcome::Refused, "outside the unit");
    assert_eq!(relayed(vec!["erin", "bob"]), Outcome::Refused);
}

#[test]
fn an_owner_handed_external_keeps_its_relays_and_the_key_moves_them_into_the_unit_only() {
    let relays_of_vendor = |relays: Vec<&str>| {
        outcome(&|b| {
            b.externals
                .iter_mut()
                .find(|one| one.id == id("vendor"))
                .unwrap()
                .relays = relays.iter().map(|one| id(one)).collect();
        })
    };
    assert_eq!(relays_of_vendor(vec!["bob"]), Outcome::Marked, "as it was");
    assert_eq!(
        relays_of_vendor(vec!["cara"]),
        Outcome::Refused,
        "to another member outside the unit"
    );
    assert_eq!(relays_of_vendor(vec!["bob", "cara"]), Outcome::Refused);
    assert_eq!(
        relays_of_vendor(vec!["erin"]),
        Outcome::Marked,
        "into the unit"
    );
}

#[test]
fn a_unit_the_key_adds_or_renames_meets_the_label_rule() {
    let with_label = |label: &str| {
        outcome(&|b| {
            b.units_mut().push(
                OrgUnit::new(id("desk"), label)
                    .with_parent(Some(id("ops")))
                    .with_added_by(Some(id("scout"))),
            );
        })
    };
    assert_eq!(with_label("Desk"), Outcome::Marked);
    assert_eq!(with_label("Owner"), Outcome::Refused);
    assert_eq!(with_label("Bоb"), Outcome::Refused);
    assert_eq!(with_label("Sec urity"), Outcome::Refused);
    assert_eq!(with_label("- . -"), Outcome::Refused);
    let renamed = |label: &str| outcome(&|b| unit_mut(b, "night").label = label.into());
    assert_eq!(renamed("Nights"), Outcome::Marked);
    assert_eq!(renamed("Owner"), Outcome::Refused);
}

#[test]
fn a_unit_the_key_adds_names_the_key_s_agent_as_who_added_it() {
    let added_by = |holder: Option<&str>| {
        outcome(&|b| {
            b.units_mut().push(
                OrgUnit::new(id("desk"), "Desk")
                    .with_parent(Some(id("ops")))
                    .with_added_by(holder.map(id)),
            );
        })
    };
    assert_eq!(added_by(Some("scout")), Outcome::Marked);
    assert_eq!(
        added_by(Some("watch")),
        Outcome::Refused,
        "in another holder's name"
    );
    assert_eq!(added_by(None), Outcome::Refused, "in nobody's name");
}

#[test]
fn the_units_in_a_reach_are_units_below_the_delegated_one() {
    let reach_of = |units: Vec<&'static str>| {
        move |b: &mut OrgDefinition| {
            b.root.agent_delegations[0] = scout_delegation().with_reach(
                units.iter().map(|one| id(one)).collect(),
                vec![id("scout"), id("watch")],
                vec![id("vendor")],
            );
        }
    };
    assert!(
        refused_root_version(reach_of(vec!["night", "dev"])).contains("subtree"),
        "a unit outside it"
    );
    assert!(
        refused_root_version(reach_of(vec!["night", "ops"])).contains("subtree"),
        "the unit itself"
    );
    assert!(
        refused_root_version(reach_of(vec!["night", "ghost"])).contains("subtree"),
        "a unit that is not there"
    );
    assert!(
        refused_root_version(reach_of(vec!["night", "night"])).contains("subtree"),
        "twice"
    );
}

#[test]
fn the_holder_of_a_delegation_is_an_agent_in_its_unit() {
    use agency_proto::agent_unit_keys::AgentDelegation;
    let held_by = |holder: &'static str| {
        move |b: &mut OrgDefinition| {
            let key = AccountKey::from_seed([0x80; 32]).public();
            b.root.agent_delegations = vec![AgentDelegation::new(id("ops"), id(holder), key)
                .with_until(Some(UNTIL.into()))
                .with_reach(vec![], vec![id("scout"), id(holder)], vec![])
                .with_limits(1, 1, 0, 0)];
        }
    };
    assert!(
        refused_root_version(held_by("lead")).contains("delegated to an agent that is not in it"),
        "an agent of another unit"
    );
    assert!(
        refused_root_version(held_by("ghost")).contains("delegated to an agent that is not in it"),
        "no agent at all"
    );
}

#[test]
fn what_another_delegations_holder_added_is_not_in_this_reach() {
    use agency_proto::agent_unit_keys::AgentDelegation;
    let mut before = OrgDefinition::successor_of(&base(), AT.into());
    let elsewhere = AgentDelegation::new(
        id("dev"),
        id("lead"),
        AccountKey::from_seed([0x81; 32]).public(),
    )
    .with_until(Some(UNTIL.into()))
    .with_reach(vec![], vec![id("lead")], vec![])
    .with_limits(1, 1, 0, 0);
    before.root.agent_delegations.push(elsewhere);
    before.externals.push(External {
        id: id("lex"),
        label: "Lex".into(),
        ask_about: vec![],
        relays: vec![id("bob")],
        added_by: Some(id("lead")),
    });
    let mut after = before.clone();
    after
        .externals
        .iter_mut()
        .find(|one| one.id == id("lex"))
        .unwrap()
        .label = "Lex Ltd".into();
    let answer = check_agent_change(&before, &after, &scout_delegation());
    assert!(
        answer.is_err(),
        "scout changed what lead's key added: {answer:?}"
    );
}

#[test]
fn a_device_under_the_same_id_with_another_key_is_a_new_device() {
    use agency_proto::org::Device;
    use agency_proto::Timestamp;
    let device = |seed: u8| {
        Device::new(
            id("laptop"),
            "Laptop".into(),
            AccountKey::from_seed([seed; 32]).public(),
            Timestamp::parse("2026-12-03T12:00:00Z").unwrap(),
        )
    };
    let with_device = |seed: u8| {
        let mut body = OrgDefinition::successor_of(&base(), AT.into());
        person_mut(&mut body, "erin").devices = vec![device(seed)];
        body
    };
    let (before, same, swapped) = (with_device(0x90), with_device(0x90), with_device(0x91));
    let delegation = scout_delegation();
    assert!(check_agent_change(&before, &same, &delegation)
        .unwrap()
        .arming
        .is_empty());
    assert_eq!(
        check_agent_change(&before, &swapped, &delegation)
            .unwrap()
            .arming,
        vec![Arming::DeviceAdded(id("erin"))]
    );
}

#[test]
fn the_limits_and_sizes_a_delegation_may_have_are_taken_up_to_their_ends() {
    // A limit on counts has no end: none is required and none is bounded (the owner, 12/11; agency#4216).
    taken_root_version(|b| {
        b.root.agent_delegations[0] = scout_delegation().with_limits(31, 201, 51, 101)
    });
    taken_root_version(|b| {
        b.root.agent_delegations[0] =
            scout_delegation().with_limits(u32::MAX, u32::MAX, u32::MAX, u32::MAX)
    });
    taken_root_version(|b| {
        b.root.agent_delegations[0] =
            scout_delegation().with_optional_limits(None, None, None, None)
    });
    let retired = |count: usize| {
        move |b: &mut OrgDefinition| {
            let ids = (0..count).map(|n| id(&format!("r{n}"))).collect();
            *b = b.clone().with_retired_agents(ids);
        }
    };
    taken_root_version(retired(500));
    assert!(refused_root_version(retired(501)).contains("retired"));
    let reaching = |externals: usize| {
        move |b: &mut OrgDefinition| {
            add_externals(b, externals);
            let named = (0..externals).map(|n| id(&format!("e{n}")));
            b.root.agent_delegations[0] = scout_delegation().with_reach(
                vec![id("night")],
                vec![id("scout"), id("watch")],
                std::iter::once(id("vendor")).chain(named).collect(),
            );
        }
    };
    taken_root_version(reaching(196));
    assert!(refused_root_version(reaching(197)).contains("too much"));
}

#[test]
fn a_reach_names_only_what_is_there() {
    let reach_externals = |externals: Vec<&'static str>| {
        move |b: &mut OrgDefinition| {
            b.root.agent_delegations[0] = scout_delegation().with_reach(
                vec![id("night")],
                vec![id("scout"), id("watch")],
                externals.iter().map(|one| id(one)).collect(),
            );
        }
    };
    assert!(refused_root_version(reach_externals(vec!["vendor", "ghost"])).contains("subtree"));
    let unit_that_is_not_there = |b: &mut OrgDefinition| {
        set_agents(b, |agents| {
            agents.push(Agent::new(id("phantom"), "Phantom", Some(id("nowhere"))))
        });
        b.root.agent_delegations.push(
            agency_proto::agent_unit_keys::AgentDelegation::new(
                id("nowhere"),
                id("phantom"),
                AccountKey::from_seed([0x82; 32]).public(),
            )
            .with_until(Some(UNTIL.into()))
            .with_reach(vec![], vec![id("phantom")], vec![])
            .with_limits(1, 1, 0, 0),
        );
    };
    let error = refused_root_version(unit_that_is_not_there);
    assert!(error.contains("unit the org does not have"), "{error}");
}

#[test]
fn a_key_changes_what_the_agents_below_it_added_and_not_what_a_holder_beside_it_did() {
    let with_lex = |added_by: &str| {
        let mut body = OrgDefinition::successor_of(&base(), AT.into());
        body.externals.push(External {
            id: id("lex"),
            label: "Lex".into(),
            ask_about: vec![],
            relays: vec![id("erin")],
            added_by: Some(id(added_by)),
        });
        body
    };
    let renamed = |mut body: OrgDefinition| {
        body.externals
            .iter_mut()
            .find(|one| one.id == id("lex"))
            .unwrap()
            .label = "Lex Ltd".into();
        body
    };
    let delegation = scout_delegation();
    let below = with_lex("watch");
    assert!(check_agent_change(&below, &renamed(below.clone()), &delegation).is_ok());
}

#[test]
fn a_delegation_whose_holder_is_not_an_agent_of_the_org_takes_no_version() {
    use agency_proto::agent_unit_keys::AgentDelegation;
    let ghost = AgentDelegation::new(
        id("ops"),
        id("ghost"),
        AccountKey::from_seed([0x83; 32]).public(),
    )
    .with_until(Some(UNTIL.into()))
    .with_reach(vec![], vec![id("ghost")], vec![])
    .with_limits(1, 1, 0, 0);
    let body = OrgDefinition::successor_of(&base(), AT.into());
    let error = check_agent_change(&body, &body.clone(), &ghost).unwrap_err();
    assert!(error.contains("holder"), "{error}");
}

#[test]
fn an_agent_in_the_reach_that_is_renamed_meets_the_label_rule() {
    let renamed = |label: &'static str| {
        let mut after = OrgDefinition::successor_of(&base(), AT.into());
        set_agents(&mut after, |agents| {
            let one = agents.iter_mut().find(|one| one.id == id("watch")).unwrap();
            one.label = label.into();
        });
        check_agent_change(&base().body, &after, &scout_delegation())
    };
    let accepted = renamed("Night watch");
    assert!(accepted.is_ok(), "{accepted:?}");
    assert!(renamed("Owner").is_err(), "a reserved word");
    assert!(renamed("Erin").is_err(), "the label of a person");
}

#[test]
fn every_device_a_member_loses_is_counted_as_a_removal() {
    use agency_proto::org::Device;
    use agency_proto::Timestamp;
    let device = |raw: &str, seed: u8| {
        Device::new(
            id(raw),
            raw.into(),
            AccountKey::from_seed([seed; 32]).public(),
            Timestamp::parse("2026-12-03T12:00:00Z").unwrap(),
        )
    };
    let with_devices = |kept: Vec<Device>| {
        let mut body = OrgDefinition::successor_of(&base(), AT.into());
        person_mut(&mut body, "erin").devices = kept;
        body
    };
    let both = with_devices(vec![
        device("laptop", 0x90),
        device("phone", 0x91),
        device("tablet", 0x92),
    ]);
    let one = with_devices(vec![device("laptop", 0x90)]);
    let delegation = scout_delegation();
    assert_eq!(
        check_agent_change(&both, &both, &delegation)
            .unwrap()
            .removals,
        0
    );
    assert_eq!(
        check_agent_change(&both, &one, &delegation)
            .unwrap()
            .removals,
        2
    );
}

#[test]
fn a_note_is_printable_one_line_and_within_its_length() {
    assert!(note_ok("move the night shift"));
    assert!(!note_ok(""), "not empty");
    assert!(note_ok(&"n".repeat(200)));
    assert!(!note_ok(&"n".repeat(201)), "at most 200 characters");
    assert!(
        !note_ok("two\nlines"),
        "a control character that prints nothing"
    );
    assert!(!note_ok("a\u{200b}b"), "a character that is hidden");
}

#[test]
fn a_reach_names_each_external_party_once() {
    let twice = |b: &mut OrgDefinition| {
        b.root.agent_delegations[0] = scout_delegation().with_reach(
            vec![id("night")],
            vec![id("scout"), id("watch")],
            vec![id("vendor"), id("vendor")],
        );
    };
    assert!(refused_root_version(twice).contains("twice"));
}

#[test]
fn an_agents_unit_is_never_inside_or_around_a_persons_delegation() {
    use agency_proto::unit_keys::Delegation;
    let person = |unit: &str| Delegation {
        unit: id(unit),
        account: id("alice"),
        public_key: AccountKey::from_seed([0x61; 32]).public(),
        units: 1,
        agents: 1,
    };
    let below = |b: &mut OrgDefinition| b.root.delegations = vec![person("night")];
    assert!(
        refused_root_version(below).contains("person"),
        "the person's unit is below the agent's"
    );
    let above = |b: &mut OrgDefinition| {
        b.root.agent_delegations = vec![watch_delegation().with_under(None)];
        b.root.delegations = vec![person("ops")];
    };
    assert!(
        refused_root_version(above).contains("person"),
        "the person's unit is above the agent's"
    );
}

/// The end of every delegation the key hangs from counts, not only its own: `verdict` follows `under` itself, and is
/// not left to `validate`, which keeps a lower end from outliving the one above (a version the root signed is checked
/// by that; this is a hand-built version that is not).
#[test]
fn the_verdict_follows_the_delegations_above_for_their_ends() {
    let mut current = base();
    let lower_without_an_end = watch_delegation().with_until(None);
    current.body.root.agent_delegations = vec![scout_delegation(), lower_without_an_end];
    let signed = |at: &str| {
        let body = OrgDefinition::successor_of(&current, at.into());
        agency_proto::signed::Signed::sign_agent_unit(
            body,
            id("night"),
            id("watch"),
            None,
            &watch_key(),
        )
        .unwrap()
    };
    assert!(
        verdict(&current, &signed(UNTIL)).is_ok(),
        "on the last second of the upper end"
    );
    let error = verdict(&current, &signed("2027-01-31T12:00:01Z")).unwrap_err();
    assert!(
        error.contains("unit ops") && error.contains("ended"),
        "the end of the delegation above ends this one: {error}"
    );
}

/// The words are what the owner reads in the held notice and what a refusal names: each arming says what it did, to whom.
#[test]
fn each_arming_says_what_it_did_and_to_whom() {
    assert_eq!(
        Arming::PersonAdded(id("dana")).to_string(),
        "adds the member dana"
    );
    assert_eq!(
        Arming::DeviceAdded(id("dana")).to_string(),
        "adds a device to dana"
    );
    assert_eq!(
        Arming::DelegationSet(id("night")).to_string(),
        "sets the delegation of unit night"
    );
}

#[test]
fn a_verdict_is_marked_at_once_only_when_it_arms_nothing() {
    assert!(Verdict::default().is_marked());
    let removing = Verdict {
        arming: vec![],
        removals: 3,
    };
    assert!(
        removing.is_marked(),
        "removals are held by the limits, not here"
    );
    let arming = Verdict {
        arming: vec![Arming::DeviceAdded(id("dana"))],
        removals: 0,
    };
    assert!(!arming.is_marked());
}

#[test]
fn an_external_party_names_who_added_it_and_a_copy_keeps_the_rest() {
    let external = External {
        id: id("courier"),
        label: "Courier".into(),
        ask_about: vec!["deliveries".into()],
        relays: vec![id("bob")],
        added_by: None,
    };
    assert_eq!(external.added_by(), None);
    let added = external.clone().with_added_by(Some(id("scout")));
    assert_eq!(added.added_by(), Some(&id("scout")));
    assert_eq!(
        External {
            added_by: None,
            ..added
        },
        external
    );
}

/// What `check_agent_change` makes of `edit` on `base` with the owner placed in `ops`, the unit the delegation is of,
/// and with what `prepare` adds.
fn with_the_owner_in_reach(
    prepare: impl Fn(&mut OrgDefinition),
    edit: impl Fn(&mut OrgDefinition),
) -> Result<Verdict, String> {
    let mut before = base().body.clone();
    let owner = person_mut(&mut before, "owner").clone();
    let placed = before.person_in(owner, Some(id("ops")));
    *person_mut(&mut before, "owner") = placed;
    prepare(&mut before);
    let mut after = before.clone();
    edit(&mut after);
    check_agent_change(&before, &after, &scout_delegation())
}

#[test]
fn the_owner_is_not_changed_or_taken_out_by_the_key_of_the_unit_the_owner_is_placed_in() {
    let nothing = |_: &mut OrgDefinition| {};
    assert!(with_the_owner_in_reach(nothing, nothing).is_ok());
    let renamed = |b: &mut OrgDefinition| person_mut(b, "owner").label = "Not the owner".into();
    let error = with_the_owner_in_reach(nothing, renamed).unwrap_err();
    assert!(error.contains("only what is in its reach"), "{error}");
    let removed = |b: &mut OrgDefinition| b.people.retain(|one| one.id != id("owner"));
    assert!(with_the_owner_in_reach(nothing, removed).is_err());
}

#[test]
fn where_the_owner_is_named_is_as_it_was() {
    let nothing = |_: &mut OrgDefinition| {};
    let says_where = |result: Result<Verdict, String>, what: &str| {
        let error = result.unwrap_err();
        assert!(
            error.contains("where the owner is named"),
            "{what}: {error}"
        );
    };
    let head_of_night = |b: &mut OrgDefinition| unit_mut(b, "night").head = Some(id("owner"));
    assert!(with_the_owner_in_reach(head_of_night, nothing).is_ok());
    says_where(
        with_the_owner_in_reach(head_of_night, |b| {
            unit_mut(b, "night").head = Some(id("erin"))
        }),
        "head to another",
    );
    says_where(
        with_the_owner_in_reach(head_of_night, |b| unit_mut(b, "night").head = None),
        "head taken off",
    );
    let relayed_seat = |b: &mut OrgDefinition| {
        let mut seat = b.seat_in(Seat::new(id("chair"), "Chair"), Some(id("ops")));
        seat.relays = vec![id("owner")];
        b.seats.push(seat);
    };
    assert!(with_the_owner_in_reach(relayed_seat, nothing).is_ok());
    says_where(
        with_the_owner_in_reach(relayed_seat, |b| {
            let chair = b.seats.iter_mut().find(|one| one.id == id("chair"));
            chair.unwrap().relays = vec![id("erin")];
        }),
        "seat relay",
    );
    let relayed_external = |b: &mut OrgDefinition| b.externals[0].relays = vec![id("owner")];
    assert!(with_the_owner_in_reach(relayed_external, nothing).is_ok());
    says_where(
        with_the_owner_in_reach(relayed_external, |b| {
            b.externals[0].relays = vec![id("erin")]
        }),
        "external relay",
    );
}

/// What `check_agent_change` makes of `edit` on `base` with what `prepare` adds to it first.
fn on_prepared(
    prepare: impl Fn(&mut OrgDefinition),
    edit: impl Fn(&mut OrgDefinition),
) -> Result<Verdict, String> {
    let mut before = base().body.clone();
    prepare(&mut before);
    let mut after = before.clone();
    edit(&mut after);
    check_agent_change(&before, &after, &scout_delegation())
}

/// An agent `helper` in `ops` that `scout`'s key added.
fn helper_added_by_scout(body: &mut OrgDefinition) {
    set_agents(body, |agents| {
        agents.push(
            Agent::new(id("helper"), "Helper", Some(id("ops"))).with_added_by(Some(id("scout"))),
        )
    });
}

/// `agent` of `body`, added by `added_by` instead.
fn added_by(body: &mut OrgDefinition, agent: &str, added_by: Option<&str>) {
    set_agents(body, |agents| {
        *agents = agents
            .iter()
            .map(|one| match one.id == id(agent) {
                true => one.clone().with_added_by(added_by.map(id)),
                false => one.clone(),
            })
            .collect();
    });
}

#[test]
fn who_added_an_agent_is_never_changed_by_the_key() {
    let nothing = |_: &mut OrgDefinition| {};
    let changed = |result: Result<Verdict, String>, what: &str| {
        let error = result.unwrap_err();
        assert!(error.contains("changes who added it"), "{what}: {error}");
    };
    assert!(on_prepared(helper_added_by_scout, nothing).is_ok());
    changed(
        on_prepared(helper_added_by_scout, |b| {
            added_by(b, "helper", Some("watch"))
        }),
        "handed to the holder below",
    );
    changed(
        on_prepared(nothing, |b| added_by(b, "watch", Some("scout"))),
        "put on an agent the root added",
    );
}

#[test]
fn an_agent_the_key_removes_counts_as_a_removal_and_its_id_is_retired() {
    let removed = |b: &mut OrgDefinition| {
        set_agents(b, |agents| agents.retain(|one| one.id != id("helper")));
        *b = b.clone().with_retired_agents(vec![id("helper")]);
    };
    let verdict = on_prepared(helper_added_by_scout, removed).unwrap();
    assert_eq!(verdict.removals, 1);
    assert!(verdict.arming.is_empty());
}

#[test]
fn each_member_the_key_takes_out_of_its_unit_counts_as_a_removal() {
    let with_finn = |b: &mut OrgDefinition| {
        let finn = Person::new(
            id("finn"),
            "Finn",
            id("finn"),
            AccountKey::from_seed([0x48; 32]).public(),
        );
        let placed = b.person_in(finn, Some(id("ops")));
        b.people.push(placed);
    };
    let gone = |names: &'static [&'static str]| {
        move |b: &mut OrgDefinition| b.people.retain(|one| !names.contains(&one.id.as_str()))
    };
    let removals =
        |names: &'static [&'static str]| on_prepared(with_finn, gone(names)).unwrap().removals;
    assert_eq!(removals(&[]), 0);
    assert_eq!(removals(&["erin"]), 1);
    assert_eq!(removals(&["erin", "finn"]), 2);
}

#[test]
fn a_delegation_is_handed_on_from_the_nearest_one_above_it_and_from_none_other() {
    let handed_on_from = |under: Option<&str>| {
        refused_root_version(move |b| {
            set_watch(b, watch_delegation().with_under(under.map(id)));
        })
    };
    for (under, what) in [
        (Some("dev"), "a unit that has no delegation"),
        (Some("night"), "its own unit"),
        (None, "none, though one is above it"),
    ] {
        let error = handed_on_from(under);
        assert!(
            error.contains("not the nearest above it"),
            "{what}: {error}"
        );
    }
}

#[test]
fn the_retired_agent_ids_are_read_back_as_they_were_set() {
    let none = OrgDefinition::successor_of(&base(), AT.into());
    assert!(none.retired_agents().is_empty());
    let retired = none.with_retired_agents(vec![id("old"), id("older")]);
    assert_eq!(retired.retired_agents(), [id("old"), id("older")]);
}

/// Taking back is exact: after any version the check accepts, or two of them, `taken_back` to the version before gives
/// that version's definition again, and what the root changed outside the reach in between stays.
#[test]
fn a_take_back_returns_the_reach_to_the_earlier_version_and_leaves_the_rest() {
    let entries = catalogue();
    let delegation = scout_delegation();
    let mut taken = 0;
    for (first_name, _, first) in &entries {
        for (second_name, _, second) in std::iter::once(&(
            "",
            Outcome::Marked,
            Box::new(|_: &mut OrgDefinition| {}) as Edit,
        ))
        .chain(entries.iter())
        {
            let mut body = OrgDefinition::successor_of(&base(), AT.into());
            first(&mut body);
            second(&mut body);
            let what = format!("{first_name} + {second_name}");
            match check_agent_change(&base().body, &body, &delegation) {
                Ok(found) if found.arming.is_empty() => {}
                _ => continue,
            }
            let mut expected = base().body.clone();
            expected.version = body.version;
            expected.prev = body.prev.clone();
            expected.at = body.at.clone();
            assert_eq!(
                taken_back(body.clone(), &base().body, &[], &delegation),
                expected,
                "{what}"
            );
            let mut meanwhile = body.clone();
            meanwhile.label = "Renamed by the root".into();
            expected.label = "Renamed by the root".into();
            assert_eq!(
                taken_back(meanwhile, &base().body, &[], &delegation),
                expected,
                "{what}, with a change of the root's in between"
            );
            taken += 1;
        }
    }
    assert!(taken > 20, "the property is not vacuous: {taken} versions");
}

/// A take-back that brings an agent back no longer lists it as retired, and leaves every other retired id as it was.
#[test]
fn a_take_back_unretires_the_agents_it_restores_and_no_others() {
    let delegation = scout_delegation();
    let mut earlier = base().body.clone();
    add_helper(&mut earlier);
    let mut current = OrgDefinition::successor_of(&base(), AT.into());
    current = current.with_retired_agents(vec![id("helper"), id("old")]);
    let restored = taken_back(current, &earlier, &[], &delegation);
    assert!(
        restored.agents().iter().any(|one| one.id == id("helper")),
        "the agent is back"
    );
    assert_eq!(
        restored.retired_agents(),
        [id("old")],
        "only the id of the agent that is back is not retired"
    );
}

/// A take-back leaves alone the people a delegation never changes: the owner, wherever they are placed, and a member
/// outside the reach, whatever the root changed about them since.
#[test]
fn a_take_back_leaves_the_owner_and_the_members_outside_the_reach_as_they_are() {
    let delegation = scout_delegation();
    let place = |body: &mut OrgDefinition, name: &str, unit: &str| {
        let before = person_mut(body, name).clone();
        let moved = body.person_in(before, Some(id(unit)));
        *person_mut(body, name) = moved;
    };
    let mut earlier = base().body.clone();
    place(&mut earlier, "owner", "ops");
    person_mut(&mut earlier, "bob").label = "Bob".into();
    let mut current = OrgDefinition::successor_of(&base(), AT.into());
    add_helper(&mut current);
    place(&mut current, "owner", "dev");
    person_mut(&mut current, "bob").label = "Robert".into();
    let restored = taken_back(current, &earlier, &[], &delegation);
    let find = |name: &str| {
        restored
            .people
            .iter()
            .find(|one| one.id == id(name))
            .unwrap()
    };
    assert_eq!(
        restored.unit_of(find("owner")),
        Some(id("dev")),
        "the owner is never moved"
    );
    let owners = restored.people.iter().filter(|one| one.id == id("owner"));
    assert_eq!(owners.count(), 1, "and never twice");
    assert_eq!(
        find("bob").label,
        "Robert",
        "a member outside the reach is as the root left them"
    );
    assert!(
        restored.agents().iter().all(|one| one.id != id("helper")),
        "and what the holder added is gone"
    );
}
