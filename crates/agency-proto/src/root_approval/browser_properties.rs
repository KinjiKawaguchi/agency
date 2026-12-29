//! Two properties of what a browser may approve (docs/browser-approval.md, "Property and proof"), over generated
//! versions. Each version is made from the one before by random changes; one a node would refuse is left out.
//!
//! - One approval: when the rule answers `Browser`, a second, plain statement of the rows and the exceptions holds. It is
//!   written here from the two versions alone, and uses none of the rule's helpers.
//! - A run: for versions that a browser approved one after the other, the rule over the first and the last answers
//!   `Browser` too. Bounds: runs of three approvals of up to three changes each, over an org of five units.
use super::browser_tests::{acme, held_by, id, key, proof, ONE, TWO};
use super::*;
use crate::org::Custody;
use crate::org_nodes::OrgNode;
use crate::org_units::{Agent, OrgUnit};
use crate::seat::Seat;
use crate::team_talk::TeamTalk;
use proptest::prelude::*;
use std::collections::BTreeSet;

const THREE: &str = "https://three.example";

/// acme with something of everything the rule protects: budgets, a node that asks for a proof, a team browsers write to,
/// a delegation, briefs and practices.
fn org() -> OrgDefinition {
    let mut body = acme();
    body.units
        .push(OrgUnit::new(id("den"), "Den").with_parent(Some(id("lab"))));
    body.nodes = vec![OrgNode::new(TWO, "Two").with_proof(Some(proof()))];
    body.root.sequencer = Some(key(30));
    body.root.agent_delegations = vec![held_by("helper", "den")];
    for one in &mut body.units {
        match one.id.as_str() {
            "product" => one.weekly_budget_usd = Some(100),
            "app" => {
                let team = one.team.as_mut().unwrap();
                team.practices = Some("Be brief".into());
                team.talk = Some(TeamTalk {
                    custody: vec![Custody::Hardware, Custody::Browser],
                });
            }
            _ => {}
        }
    }
    for one in &mut body.agents {
        one.brief = Some("Work".into());
        if one.id == id("helper") {
            one.unit = Some(id("den"));
        }
    }
    body.agents
        .push(Agent::new(id("spare"), "Spare", Some(id("lab"))));
    body.agents.push(Agent::new(id("extra"), "Extra", None));
    body
}

const UNITS: [&str; 7] = ["product", "lab", "app", "web", "den", "ops", "hub"];
const AGENTS: [&str; 6] = ["app-lead", "web-lead", "helper", "spare", "extra", "scout"];
const SEATS: [&str; 3] = ["designer", "tester", "scout"];
const NAMES: [&str; 3] = ["lead", "aide", "boss"];
const LABELS: [&str; 6] = ["Lab", "Scout", "Helper", "Bob", "Fresh", "Tester"];

/// One random change: what it does, to which entry, and with which two values.
type Change = (u8, usize, usize, usize);

fn changes() -> impl Strategy<Value = Vec<Change>> {
    prop::collection::vec((0u8..24, 0usize..42, 0usize..42, 0usize..42), 1..4)
}

fn pick(of: &[&str], at: usize) -> Id {
    id(of[at % of.len()])
}

/// One of `of`, or none.
fn pick_or_none(of: &[&str], at: usize) -> Option<Id> {
    let at = at % (of.len() + 1);
    of.get(at).map(|one| id(one))
}

fn changed(body: &OrgDefinition, change: Change) -> OrgDefinition {
    let (kind, at, one, two) = change;
    let mut next = body.clone();
    if kind < 14 {
        change_units(&mut next, change);
        return next;
    }
    let agent = pick(&AGENTS, at);
    let listed = next.agents.iter_mut().find(|had| had.id == agent);
    match (kind, listed) {
        (14, Some(had)) => had.unit = pick_or_none(&UNITS, one),
        (15, Some(had)) => had.label = LABELS[one % LABELS.len()].into(),
        (16, Some(had)) => had.job = Some("Tests".into()),
        (17, Some(_)) => next.agents.retain(|had| had.id != agent),
        (14..=18, None) => {
            let label = format!("{agent} {}", two % 2);
            next.agents
                .push(Agent::new(agent, label, pick_or_none(&UNITS, one)));
        }
        (18, Some(had)) => had.brief = None,
        (19 | 20, _) => {
            let seat = pick(&SEATS, at);
            let label = LABELS[one % LABELS.len()].to_owned();
            match next.seats.iter_mut().find(|had| had.id == seat) {
                Some(had) => had.label = label,
                None => next
                    .seats
                    .push(Seat::new(seat, label).placed(pick_or_none(&UNITS, two), true)),
            }
        }
        (21, _) => next.root.agent_delegations.clear(),
        (22, _) => {
            let last = next.agents.len().max(1) - 1;
            next.agents.swap(at % (last + 1), one % (last + 1));
        }
        _ => next.people[1].unit = pick_or_none(&UNITS, one),
    }
    next
}

fn change_units(next: &mut OrgDefinition, (kind, at, one, two): Change) {
    let unit = pick(&UNITS, at);
    let node = [ONE, TWO, THREE][two % 3];
    let Some(had) = next.units.iter_mut().find(|had| had.id == unit) else {
        let added =
            OrgUnit::new(unit.clone(), unit.as_str()).with_parent(pick_or_none(&UNITS, one));
        next.units.push(if kind % 2 == 0 {
            added.with_team(node)
        } else {
            added
        });
        return;
    };
    match kind {
        0 | 1 => had.parent = pick_or_none(&UNITS, one),
        2 => had.label = LABELS[one % LABELS.len()].into(),
        3 | 4 => next.units.retain(|had| had.id != unit),
        5 => had.head = pick_or_none(&AGENTS, one),
        6 => had.team = None,
        7 | 8 => {
            let team = had.team.take();
            *had = had.clone().with_team(node);
            if let (Some(before), Some(after)) = (team, had.team.as_mut()) {
                *after = crate::org_units::UnitTeam {
                    node: node.into(),
                    ..before
                };
            }
        }
        9 => had.weekly_budget_usd = had.weekly_budget_usd.map(|budget| budget / 2),
        10 => {
            if let Some(team) = &mut had.team {
                team.talk = Some(TeamTalk {
                    custody: vec![Custody::Hardware],
                });
            }
        }
        11 | 12 => {
            if let Some(team) = had.team.as_mut().filter(|team| team.owner.is_some()) {
                let name = pick(&NAMES, one);
                if kind == 11 {
                    team.participants.insert(name, pick(&AGENTS, two));
                } else {
                    team.participants.remove(&name);
                }
            }
        }
        _ => {
            if let Some(team) = &mut had.team {
                team.practices = None;
            }
        }
    }
}

/// The next version after `body` that `changes` make, leaving out each change a valid version cannot have.
fn next_version(body: &OrgDefinition, changes: &[Change]) -> OrgDefinition {
    changes.iter().fold(body.clone(), |body, change| {
        let next = changed(&body, *change);
        if next.validate_any_shape().is_ok() {
            next
        } else {
            body
        }
    })
}

fn is_browsers(newest: &OrgDefinition, draft: &OrgDefinition, past: &OrgPast) -> bool {
    approval_custody_needed(newest, draft, past) == Ok(Custody::Browser)
}

/// The units above `at`, its own first when `at` is one.
fn chain(body: &OrgDefinition, at: Option<&Id>) -> BTreeSet<Id> {
    let mut above = BTreeSet::new();
    let mut at = at.cloned();
    while let Some(unit) = at.filter(|unit| !above.contains(unit)) {
        let entry = body.units.iter().find(|one| one.id == unit);
        at = entry.and_then(|one| one.parent.clone());
        above.insert(unit);
    }
    above
}

/// The plain statement of what a browser's draft keeps, as the text of the design says it.
fn check_plainly(
    newest: &OrgDefinition,
    draft: &OrgDefinition,
    had: &BTreeSet<Id>,
) -> Result<(), String> {
    let ensure = |holds: bool, what: &str| if holds { Ok(()) } else { Err(what.to_owned()) };
    ensure(newest.people == draft.people, "people")?;
    ensure(
        newest.externals == draft.externals && newest.nodes == draft.nodes,
        "parties or nodes",
    )?;
    let delegated: Vec<&Id> = draft
        .root
        .agent_delegations
        .iter()
        .map(|one| &one.unit)
        .collect();
    let nodes: BTreeSet<&str> = newest
        .units
        .iter()
        .filter_map(|unit| unit.team.as_ref().map(|team| team.node.as_str()))
        .collect();
    let is_moved_well = |before: Option<&Id>, after: Option<&Id>| {
        let (before, after) = (chain(newest, before), chain(draft, after));
        let has_budget = |unit: &Id| newest.unit_budget(unit).is_some();
        after
            .iter()
            .all(|unit| before.contains(unit) || !delegated.contains(&unit))
            && before
                .iter()
                .all(|unit| after.contains(unit) || !has_budget(unit))
    };
    for unit in &draft.units {
        let before = newest.units.iter().find(|one| one.id == unit.id);
        if let Some(team) = &unit.team {
            ensure(nodes.contains(team.node.as_str()), "a team outside the org")?;
        }
        let Some(before) = before else {
            ensure(!had.contains(&unit.id), "a unit's id that is not new")?;
            ensure(
                unit.weekly_budget_usd.is_none() && unit.plan.is_none(),
                "an added budget",
            )?;
            ensure(
                unit.team
                    .as_ref()
                    .is_none_or(|team| team.practices.is_none()),
                "added practices",
            )?;
            continue;
        };
        ensure(
            is_moved_well(before.parent.as_ref(), unit.parent.as_ref()),
            "a unit's place",
        )?;
        if let (Some(was), Some(is)) = (&before.team, &unit.team) {
            ensure(
                was.owner == is.owner && was.practices == is.practices,
                "who decides, or practices",
            )?;
            let is_open = is.talk.as_ref().is_some_and(|talk| talk.custody.len() == 2);
            let gained = is
                .participants
                .iter()
                .any(|(name, id)| was.participants.get(name) != Some(id));
            ensure(!(is_open && gained), "a participant browsers may write to")?;
            let is_person = |id: &Id| newest.people.iter().any(|one| &one.id == id);
            let people = |team: &crate::org_units::UnitTeam| -> BTreeSet<(Id, Id)> {
                let named = team.participants.clone().into_iter();
                named.filter(|(_, id)| is_person(id)).collect()
            };
            ensure(people(was) == people(is), "a participant that is a person")?;
        }
    }
    for unit in &newest.units {
        let after = draft.units.iter().find(|one| one.id == unit.id);
        ensure(
            after.is_some() || newest.unit_budget(&unit.id).is_none(),
            "a budget removed",
        )?;
        let is_proved = unit.team.as_ref().is_some_and(|team| team.node == TWO);
        let runs_there = after
            .and_then(|one| one.team.as_ref())
            .is_some_and(|team| team.node == TWO);
        ensure(!is_proved || runs_there, "a team out of its proof")?;
    }
    for agent in &draft.agents {
        match newest.agents.iter().find(|one| one.id == agent.id) {
            Some(before) => {
                ensure(before.brief == agent.brief, "a brief")?;
                ensure(
                    is_moved_well(before.unit.as_ref(), agent.unit.as_ref()),
                    "an agent's place",
                )?;
            }
            None => ensure(
                !had.contains(&agent.id) && agent.brief.is_none(),
                "an added agent",
            )?,
        }
    }
    for delegation in &draft.root.agent_delegations {
        let teams = |body: &OrgDefinition| -> BTreeSet<Id> {
            let holder = body.agents.iter().find(|one| one.id == delegation.agent);
            let above = chain(body, holder.and_then(|one| one.unit.as_ref()));
            let runs = |unit: &&OrgUnit| {
                unit.team.as_ref().is_some_and(|team| {
                    above.contains(&unit.id)
                        || team.participants.values().any(|id| id == &delegation.agent)
                })
            };
            body.units
                .iter()
                .filter(runs)
                .map(|unit| unit.id.clone())
                .collect()
        };
        ensure(teams(draft).is_subset(&teams(newest)), "a holder in a team")?;
    }
    for seat in &newest.seats {
        let after = draft.seats.iter().find(|one| one.id == seat.id);
        ensure(
            after.is_some_and(|after| after.unit == seat.unit),
            "a seat's place",
        )?;
    }
    for seat in draft
        .seats
        .iter()
        .filter(|seat| !newest.seats.iter().any(|one| one.id == seat.id))
    {
        ensure(!had.contains(&seat.id), "a seat's id that is not new")?;
    }
    check_names(newest, draft)
}

/// No name written in the draft is another's: compared here in small letters without spaces and dashes, which tells apart
/// every name these tests write but those a reader takes for one.
fn check_names(newest: &OrgDefinition, draft: &OrgDefinition) -> Result<(), String> {
    let plain = |name: &str| name.to_lowercase().replace([' ', '-'], "");
    let all = |body: &OrgDefinition| -> Vec<(Id, String)> {
        let seats = body
            .seats
            .iter()
            .map(|one| (one.id.clone(), one.label.clone()));
        let agents = body
            .agents
            .iter()
            .map(|one| (one.id.clone(), one.label.clone()));
        seats.chain(agents).collect()
    };
    let (had, has) = (all(newest), all(draft));
    let people = draft
        .people
        .iter()
        .map(|one| (one.id.clone(), one.label.clone()));
    let everyone: Vec<(Id, String)> = has.iter().cloned().chain(people).collect();
    for written in has.iter().filter(|one| !had.contains(one)) {
        let is_taken = everyone
            .iter()
            .filter(|(id, _)| id != &written.0)
            .any(|(id, label)| {
                [id.as_str(), label]
                    .iter()
                    .any(|one| plain(one) == plain(&written.1))
            });
        if is_taken {
            return Err(format!("{} is another's name", written.1));
        }
    }
    Ok(())
}

fn all_ids(body: &OrgDefinition) -> BTreeSet<Id> {
    let units = body.units.iter().map(|one| one.id.clone());
    let agents = body.agents.iter().map(|one| one.id.clone());
    let seats = body.seats.iter().map(|one| one.id.clone());
    let people = body.people.iter().map(|one| one.id.clone());
    units.chain(agents).chain(seats).chain(people).collect()
}

#[test]
fn the_org_of_the_properties_is_one_a_node_takes() {
    org().validate_any_shape().unwrap();
}

/// The generators reach what the properties are about: approvals by a browser that change something, and refusals, each
/// in a fair share of the drafts.
#[test]
fn the_generated_drafts_are_approved_and_refused_in_fair_shares() {
    use proptest::strategy::ValueTree;
    let mut runner = proptest::test_runner::TestRunner::deterministic();
    let newest = org();
    let past = OrgPast::of([&newest]);
    let (mut changed, mut approved) = (0, 0);
    for _ in 0..1000 {
        let step = changes().new_tree(&mut runner).unwrap().current();
        let draft = next_version(&newest, &step);
        if draft != newest {
            changed += 1;
            approved += usize::from(is_browsers(&newest, &draft, &past));
        }
    }
    assert!(changed > 600, "{changed} drafts change something");
    assert!(
        approved > 200 && changed - approved > 200,
        "{approved} of {changed} approved"
    );
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 4000, ..ProptestConfig::default() })]

    #[test]
    fn what_a_browser_approves_keeps_what_the_design_says(first in changes(), second in changes()) {
        let before = org();
        let newest = next_version(&before, &first);
        let draft = next_version(&newest, &second);
        if is_browsers(&newest, &draft, &OrgPast::of([&before, &newest])) {
            let had = all_ids(&before).union(&all_ids(&newest)).cloned().collect();
            prop_assert_eq!(check_plainly(&newest, &draft, &had), Ok(()));
        }
    }

    #[test]
    fn a_run_of_approvals_reaches_nothing_one_would_refuse(
        run in prop::collection::vec(changes(), 12),
        is_awaited in any::<bool>(),
    ) {
        let first = org();
        let awaited = is_awaited.then(|| id("designer"));
        let mut versions = vec![first.clone()];
        for step in &run {
            let newest = versions[versions.len() - 1].clone();
            let past = OrgPast::of(&versions).with_awaited_seats(awaited.clone());
            let draft = next_version(&newest, step);
            if versions.len() <= 3 && draft != newest && is_browsers(&newest, &draft, &past) {
                versions.push(draft);
            }
        }
        let past = OrgPast::of([&first]).with_awaited_seats(awaited);
        prop_assert!(is_browsers(&first, &versions[versions.len() - 1], &past));
    }
}
