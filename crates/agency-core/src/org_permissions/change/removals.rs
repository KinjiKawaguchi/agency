//! Standalone removals of unreferenced agents and seats. Pruning another
//! list or changing a participant would require checking the whole edit.
use agency_proto::agent_unit_keys::{AgentDelegation, MAX_RETIRED_AGENTS};
use agency_proto::{Id, OrgDefinition};
use std::collections::HashSet;

pub(super) struct Removals {
    pub(super) agents: Vec<Id>,
    pub(super) seats: Vec<Id>,
    pub(super) slots: u32,
}

impl Removals {
    pub(super) fn count(&self) -> u32 {
        let agents = self.agents.len().min(self.slots as usize);
        u32::try_from(agents + self.seats.len()).unwrap_or(0)
    }
}

pub(super) fn candidates(
    body: &OrgDefinition,
    d: &AgentDelegation,
    units: &[Id],
    agents: &[Id],
) -> Removals {
    let named = named_parties(body);
    let slots = MAX_RETIRED_AGENTS.saturating_sub(body.retired_agents().len());
    let agents = agents
        .iter()
        .filter(|id| slots > 0 && !named.contains(id))
        .cloned()
        .collect();
    let places: HashSet<_> = units.iter().chain([&d.unit]).collect();
    let seats = body
        .seats
        .iter()
        .filter(|seat| body.seat_unit(seat).is_some_and(|at| places.contains(&at)))
        .filter(|seat| !named.contains(&seat.id) && seat.relays.is_empty())
        .map(|seat| seat.id.clone())
        .collect();
    Removals {
        agents,
        seats,
        slots: slots as u32,
    }
}

fn named_parties(body: &OrgDefinition) -> HashSet<Id> {
    let mut named: HashSet<Id> = agency_proto::org_units::required_parties(body)
        .cloned()
        .collect();
    for unit in body.units() {
        if let Some(parties) = body.team_parties(&unit.id) {
            named.extend(parties.participants.values().cloned());
        }
    }
    for delegated in &body.root.agent_delegations {
        named.insert(delegated.agent.clone());
        named.extend(delegated.agents.iter().cloned());
    }
    named
}
