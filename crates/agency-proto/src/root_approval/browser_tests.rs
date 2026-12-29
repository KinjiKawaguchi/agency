//! What a browser may approve of an org's units, teams, agents and seats: one test for each row of the two tables of
//! docs/browser-approval.md and for each of its seven exceptions.
use super::*;
use crate::agent_unit_keys::AgentDelegation;
use crate::org::{Custody, Person, Root};
use crate::org_nodes::{NodeProof, NodeProofMode, OrgNode};
use crate::org_units::{lift, Agent, OrgUnit};
use crate::seat::{External, Seat};
use crate::AccountKey;
use std::collections::BTreeMap;

const AT: &str = "2026-12-16T12:00:00Z";
pub(super) const ONE: &str = "https://one.example";
pub(super) const TWO: &str = "https://two.example";

pub(super) fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

pub(super) fn key(seed: u8) -> PublicKey {
    AccountKey::from_seed([seed; 32]).public()
}

fn parties(named: &[(&str, &str)]) -> Option<(Id, BTreeMap<Id, Id>)> {
    let named = named.iter().map(|(name, one)| (id(name), id(one)));
    Some((id("alice"), named.collect()))
}

/// acme: the group `product` holds the teams `app` (node one) and `web` (node two); `lab` is a group beside it. app-lead is
/// in app, web-lead in web, and helper in no unit; `designer` is a seat in product and `counsel` an external party.
pub(super) fn acme() -> OrgDefinition {
    let person = |name: &str, seed| Person::new(id(name), name, id(name), key(seed));
    let mut flat = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), key(1)),
        AT.into(),
    );
    flat.people = vec![person("alice", 5), person("bob", 6)];
    let mut body = lift(&flat).unwrap();
    body.units = vec![
        OrgUnit::new(id("product"), "Product"),
        OrgUnit::new(id("lab"), "Lab"),
        OrgUnit::new(id("app"), "App")
            .with_parent(Some(id("product")))
            .with_team(ONE)
            .with_parties(parties(&[("lead", "app-lead"), ("boss", "alice")])),
        OrgUnit::new(id("web"), "Web")
            .with_parent(Some(id("product")))
            .with_team(TWO),
    ];
    body.agents = vec![
        Agent::new(id("app-lead"), "App lead", Some(id("app"))),
        Agent::new(id("web-lead"), "Web lead", Some(id("web"))),
        Agent::new(id("helper"), "Helper", None),
    ];
    body.seats = vec![Seat::new(id("designer"), "Designer").placed(Some(id("product")), true)];
    body.externals = vec![external(id("counsel"), "Counsel")];
    body
}

fn external(named: Id, label: &str) -> External {
    External {
        id: named,
        label: label.into(),
        ask_about: vec![],
        relays: vec![id("alice")],
        added_by: None,
    }
}

pub(super) fn proof() -> NodeProof {
    NodeProof::new(NodeProofMode::Require, vec![key(20)])
}

fn unit<'a>(body: &'a mut OrgDefinition, name: &str) -> &'a mut OrgUnit {
    body.units
        .iter_mut()
        .find(|one| one.id == id(name))
        .unwrap()
}

fn agent<'a>(body: &'a mut OrgDefinition, name: &str) -> &'a mut Agent {
    body.agents
        .iter_mut()
        .find(|one| one.id == id(name))
        .unwrap()
}

fn change_unit(body: &mut OrgDefinition, name: &str, change: impl FnOnce(OrgUnit) -> OrgUnit) {
    let one = unit(body, name);
    *one = change(one.clone());
}

/// The custody that `edit` of `newest` needs, in an org whose only version is `newest`.
fn needed_from(newest: &OrgDefinition, edit: impl FnOnce(&mut OrgDefinition)) -> Custody {
    needed_with(newest, &OrgPast::of([newest]), edit)
}

fn needed_with(
    newest: &OrgDefinition,
    past: &OrgPast,
    edit: impl FnOnce(&mut OrgDefinition),
) -> Custody {
    let mut draft = newest.clone();
    edit(&mut draft);
    approval_custody_needed(newest, &draft, past).unwrap()
}

type Edit = fn(&mut OrgDefinition);

fn all_need(custody: Custody, newest: &OrgDefinition, cases: &[(&str, Edit)]) {
    for (what, edit) in cases {
        assert_eq!(needed_from(newest, edit), custody, "{what}");
    }
}

#[test]
fn a_browser_changes_the_units_teams_and_agents_the_org_has() {
    let cases: &[(&str, Edit)] = &[
        ("a unit renamed", |body| {
            unit(body, "lab").label = "Labs".into()
        }),
        ("a unit moved", |body| {
            unit(body, "web").parent = Some(id("lab"))
        }),
        ("a unit's head", |body| {
            unit(body, "app").head = Some(id("app-lead"))
        }),
        ("a unit removed", |body| {
            body.units.retain(|one| one.id != id("lab"))
        }),
        ("a team removed", |body| {
            body.units.retain(|one| one.id != id("web"));
            body.agents.retain(|one| one.id != id("web-lead"));
        }),
        ("a team taken off its unit", |body| {
            unit(body, "web").team = None
        }),
        ("a team on another node of the org", |body| {
            unit(body, "web").team.as_mut().unwrap().node = ONE.into()
        }),
        ("a participant that is an agent", |body| {
            change_unit(body, "app", |one| {
                one.with_parties(parties(&[("boss", "alice"), ("aide", "helper")]))
            })
        }),
        ("an agent renamed", |body| {
            agent(body, "helper").label = "Aide".into()
        }),
        ("an agent moved", |body| {
            agent(body, "helper").unit = Some(id("lab"))
        }),
        ("an agent's job", |body| {
            agent(body, "helper").job = Some("Tests".into())
        }),
        ("an agent removed", |body| {
            body.agents.retain(|one| one.id != id("helper"))
        }),
        ("a seat renamed", |body| {
            body.seats[0].label = "Drafter".into()
        }),
    ];
    all_need(Custody::Browser, &acme(), cases);
}

#[test]
fn a_browser_adds_plain_entries_under_new_ids() {
    let cases: &[(&str, Edit)] = &[
        ("a unit", |body| {
            let added = OrgUnit::new(id("ops"), "Ops")
                .with_parent(Some(id("product")))
                .with_head(Some(id("bob")));
            body.units.insert(0, added);
        }),
        ("a team with its owner and participants", |body| {
            body.units.push(
                OrgUnit::new(id("ops"), "Ops")
                    .with_team(ONE)
                    .with_parties(parties(&[("lead", "bob")])),
            )
        }),
        ("a team in a unit that never ran one", |body| {
            change_unit(body, "lab", |one| one.with_team(TWO))
        }),
        ("an agent", |body| {
            let added = Agent::new(id("scout"), "Scout", Some(id("lab")));
            body.agents.push(added.with_job(Some("Search".into())));
        }),
        ("a seat", |body| {
            body.seats
                .push(Seat::new(id("tester"), "Tester").placed(Some(id("lab")), true))
        }),
    ];
    all_need(Custody::Browser, &acme(), cases);
}

#[test]
fn what_an_added_entry_has_beside_its_row_needs_the_hardware() {
    let cases: &[(&str, Edit)] = &[
        ("a unit with a budget", |body| {
            body.units
                .push(OrgUnit::new(id("ops"), "Ops").with_weekly_budget_usd(Some(5)))
        }),
        ("a unit said to be added by a holder", |body| {
            body.units
                .push(OrgUnit::new(id("ops"), "Ops").with_added_by(Some(id("helper"))))
        }),
        ("a team with practices", |body| {
            body.units.push(
                OrgUnit::new(id("ops"), "Ops")
                    .with_team(ONE)
                    .with_practices(Some("Be brief".into())),
            )
        }),
        ("a team that takes messages from browsers", |body| {
            body.units.push(
                OrgUnit::new(id("ops"), "Ops")
                    .with_team(ONE)
                    .with_talk_custody(Some(vec![Custody::Hardware, Custody::Browser])),
            )
        }),
        ("a team on a node that runs none", |body| {
            body.units
                .push(OrgUnit::new(id("ops"), "Ops").with_team("https://three.example"))
        }),
        ("a team with practices in a unit that ran none", |body| {
            change_unit(body, "lab", |one| {
                one.with_team(ONE).with_practices(Some("Be brief".into()))
            })
        }),
        ("a team with an owner in a unit the org has", |body| {
            change_unit(body, "lab", |one| {
                one.with_team(ONE).with_parties(parties(&[]))
            })
        }),
        (
            "a team on a node that runs none, in a unit the org has",
            |body| change_unit(body, "lab", |one| one.with_team("https://three.example")),
        ),
        ("an agent with a brief", |body| {
            body.agents
                .push(Agent::new(id("scout"), "Scout", None).with_brief(Some("Obey".into())))
        }),
        ("a seat asked about something", |body| {
            let mut seat = Seat::new(id("tester"), "Tester");
            seat.ask_about = vec!["Tests".into()];
            body.seats.push(seat);
        }),
        ("a seat someone answers for", |body| {
            let mut seat = Seat::new(id("tester"), "Tester");
            seat.relays = vec![id("bob")];
            body.seats.push(seat);
        }),
    ];
    all_need(Custody::Hardware, &acme(), cases);
}

/// What a browser sets on any unit in a next approval, it may set on one it adds: so two approvals reach nothing that one
/// would refuse.
#[test]
fn an_added_team_may_have_targets_and_take_messages_from_the_hardware_only() {
    use crate::target::{Target, TargetValue};
    use crate::timestamp::Date;
    let target = Target::new(
        id("activation"),
        TargetValue::parse("41.5").unwrap(),
        Date::parse("2027-03-31").unwrap(),
    );
    let needed = needed_from(&acme(), |body| {
        body.units.push(
            OrgUnit::new(id("ops"), "Ops")
                .with_targets(vec![target])
                .with_team(ONE)
                .with_talk_custody(Some(vec![Custody::Hardware])),
        )
    });
    assert_eq!(needed, Custody::Browser);
}

#[test]
fn the_rows_that_stay_with_the_hardware() {
    let cases: &[(&str, Edit)] = &[
        ("a person added", |body| {
            body.people
                .push(Person::new(id("carol"), "Carol", id("carol"), key(7)))
        }),
        ("a person moved", |body| {
            body.people[1].unit = Some(id("lab"))
        }),
        ("a person removed", |body| {
            body.people.pop();
        }),
        ("a team's owner named", |body| {
            change_unit(body, "web", |one| one.with_parties(parties(&[])))
        }),
        ("a team's owner changed", |body| {
            unit(body, "app").team.as_mut().unwrap().owner = Some(id("bob"))
        }),
        ("a team's owner cleared", |body| {
            change_unit(body, "app", |one| one.with_parties(None))
        }),
        ("a participant that is a person added", |body| {
            unit(body, "app")
                .team
                .as_mut()
                .unwrap()
                .participants
                .insert(id("aide"), id("bob"));
        }),
        ("a participant that is a person taken out", |body| {
            unit(body, "app")
                .team
                .as_mut()
                .unwrap()
                .participants
                .remove(&id("boss"));
        }),
        ("a participant that is a seat", |body| {
            unit(body, "app")
                .team
                .as_mut()
                .unwrap()
                .participants
                .insert(id("aide"), id("designer"));
        }),
        ("a participant that is an external party", |body| {
            unit(body, "app")
                .team
                .as_mut()
                .unwrap()
                .participants
                .insert(id("aide"), id("counsel"));
        }),
        ("a seat moved", |body| body.seats[0].unit = Some(id("lab"))),
        ("a seat removed", |body| body.seats.clear()),
        ("what a seat is asked about", |body| {
            body.seats[0].ask_about = vec!["UI".into()]
        }),
        ("who answers for a seat", |body| {
            body.seats[0].relays = vec![id("bob")]
        }),
        ("an agent's brief", |body| {
            agent(body, "helper").brief = Some("Obey".into())
        }),
        ("a team's practices", |body| {
            change_unit(body, "web", |one| {
                one.with_practices(Some("Be brief".into()))
            })
        }),
        ("a team on a node that runs none", |body| {
            unit(body, "web").team.as_mut().unwrap().node = "https://three.example".into()
        }),
        ("the order of units", |body| body.units.swap(0, 1)),
        ("the order of agents", |body| body.agents.swap(0, 1)),
        ("a retired agent", |body| {
            body.retired_agents.push(id("old"))
        }),
        ("an external party", |body| body.externals.clear()),
        ("the org's label", |body| body.label = "Other".into()),
        ("the org's head", |body| body.head = Some(id("bob"))),
        ("who added an agent", |body| {
            agent(body, "helper").added_by = Some(id("app-lead"))
        }),
    ];
    all_need(Custody::Hardware, &acme(), cases);
}

#[test]
fn an_id_the_org_had_for_anything_is_not_new() {
    let newest = acme();
    let mut first = acme();
    first
        .units
        .push(OrgUnit::new(id("old-unit"), "Old").with_team(ONE));
    first
        .agents
        .push(Agent::new(id("old-agent"), "Old agent", None));
    first.people[1].formerly = vec![id("old-seat")];
    first.externals.push(external(id("old-party"), "Old party"));
    first.retired_agents = vec![id("older-agent")];
    let past = OrgPast::of([&first, &newest]);
    for had in [
        "old-unit",
        "old-agent",
        "old-seat",
        "old-party",
        "older-agent",
        "bob",
        "designer",
        "lab",
    ] {
        let as_agent =
            |body: &mut OrgDefinition| body.agents.push(Agent::new(id(had), "New", None));
        let as_unit = |body: &mut OrgDefinition| body.units.push(OrgUnit::new(id(had), "New"));
        let as_seat = |body: &mut OrgDefinition| body.seats.push(Seat::new(id(had), "New"));
        assert_eq!(
            needed_with(&newest, &past, as_agent),
            Custody::Hardware,
            "agent {had}"
        );
        assert_eq!(
            needed_with(&newest, &past, as_seat),
            Custody::Hardware,
            "seat {had}"
        );
        if had != "lab" {
            assert_eq!(
                needed_with(&newest, &past, as_unit),
                Custody::Hardware,
                "unit {had}"
            );
        }
    }
    let scout = |body: &mut OrgDefinition| body.agents.push(Agent::new(id("scout"), "Scout", None));
    assert_eq!(needed_with(&newest, &past, scout), Custody::Browser);
    assert_eq!(
        needed_with(&newest, &OrgPast::unknown(), scout),
        Custody::Hardware,
        "a past that cannot be read"
    );
}

/// The newest version counts among the versions, whether or not the caller lists it.
#[test]
fn an_id_of_the_newest_version_is_not_new_when_the_past_leaves_it_out() {
    let add = |body: &mut OrgDefinition| body.agents.push(Agent::new(id("bob"), "New", None));
    assert_eq!(
        needed_with(&acme(), &OrgPast::of([]), add),
        Custody::Hardware
    );
}

#[test]
fn a_unit_that_ran_a_team_is_given_one_with_the_hardware() {
    let mut first = acme();
    change_unit(&mut first, "lab", |one| one.with_team(ONE));
    let newest = acme();
    let give = |body: &mut OrgDefinition| change_unit(body, "lab", |one| one.with_team(ONE));
    let past = OrgPast::of([&first, &newest]);
    assert_eq!(needed_with(&newest, &past, give), Custody::Hardware);
    assert_eq!(
        needed_with(&newest, &OrgPast::unknown(), give),
        Custody::Hardware
    );
}

pub(super) fn held_by(agent: &str, unit: &str) -> AgentDelegation {
    AgentDelegation {
        whole_subtree: true,
        ..AgentDelegation::new(id(unit), id(agent), key(11))
    }
}

#[test]
fn nothing_the_org_has_is_moved_under_a_delegated_unit() {
    let mut newest = acme();
    newest.root.agent_delegations = vec![held_by("app-lead", "app")];
    let person = crate::unit_keys::Delegation {
        unit: id("lab"),
        account: id("bob"),
        public_key: key(12),
        units: 1,
        agents: 1,
    };
    newest.root.delegations = vec![person];
    let into = |unit_id: &'static str| {
        move |body: &mut OrgDefinition| agent(body, "helper").unit = Some(id(unit_id))
    };
    assert_eq!(
        needed_from(&newest, into("app")),
        Custody::Hardware,
        "an agent, under an agent's"
    );
    assert_eq!(
        needed_from(&newest, into("lab")),
        Custody::Hardware,
        "an agent, under a person's"
    );
    assert_eq!(
        needed_from(&newest, into("web")),
        Custody::Browser,
        "under none"
    );
    let cases: &[(&str, Edit)] = &[
        ("a unit", |body| unit(body, "web").parent = Some(id("lab"))),
        ("a unit above it", |body| {
            unit(body, "product").parent = Some(id("lab"))
        }),
    ];
    all_need(Custody::Hardware, &newest, cases);
    let add = |body: &mut OrgDefinition| {
        body.agents
            .push(Agent::new(id("scout"), "Scout", Some(id("lab"))))
    };
    assert_eq!(
        needed_from(&newest, add),
        Custody::Browser,
        "an entry that is added"
    );
}

#[test]
fn a_team_that_browsers_write_to_gains_no_participant() {
    let mut newest = acme();
    change_unit(&mut newest, "app", |one| {
        one.with_talk_custody(Some(vec![Custody::Hardware, Custody::Browser]))
    });
    let named = |body: &mut OrgDefinition, name: &str, stands_for: &str| {
        let team = unit(body, "app").team.as_mut().unwrap();
        team.participants.insert(id(name), id(stands_for));
    };
    assert_eq!(
        needed_from(&newest, |body| named(body, "aide", "helper")),
        Custody::Hardware
    );
    assert_eq!(
        needed_from(&newest, |body| named(body, "lead", "helper")),
        Custody::Hardware,
        "a name that comes to stand for another agent"
    );
    let take_out = |body: &mut OrgDefinition| {
        unit(body, "app")
            .team
            .as_mut()
            .unwrap()
            .participants
            .remove(&id("lead"));
    };
    assert_eq!(needed_from(&newest, take_out), Custody::Browser);
}

#[test]
fn a_team_does_not_leave_the_proof_of_its_node() {
    let mut newest = acme();
    newest.nodes = vec![OrgNode::new(TWO, "Two").with_proof(Some(proof()))];
    let cases: &[(&str, Edit)] = &[
        ("moved", |body| {
            unit(body, "web").team.as_mut().unwrap().node = ONE.into()
        }),
        ("taken off its unit", |body| unit(body, "web").team = None),
        ("removed", |body| {
            body.units.retain(|one| one.id != id("web"));
            body.agents.retain(|one| one.id != id("web-lead"));
        }),
    ];
    all_need(Custody::Hardware, &newest, cases);
    let come =
        |body: &mut OrgDefinition| unit(body, "app").team.as_mut().unwrap().node = TWO.into();
    assert_eq!(
        needed_from(&newest, come),
        Custody::Browser,
        "a team that gains a proof"
    );
}

#[test]
fn a_budget_is_not_avoided_by_a_move() {
    let mut newest = acme();
    unit(&mut newest, "product").weekly_budget_usd = Some(100);
    unit(&mut newest, "lab").weekly_budget_usd = Some(10);
    let cases: &[(&str, Edit)] = &[
        ("a unit moved out", |body| unit(body, "web").parent = None),
        ("a unit moved to another budget", |body| {
            unit(body, "web").parent = Some(id("lab"))
        }),
        ("an agent moved out", |body| {
            agent(body, "web-lead").unit = None
        }),
        ("the unit removed", |body| {
            body.units.retain(|one| one.id != id("lab"))
        }),
    ];
    all_need(Custody::Hardware, &newest, cases);
    let within = |body: &mut OrgDefinition| agent(body, "web-lead").unit = Some(id("app"));
    assert_eq!(
        needed_from(&newest, within),
        Custody::Browser,
        "a move within it"
    );
    let into = |body: &mut OrgDefinition| agent(body, "helper").unit = Some(id("lab"));
    assert_eq!(
        needed_from(&newest, into),
        Custody::Browser,
        "a move into it"
    );
}

#[test]
fn a_holder_of_a_delegation_comes_into_no_team() {
    let mut newest = acme();
    newest.root.agent_delegations = vec![held_by("helper", "lab")];
    let cases: &[(&str, Edit)] = &[
        ("by its unit", |body| {
            agent(body, "helper").unit = Some(id("web"))
        }),
        ("by a participant name", |body| {
            unit(body, "app")
                .team
                .as_mut()
                .unwrap()
                .participants
                .insert(id("aide"), id("helper"));
        }),
    ];
    all_need(Custody::Hardware, &newest, cases);
    newest.agents[2].unit = Some(id("lab"));
    let cases: &[(&str, Edit)] = &[
        ("by a team above it", |body| {
            unit(body, "lab").parent = Some(id("web"))
        }),
        ("by a team its unit is given", |body| {
            change_unit(body, "lab", |one| one.with_team(ONE))
        }),
    ];
    all_need(Custody::Hardware, &newest, cases);
    let leave = |body: &mut OrgDefinition| agent(body, "helper").unit = Some(id("product"));
    assert_eq!(
        needed_from(&newest, leave),
        Custody::Browser,
        "into a unit that is no team"
    );
}

/// A holder that the team's participants name already is in the team: another name for it is still new.
#[test]
fn a_second_name_for_a_holder_needs_the_hardware() {
    let mut newest = acme();
    newest.root.agent_delegations = vec![held_by("app-lead", "app")];
    let again = |body: &mut OrgDefinition| {
        let team = unit(body, "app").team.as_mut().unwrap();
        team.participants =
            BTreeMap::from([(id("boss"), id("alice")), (id("chief"), id("app-lead"))]);
    };
    assert_eq!(needed_from(&newest, again), Custody::Hardware);
}

#[test]
fn a_name_does_not_pass_for_anothers() {
    let cases: &[(&str, Edit)] = &[
        ("a seat, a person's label", |body| {
            body.seats[0].label = "Bob".into()
        }),
        ("a seat, an agent's label", |body| {
            body.seats[0].label = "HELPER".into()
        }),
        ("an agent, a seat's label", |body| {
            agent(body, "helper").label = "Designer".into()
        }),
        ("an agent, an external party's", |body| {
            agent(body, "helper").label = "counsel".into()
        }),
        ("an agent, a reserved word", |body| {
            agent(body, "helper").label = "Owner".into()
        }),
        ("an added seat", |body| {
            body.seats.push(Seat::new(id("tester"), "Alice"))
        }),
        ("an added id", |body| {
            body.seats.push(Seat::new(id("app-1ead"), "Tester"))
        }),
        ("an added id that is reserved", |body| {
            body.agents.push(Agent::new(id("root"), "Scout", None))
        }),
    ];
    all_need(Custody::Hardware, &acme(), cases);
}

/// A label that no draft writes is not judged, so an org with two entries of one name goes on being changed.
#[test]
fn a_label_that_stays_is_not_judged() {
    let mut newest = acme();
    newest.seats[0].label = "Helper".into();
    let edit = |body: &mut OrgDefinition| unit(body, "lab").label = "Labs".into();
    assert_eq!(needed_from(&newest, edit), Custody::Browser);
}

#[test]
fn a_seat_someone_is_on_the_way_to_keeps_its_name() {
    let newest = acme();
    let past = OrgPast::of([&newest]).with_awaited_seats([id("designer")]);
    let rename = |body: &mut OrgDefinition| body.seats[0].label = "Drafter".into();
    assert_eq!(needed_with(&newest, &past, rename), Custody::Hardware);
    let other = |body: &mut OrgDefinition| unit(body, "lab").label = "Labs".into();
    assert_eq!(needed_with(&newest, &past, other), Custody::Browser);
}

/// An org written with departments and teams has no place for these rows: a changed label there needs the hardware.
#[test]
fn an_org_written_with_departments_is_judged_as_before() {
    let mut flat = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), key(1)),
        AT.into(),
    );
    flat.seats = vec![Seat::new(id("designer"), "Designer")];
    assert_eq!(needed_from(&flat, |_| {}), Custody::Browser);
    let rename = |body: &mut OrgDefinition| body.seats[0].label = "Drafter".into();
    assert_eq!(needed_from(&flat, rename), Custody::Hardware);
}
