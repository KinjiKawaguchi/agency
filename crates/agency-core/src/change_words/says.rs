//! How much of a change's sentence its fields say. Each change is made with one of these, so none is made without the
//! choice: a sentence that says more than its fields names why.
use super::places::unit_name;
use agency_proto::history::{ChangeOutcome, ChangeStep, NamedId};
use agency_proto::{Id, OrgDefinition};

pub(super) enum Says {
    /// What was done, and to what: the sentence says no more than that.
    InFields,
    /// What was done, to what, and the value it became.
    Value(ChangeOutcome),
    /// The sentence says more than the fields, for the reason here. A reader shows the sentence.
    SentenceOnly(&'static str),
}

impl Says {
    pub(super) fn step(step: ChangeStep) -> Self {
        Self::Value(ChangeOutcome::Step(step))
    }

    /// Who heads it now.
    pub(super) fn head(definition: &OrgDefinition, head: Option<&Id>) -> Self {
        head.map_or(Self::step(ChangeStep::NoHead), |id| {
            Self::Value(ChangeOutcome::Head(head_of(definition, id)))
        })
    }
}

/// A head by the name of the person or the agent it is. An id that is both is named by neither.
fn head_of(definition: &OrgDefinition, id: &Id) -> NamedId {
    let people = definition.people.iter().map(|one| (&one.id, &one.label));
    let agents = definition.agents().iter().map(|one| (&one.id, &one.label));
    let mut named = people.chain(agents).filter(|(one, _)| *one == id);
    let name = match (named.next(), named.next()) {
        (Some((_, label)), None) => Some(label.as_str()),
        _ => None,
    };
    NamedId::new(id.clone(), name)
}

pub(super) fn person_of(definition: &OrgDefinition, id: &Id) -> NamedId {
    let person = definition.people.iter().find(|one| &one.id == id);
    NamedId::new(id.clone(), person.map(|one| one.label.as_str()))
}

/// A member by the name `after` has for them, or by the one `before` had where `after` no longer has them.
pub(super) fn person_of_either([before, after]: [&OrgDefinition; 2], id: &Id) -> NamedId {
    let is_here = after.people.iter().any(|one| &one.id == id);
    person_of(if is_here { after } else { before }, id)
}

/// An agent by the name `after` has for it, or by the one `before` had where `after` no longer has it.
pub(super) fn agent_of_either([before, after]: [&OrgDefinition; 2], id: &Id) -> NamedId {
    let is_here = after.agents().iter().any(|one| &one.id == id);
    agent_of(if is_here { after } else { before }, id)
}

pub(super) fn agent_of(definition: &OrgDefinition, id: &Id) -> NamedId {
    let agent = definition.agents().iter().find(|one| &one.id == id);
    NamedId::new(id.clone(), agent.map(|one| one.label.as_str()))
}

pub(super) fn unit_of(definition: &OrgDefinition, id: &Id) -> NamedId {
    NamedId::new(id.clone(), unit_name(definition, id).as_deref())
}

pub(super) fn kpi_of(definition: &OrgDefinition, id: &Id) -> NamedId {
    let kpi = definition.kpis.iter().find(|one| &one.id == id);
    NamedId::new(id.clone(), kpi.map(|one| one.label.as_str()))
}

pub(super) fn external_of(definition: &OrgDefinition, id: &Id) -> NamedId {
    let party = definition.externals.iter().find(|one| &one.id == id);
    NamedId::new(id.clone(), party.map(|one| one.label.as_str()))
}

pub(super) fn seat_of(definition: &OrgDefinition, id: &Id) -> NamedId {
    let seat = definition.seats.iter().find(|one| &one.id == id);
    NamedId::new(id.clone(), seat.map(|one| one.label.as_str()))
}
