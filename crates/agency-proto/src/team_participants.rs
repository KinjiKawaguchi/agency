//! Who answers for a team and which participant of its harness is which agent or member (agency#4217):
//! `units[].team.owner` and `units[].team.participants` of a definition written in units. A person decides them, so
//! they are in the definition the root key signs, and the team's node reads them from the definition it holds, with no
//! file to edit and no restart.
use crate::ids::Id;
use crate::org::OrgDefinition;
use crate::org_units::{OrgUnit, UnitTeam};
use crate::runtime::RESERVED_NAMES;
use std::collections::BTreeMap;

/// The most participants a team names.
pub const MAX_TEAM_PARTICIPANTS: usize = 500;

/// What the definition says of a team's parties: its owner, and its participants by the names its harness knows them
/// by. A team the definition describes is read from it alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TeamParties<'a> {
    /// The member a request with no addressee goes to.
    pub owner: &'a Id,
    /// Each participant name, mapped to the id of the agent or the party of the org it is.
    pub participants: &'a BTreeMap<Id, Id>,
}

impl OrgUnit {
    /// The same unit, its team owned by `owner` and naming `participants` (`None`: the definition names neither, and
    /// the team's node reads its own configuration). A unit that is not a team stays as it is.
    pub fn with_parties(self, parties: Option<(Id, BTreeMap<Id, Id>)>) -> Self {
        let (owner, participants) = parties.map_or((None, BTreeMap::new()), |(owner, named)| {
            (Some(owner), named)
        });
        Self {
            team: self.team.map(|team| UnitTeam {
                owner,
                participants,
                ..team
            }),
            ..self
        }
    }
}

impl OrgDefinition {
    /// The parties of `team` as the definition names them: `None` when it names no owner (a team with none, a
    /// definition written with departments and teams, which has no place for them, or a team the org does not have),
    /// and the team's node then reads its own configuration.
    pub fn team_parties(&self, team: &Id) -> Option<TeamParties<'_>> {
        let unit_team = self
            .units
            .iter()
            .find(|unit| &unit.id == team)?
            .team
            .as_ref()?;
        Some(TeamParties {
            owner: unit_team.owner.as_ref()?,
            participants: &unit_team.participants,
        })
    }

    /// Whether `id` is a person of the org who may answer for a team: a member, never an account that only hosts teams.
    fn may_own_a_team(&self, id: &Id) -> bool {
        self.people
            .iter()
            .any(|person| &person.id == id && !person.is_node())
    }

    /// Whether a participant of team `team` may be `id`: a person (or a seat that person took), a seat or an external
    /// party of the org, or an agent within the team's reach; never an account that only hosts teams, which is no one
    /// on the org's chart.
    fn may_take_part(&self, team: &Id, id: &Id) -> bool {
        let is_person = self
            .people
            .iter()
            .filter(|person| !person.is_node())
            .any(|person| &person.id == id || person.formerly.contains(id));
        is_person
            || self
                .agents
                .iter()
                .any(|agent| &agent.id == id && self.is_within_reach(team, agent.unit.as_ref()))
            || self.seats.iter().any(|seat| &seat.id == id)
            || self.externals.iter().any(|one| &one.id == id)
    }

    /// Whether an agent in `unit` is within the reach of team `team`: in no unit, in the team's own unit, or in a unit
    /// above it that runs no team. An agent of another team, above this one or not, is that team's, and one beside the
    /// team is not within its reach.
    fn is_within_reach(&self, team: &Id, unit: Option<&Id>) -> bool {
        let Some(unit) = unit else {
            return true;
        };
        if unit == team {
            return true;
        }
        let unit_of = |id: &Id| self.units.iter().find(|one| &one.id == id);
        if unit_of(unit).is_none_or(|one| one.team.is_some()) {
            return false;
        }
        // The walk up is bounded by the number of units, so a version with a cycle (refused on its own) ends it too.
        let mut at = unit_of(team).and_then(|one| one.parent.as_ref());
        for _ in 0..self.units.len() {
            let Some(above) = at else {
                return false;
            };
            if above == unit {
                return true;
            }
            at = unit_of(above).and_then(|one| one.parent.as_ref());
        }
        false
    }
}

/// Whether the parties of the team of unit `unit` are ones `definition` may name: participants only beside an owner, an
/// owner who is a member of the org, at most `MAX_TEAM_PARTICIPANTS` participants, none named with a name the team's
/// runtime keeps for itself, each one a party of the org or an agent within the team's reach, and none under two names.
pub(crate) fn check(definition: &OrgDefinition, unit: &Id, team: &UnitTeam) -> Result<(), String> {
    let Some(owner) = &team.owner else {
        if team.participants.is_empty() {
            return Ok(());
        }
        return Err("it names participants and no owner".into());
    };
    if !definition.may_own_a_team(owner) {
        return Err(format!(
            "its owner {owner} is not a member of the org (an account that only hosts teams answers nothing)"
        ));
    }
    if team.participants.len() > MAX_TEAM_PARTICIPANTS {
        return Err(format!(
            "it names more than {MAX_TEAM_PARTICIPANTS} participants"
        ));
    }
    if let Some(name) = team
        .participants
        .keys()
        .find(|name| RESERVED_NAMES.contains(&name.as_str()))
    {
        return Err(format!(
            "{name} is a name the team's runtime keeps for itself, not a participant's"
        ));
    }
    if let Some((name, id)) = team
        .participants
        .iter()
        .find(|(_, id)| !definition.may_take_part(unit, id))
    {
        return Err(format!(
            "its participant {name} is {id}, which is no party of the org nor an agent within the team's reach"
        ));
    }
    named_twice(&team.participants).map_or(Ok(()), |id| {
        Err(format!("it names {id} under two participant names"))
    })
}

/// The first id that `participants` names under more than one name: the harness would take two participants for one.
fn named_twice(participants: &BTreeMap<Id, Id>) -> Option<&Id> {
    let mut seen = std::collections::BTreeSet::new();
    participants.values().find(|id| !seen.insert(*id))
}

#[cfg(test)]
mod tests;
