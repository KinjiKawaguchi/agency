//! What a version signed by an agent's unit key changes, worked out from the version before (docs/protocol.md,
//! "An agent-held delegation"). The one function that decides it, `check_agent_change`, is pure: two definitions and
//! a delegation in, a verdict or the reason it is refused out.
use super::labels::is_label_ok;
use super::placement::{check_team_nodes, check_team_proofs};
use super::seats::check_seats;
use super::{AgentDelegation, MAX_ADDED_AGENTS, MAX_ADDED_EXTERNALS, MAX_ADDED_UNITS};
use crate::ids::Id;
use crate::org::{OrgDefinition, Person};
use crate::unit_keys::subtree;
use std::collections::{BTreeSet, HashSet};
use std::fmt;

/// A change that gives a key or a node something it did not have: the owner's version carries it, never a delegate's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arming {
    /// A person, a hosted member or a node account added.
    PersonAdded(Id),
    /// A device added to a person.
    DeviceAdded(Id),
    /// A delegation created or changed below the unit.
    DelegationSet(Id),
    /// A team placed on a node that runs no team of the version this one follows: the team's unit and the node as written.
    TeamPlaced(Id, String),
    /// A team asked for a node's proof that is not asked for the same one any more: the team's unit.
    TeamProof(Id),
}

impl fmt::Display for Arming {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PersonAdded(id) => write!(f, "adds the member {id}"),
            Self::DeviceAdded(id) => write!(f, "adds a device to {id}"),
            Self::DelegationSet(id) => write!(f, "sets the delegation of unit {id}"),
            Self::TeamPlaced(id, node) => {
                write!(
                    f,
                    "places the team of unit {id} on {node}, a node that runs no team of the org"
                )
            }
            Self::TeamProof(id) => write!(
                f,
                "changes or drops the node's proof asked of the team of unit {id}"
            ),
        }
    }
}

/// What a version that is within a delegation's reach does: the arming changes it makes (held for the owner, none
/// when it is marked at once), and how many things it removes (held past the delegation's limits).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Verdict {
    pub arming: Vec<Arming>,
    pub removals: usize,
}

impl Verdict {
    /// Whether the version may be marked at once.
    pub fn is_marked(&self) -> bool {
        self.arming.is_empty()
    }
}

/// What a delegation reaches in one definition: units, agents and external parties by id, and the holders whose
/// additions count (the holder and the holders of the delegations handed on below it).
#[derive(Default)]
pub(super) struct Reach {
    pub(super) units: HashSet<Id>,
    pub(super) agents: HashSet<Id>,
    pub(super) externals: HashSet<Id>,
}

pub(super) fn holders(before: &OrgDefinition, d: &AgentDelegation) -> HashSet<Id> {
    let below = subtree(before, &d.unit);
    let handed_on = before
        .root
        .agent_delegations
        .iter()
        .filter(|one| one.unit != d.unit && below.contains(&one.unit))
        .map(|one| one.agent.clone());
    std::iter::once(d.agent.clone()).chain(handed_on).collect()
}

pub(super) fn reach(
    definition: &OrgDefinition,
    d: &AgentDelegation,
    holders: &HashSet<Id>,
) -> Reach {
    let is_added = |by: Option<&Id>| by.is_some_and(|by| holders.contains(by));
    let listed = |ids: &[Id]| ids.iter().cloned().collect::<HashSet<Id>>();
    let (mut units, mut agents) = if d.whole_subtree {
        whole_subtree(definition, &d.unit)
    } else {
        (listed(&d.units), listed(&d.agents))
    };
    units.extend(
        definition
            .units
            .iter()
            .filter(|one| is_added(one.added_by()))
            .map(|one| one.id.clone()),
    );
    agents.extend(
        definition
            .agents()
            .iter()
            .filter(|one| is_added(one.added_by()))
            .map(|one| one.id.clone()),
    );
    let mut externals = listed(&d.externals);
    externals.extend(
        definition
            .externals
            .iter()
            .filter(|one| is_added(one.added_by()))
            .map(|one| one.id.clone()),
    );
    Reach {
        units,
        agents,
        externals,
    }
}

/// Whether `unit` is in the reach of the delegation `d` in `definition`, as a version of its key is held to it: with
/// `whole_subtree` every unit below the delegated one, otherwise the units `d` names, and either way the units its
/// holder, or a holder of a delegation below it, added. The delegated unit itself is not in the reach.
pub fn unit_in_reach(definition: &OrgDefinition, d: &AgentDelegation, unit: &Id) -> bool {
    reach(definition, d, &holders(definition, d))
        .units
        .contains(unit)
}

/// Existing units and agents reached in this definition. The holder is protected even
/// when the delegation lists that agent or covers the whole subtree.
pub fn editable_ids(definition: &OrgDefinition, d: &AgentDelegation) -> (Vec<Id>, Vec<Id>) {
    let reached = reach(definition, d, &holders(definition, d));
    let units = definition
        .units
        .iter()
        .filter(|one| reached.units.contains(&one.id))
        .map(|one| one.id.clone())
        .collect();
    let agents = definition
        .agents()
        .iter()
        .filter(|one| one.id != d.agent && reached.agents.contains(&one.id))
        .map(|one| one.id.clone())
        .collect();
    (units, agents)
}

/// The units below `unit` in `definition` and the agents in `unit` or below it: the reach of a delegation of the whole
/// subtree, in that version.
fn whole_subtree(definition: &OrgDefinition, unit: &Id) -> (HashSet<Id>, HashSet<Id>) {
    let inside = subtree(definition, unit);
    let agents = definition
        .agents()
        .iter()
        .filter(|one| one.unit.as_ref().is_some_and(|at| inside.contains(at)))
        .map(|one| one.id.clone())
        .collect();
    let units = inside.into_iter().filter(|one| one != unit).collect();
    (units, agents)
}

/// The units, agents and external parties `before` has and `after` has not: what a version removes, which it takes
/// out of the lists of every delegation that names them in the same step.
pub(super) fn removed(before: &OrgDefinition, after: &OrgDefinition) -> Reach {
    let gone = |was: Vec<&Id>, is: Vec<&Id>| -> HashSet<Id> {
        let kept: HashSet<&Id> = is.into_iter().collect();
        was.into_iter()
            .filter(|one| !kept.contains(one))
            .cloned()
            .collect()
    };
    Reach {
        units: gone(
            before.units.iter().map(|one| &one.id).collect(),
            after.units.iter().map(|one| &one.id).collect(),
        ),
        agents: gone(
            before.agents().iter().map(|one| &one.id).collect(),
            after.agents().iter().map(|one| &one.id).collect(),
        ),
        externals: gone(
            before.externals.iter().map(|one| &one.id).collect(),
            after.externals.iter().map(|one| &one.id).collect(),
        ),
    }
}

/// `d` with the ids in `gone` taken out of its lists.
pub(super) fn without(d: &AgentDelegation, gone: &Reach) -> AgentDelegation {
    let keep = |ids: &[Id], out: &HashSet<Id>| -> Vec<Id> {
        ids.iter()
            .filter(|one| !out.contains(*one))
            .cloned()
            .collect()
    };
    let mut kept = d.clone();
    kept.units = keep(&d.units, &gone.units);
    kept.agents = keep(&d.agents, &gone.agents);
    kept.externals = keep(&d.externals, &gone.externals);
    kept
}

fn is_owner(definition: &OrgDefinition, person: &Person) -> bool {
    person.account == definition.root.account
}

/// `definition` with what the delegation may change cleared, so that two of them are equal exactly when everything
/// else is as it was. The delegations it keeps (its own, those above it and those beside it) are read without the
/// ids in `gone`: a version that removes what a list names takes it out of the list, and changes the list no more.
fn masked(
    definition: &OrgDefinition,
    d: &AgentDelegation,
    reach: &Reach,
    below: &HashSet<Id>,
    gone: &Reach,
) -> OrgDefinition {
    let places: HashSet<&Id> = reach.units.iter().chain([&d.unit]).collect();
    let mut kept = definition.clone();
    kept.version = 0;
    kept.prev = None;
    kept.at = String::new();
    kept.units.retain(|one| !reach.units.contains(&one.id));
    kept.agents.retain(|one| !reach.agents.contains(&one.id));
    kept.externals
        .retain(|one| !reach.externals.contains(&one.id));
    kept.retired_agents = vec![];
    kept.seats
        .retain(|seat| !seat.unit.as_ref().is_some_and(|unit| places.contains(unit)));
    let owner = |person: &Person| is_owner(definition, person);
    kept.people.retain(|person| {
        owner(person)
            || !person
                .unit
                .as_ref()
                .is_some_and(|unit| places.contains(unit))
    });
    kept.root.agent_delegations = definition
        .root
        .agent_delegations
        .iter()
        .filter(|one| !below.contains(&one.unit))
        .map(|one| without(one, gone))
        .collect();
    kept
}

/// The weekly budgets of the units of the subtree, a unit's plan's when it has a plan, in whole US dollars.
pub fn budget_total(definition: &OrgDefinition, unit: &Id) -> u64 {
    let inside = subtree(definition, unit);
    definition
        .units
        .iter()
        .filter(|one| inside.contains(&one.id))
        .map(|one| {
            let own = one.plan.as_ref().map(|plan| plan.weekly_budget_usd);
            u64::from(own.or(one.weekly_budget_usd).unwrap_or(0))
        })
        .sum()
}

/// Where the owner's member id is named as the head of a unit or as a relay: these are as they were (the head of the
/// org is outside every reach, so the masked definitions already hold it equal).
fn owner_places(definition: &OrgDefinition) -> BTreeSet<String> {
    let Some(owner) = definition
        .people
        .iter()
        .find(|person| is_owner(definition, person))
        .map(|person| person.id.clone())
    else {
        return BTreeSet::new();
    };
    let mut places = BTreeSet::new();
    for unit in definition
        .units
        .iter()
        .filter(|one| one.head.as_ref() == Some(&owner))
    {
        places.insert(format!("unit {}", unit.id));
    }
    for seat in definition
        .seats
        .iter()
        .filter(|one| one.relays.contains(&owner))
    {
        places.insert(format!("seat {}", seat.id));
    }
    for external in definition
        .externals
        .iter()
        .filter(|one| one.relays.contains(&owner))
    {
        places.insert(format!("external {}", external.id));
    }
    places
}

/// Whether `after` is what a version signed by the key of `d` may make of `before`, and what it is: marked at once,
/// arming (the owner's version only), or refused with the reason.
pub fn check_agent_change(
    before: &OrgDefinition,
    after: &OrgDefinition,
    d: &AgentDelegation,
) -> Result<Verdict, String> {
    let holders = holders(before, d);
    let (reach_before, reach_after) = (reach(before, d, &holders), reach(after, d, &holders));
    let mut below = subtree(before, &d.unit);
    below.extend(subtree(after, &d.unit));
    below.remove(&d.unit);
    let gone = removed(before, after);
    let nothing = Reach::default();
    if masked(before, d, &reach_before, &below, &gone)
        != masked(after, d, &reach_after, &below, &nothing)
    {
        return Err(format!(
            "a version signed by the key of unit {} changes only what is in its reach",
            d.unit
        ));
    }
    if before.agents().iter().find(|one| one.id == d.agent)
        != after.agents().iter().find(|one| one.id == d.agent)
        || !after.agents().iter().any(|one| one.id == d.agent)
    {
        return Err(
            "a version signed by an agent's key does not remove or change the holder".into(),
        );
    }
    if let Some((node, _)) = after.departed_proof_key(before) {
        return Err(format!(
            "a version signed by an agent's key does not remove the member whose key the proof of node {node} names"
        ));
    }
    if owner_places(before) != owner_places(after) {
        return Err(
            "a version signed by an agent's key does not change where the owner is named".into(),
        );
    }
    check_talk(before, after)?;
    check_parties(before, after)?;
    super::practices::check_own_practices(before, after, d)?;
    let mut verdict = Verdict::default();
    check_units(before, after, d, &reach_before, &reach_after, &mut verdict)?;
    check_agents(before, after, d, &reach_before, &reach_after, &mut verdict)?;
    check_externals(before, after, d, &reach_before, &reach_after, &mut verdict)?;
    check_people(before, after, &reach_before, &reach_after, d, &mut verdict)?;
    check_seats(
        before,
        after,
        &places(&reach_before, d),
        &places(&reach_after, d),
        &mut verdict,
    )?;
    check_delegations(before, after, &below, &gone, &mut verdict);
    check_team_nodes(before, after, &mut verdict);
    check_team_proofs(before, after, &mut verdict);
    check_budget(before, after, d)?;
    Ok(verdict)
}

/// Who may write to a team's agents is the root's alone (`units[].team.talk`): in a version an agent's key signs, every
/// unit says of it what it said before. A team added says nothing, and a team whose `talk` the root set stays a team
/// with that `talk`, so no run of such versions changes the setting either. An agent's key may move a team, or take
/// away one whose `talk` the root never set; it never lets more devices write to the agents, its own among them.
fn check_talk(before: &OrgDefinition, after: &OrgDefinition) -> Result<(), String> {
    let changed = before
        .units
        .iter()
        .chain(&after.units)
        .find(|unit| after.talk_custody(&unit.id) != before.talk_custody(&unit.id));
    match changed {
        Some(unit) => Err(format!(
            "a version signed by an agent's key does not change who may write to the agents of team {}",
            unit.id
        )),
        None => Ok(()),
    }
}

/// Who answers for a team and which participant is which agent or party are the root's alone (`units[].team.owner`
/// and `participants`), by the rule of `check_talk`: in a version an agent's key signs, every unit names the parties it
/// named before. A team added names none, and a team whose owner the root named stays with it, so an agent's key never
/// makes a participant name another agent, itself among them, nor sends a team's requests to another member.
fn check_parties(before: &OrgDefinition, after: &OrgDefinition) -> Result<(), String> {
    let changed = before
        .units
        .iter()
        .chain(&after.units)
        .find(|unit| after.team_parties(&unit.id) != before.team_parties(&unit.id));
    match changed {
        Some(unit) => Err(format!(
            "a version signed by an agent's key does not change the owner or the participants of team {}",
            unit.id
        )),
        None => Ok(()),
    }
}

fn check_units(
    before: &OrgDefinition,
    after: &OrgDefinition,
    d: &AgentDelegation,
    reach_before: &Reach,
    reach_after: &Reach,
    verdict: &mut Verdict,
) -> Result<(), String> {
    let inside = subtree(after, &d.unit);
    let in_subtree = |id: &Id| inside.contains(id);
    let kept: Vec<_> = after
        .units
        .iter()
        .filter(|one| reach_after.units.contains(&one.id))
        .collect();
    for unit in kept {
        let old = before.units.iter().find(|one| one.id == unit.id);
        if old.map(|one| one.added_by()) != Some(unit.added_by()) && old.is_some() {
            return Err(format!("unit {} changes who added it", unit.id));
        }
        if old.is_none() && unit.added_by() != Some(&d.agent) {
            return Err(format!("unit {} is added by another", unit.id));
        }
        let label_changed = old.is_none_or(|one| one.label != unit.label);
        if label_changed && !is_label_ok(after, &unit.id, &unit.label) {
            return Err(format!(
                "the label of unit {} is not one an agent's key may write",
                unit.id
            ));
        }
        let parent_ok = unit
            .parent
            .as_ref()
            .is_some_and(|parent| parent == &d.unit || reach_after.units.contains(parent));
        if !parent_ok {
            return Err(format!(
                "unit {} is not placed in the unit's reach",
                unit.id
            ));
        }
        let head_is_of_subtree = |head: &Id| {
            after
                .agents()
                .iter()
                .any(|one| &one.id == head && one.unit.as_ref().is_some_and(in_subtree))
                || after
                    .people
                    .iter()
                    .any(|one| &one.id == head && one.unit.as_ref().is_some_and(in_subtree))
        };
        let head_changed = old.is_none_or(|one| one.head != unit.head);
        if head_changed
            && unit
                .head
                .as_ref()
                .is_some_and(|head| !head_is_of_subtree(head))
        {
            return Err(format!(
                "unit {} is headed by someone outside the unit",
                unit.id
            ));
        }
    }
    let removed = before
        .units
        .iter()
        .filter(|one| reach_before.units.contains(&one.id))
        .filter(|one| !after.units.iter().any(|now| now.id == one.id))
        .count();
    verdict.removals += removed;
    if added_units(after, d) > MAX_ADDED_UNITS {
        return Err(format!("a holder adds at most {MAX_ADDED_UNITS} units"));
    }
    Ok(())
}

fn check_agents(
    before: &OrgDefinition,
    after: &OrgDefinition,
    d: &AgentDelegation,
    reach_before: &Reach,
    reach_after: &Reach,
    verdict: &mut Verdict,
) -> Result<(), String> {
    let inside = subtree(after, &d.unit);
    for agent in after
        .agents()
        .iter()
        .filter(|one| reach_after.agents.contains(&one.id))
    {
        if !agent
            .unit
            .as_ref()
            .is_some_and(|unit| inside.contains(unit))
        {
            return Err(format!("agent {} is placed outside the unit", agent.id));
        }
        let old = before.agents().iter().find(|one| one.id == agent.id);
        let label_changed = old.is_none_or(|one| one.label != agent.label);
        if label_changed && !is_label_ok(after, &agent.id, &agent.label) {
            return Err(format!(
                "the label of agent {} is not one an agent's key may write",
                agent.id
            ));
        }
        match old {
            None if agent.added_by() != Some(&d.agent)
                || before.retired_agents.contains(&agent.id) =>
            {
                return Err(format!(
                    "agent {} is added by another, or is an id that was retired",
                    agent.id
                ));
            }
            Some(one) if one.added_by() != agent.added_by() => {
                return Err(format!("agent {} changes who added it", agent.id));
            }
            _ => {}
        }
    }
    let removed: BTreeSet<&Id> = before
        .agents()
        .iter()
        .filter(|one| reach_before.agents.contains(&one.id))
        .filter(|one| !after.agents().iter().any(|now| now.id == one.id))
        .map(|one| &one.id)
        .collect();
    let retired_now: BTreeSet<&Id> = after
        .retired_agents
        .iter()
        .filter(|id| !before.retired_agents.contains(id))
        .collect();
    if removed != retired_now
        || after.retired_agents.len() != before.retired_agents.len() + retired_now.len()
    {
        return Err("a version of an agent's key retires the ids of the agents it removes, and nothing else".into());
    }
    verdict.removals += removed.len();
    if added_agents(after, d) > MAX_ADDED_AGENTS {
        return Err(format!("a holder adds at most {MAX_ADDED_AGENTS} agents"));
    }
    Ok(())
}

/// Units the holder added and that the version still has, wherever they are.
pub fn added_units(definition: &OrgDefinition, d: &AgentDelegation) -> usize {
    definition
        .units
        .iter()
        .filter(|one| one.added_by() == Some(&d.agent))
        .count()
}

/// Agents the holder added and that the version still has.
pub fn added_agents(definition: &OrgDefinition, d: &AgentDelegation) -> usize {
    definition
        .agents()
        .iter()
        .filter(|one| one.added_by() == Some(&d.agent))
        .count()
}

fn check_externals(
    before: &OrgDefinition,
    after: &OrgDefinition,
    d: &AgentDelegation,
    reach_before: &Reach,
    reach_after: &Reach,
    verdict: &mut Verdict,
) -> Result<(), String> {
    let places_after = places(reach_after, d);
    for external in after
        .externals
        .iter()
        .filter(|one| reach_after.externals.contains(&one.id))
    {
        let old = before.externals.iter().find(|one| one.id == external.id);
        let is_wrong = match old {
            None => external.added_by() != Some(&d.agent),
            Some(one) => one.added_by() != external.added_by(),
        };
        if is_wrong {
            return Err(format!(
                "external party {} is added by another, or changes who added it",
                external.id
            ));
        }
        let relays_changed = old.is_none_or(|one| one.relays != external.relays);
        if relays_changed
            && !external
                .relays
                .iter()
                .all(|relay| is_member_of(after, &places_after, relay))
        {
            return Err(format!(
                "external party {} is relayed by someone who is not a member of the unit",
                external.id
            ));
        }
        let label_changed = old.is_none_or(|one| one.label != external.label);
        if label_changed && !is_label_ok(after, &external.id, &external.label) {
            return Err(format!(
                "the label of external party {} is not one an agent's key may write",
                external.id
            ));
        }
    }
    verdict.removals += before
        .externals
        .iter()
        .filter(|one| reach_before.externals.contains(&one.id))
        .filter(|one| !after.externals.iter().any(|now| now.id == one.id))
        .count();
    let added = after
        .externals
        .iter()
        .filter(|one| one.added_by() == Some(&d.agent))
        .count();
    if added > MAX_ADDED_EXTERNALS {
        return Err(format!(
            "a holder adds at most {MAX_ADDED_EXTERNALS} external parties"
        ));
    }
    Ok(())
}

/// The unit of the delegation and the units in its reach: where a person or a seat is in it.
pub(super) fn places(reach: &Reach, d: &AgentDelegation) -> HashSet<Id> {
    reach
        .units
        .iter()
        .cloned()
        .chain([d.unit.clone()])
        .collect()
}

/// Whether `relay` is a member of `definition` who is in one of `places`: the unit and the units in its reach.
pub(super) fn is_member_of(definition: &OrgDefinition, places: &HashSet<Id>, relay: &Id) -> bool {
    definition.people.iter().any(|person| {
        &person.id == relay
            && person
                .unit
                .as_ref()
                .is_some_and(|unit| places.contains(unit))
    })
}

fn check_people(
    before: &OrgDefinition,
    after: &OrgDefinition,
    reach_before: &Reach,
    reach_after: &Reach,
    d: &AgentDelegation,
    verdict: &mut Verdict,
) -> Result<(), String> {
    let (places_before, places_after) = (places(reach_before, d), places(reach_after, d));
    let is_in = |places: &HashSet<Id>, person: &Person| {
        person
            .unit
            .as_ref()
            .is_some_and(|unit| places.contains(unit))
    };
    for old in before
        .people
        .iter()
        .filter(|one| !is_owner(before, one) && is_in(&places_before, one))
    {
        let Some(now) = after.people.iter().find(|one| one.id == old.id) else {
            verdict.removals += 1;
            continue;
        };
        if !is_in(&places_after, now) {
            return Err(format!("{} is moved out of the unit", old.id));
        }
        let plain = |person: &Person| {
            let mut kept = person.clone();
            kept.unit = None;
            kept.devices = vec![];
            kept
        };
        if plain(old) != plain(now) {
            return Err(format!(
                "a version signed by an agent's key changes no more of {} than where they are",
                old.id
            ));
        }
        for device in &now.devices {
            if !old
                .devices
                .iter()
                .any(|one| one.id == device.id && one == device)
            {
                verdict.arming.push(Arming::DeviceAdded(now.id.clone()));
            }
        }
        verdict.removals += old
            .devices
            .iter()
            .filter(|one| !now.devices.iter().any(|kept| kept.id == one.id))
            .count();
    }
    for now in after.people.iter().filter(|one| is_in(&places_after, one)) {
        if !before.people.iter().any(|one| one.id == now.id) {
            verdict.arming.push(Arming::PersonAdded(now.id.clone()));
        }
    }
    Ok(())
}

/// A delegation below the unit that is new or changed arms, but one that only lost the ids the version removes.
fn check_delegations(
    before: &OrgDefinition,
    after: &OrgDefinition,
    below: &HashSet<Id>,
    gone: &Reach,
    verdict: &mut Verdict,
) {
    let of_below = |definition: &OrgDefinition, gone: &Reach| -> Vec<AgentDelegation> {
        definition
            .root
            .agent_delegations
            .iter()
            .filter(|one| below.contains(&one.unit))
            .map(|one| without(one, gone))
            .collect()
    };
    let (old, now) = (of_below(before, gone), of_below(after, &Reach::default()));
    for one in &now {
        if !old.contains(one) {
            verdict.arming.push(Arming::DelegationSet(one.unit.clone()));
        }
    }
    verdict.removals += old
        .iter()
        .filter(|one| !now.iter().any(|kept| kept.unit == one.unit))
        .count();
}

fn check_budget(
    before: &OrgDefinition,
    after: &OrgDefinition,
    d: &AgentDelegation,
) -> Result<(), String> {
    let (was, is) = (budget_total(before, &d.unit), budget_total(after, &d.unit));
    if is > budget_limit(was, d) {
        return Err(format!(
            "the weekly budgets of unit {} would total {is} dollars, past its ceiling of {}",
            d.unit, d.weekly_budget_ceiling_usd
        ));
    }
    Ok(())
}

/// A version already over the ceiling may leave the total alone or reduce it.
pub fn budget_limit(was: u64, d: &AgentDelegation) -> u64 {
    was.max(u64::from(d.weekly_budget_ceiling_usd))
}
