//! A team's practices go into the prompt of every agent of the team (`units[].team.practices`, agency#4633), so a key
//! that could write the practices of a team its holder is in would write words into its own prompt, as a brief would.
//! The holder's own entry is compared whole by `check_agent_change`; this is the same rule for the practices around it.
use super::AgentDelegation;
use crate::ids::Id;
use crate::org::OrgDefinition;
use crate::unit_keys::subtree;

/// In a version an agent's key signs, the practices of every team the holder is in, in the version before or in this
/// one, are as they were. The holder is in a team when its unit is the team's unit or below it, or when the team's
/// parties name it as a participant, which a team may do for an agent above it or in no unit
/// (`team_participants::is_within_reach`). A move of the holder's unit or of a unit above it does not open a way round
/// the rule, nor does a change of the parties, since each version is read.
pub(super) fn check_own_practices(
    before: &OrgDefinition,
    after: &OrgDefinition,
    d: &AgentDelegation,
) -> Result<(), String> {
    // The holder's entry is the same in both versions (`check_agent_change` refuses one that changes it), so its unit
    // is read once; the units around it and the teams' parties may change, so they are read in both.
    let holder_unit = before
        .agents()
        .iter()
        .find(|one| one.id == d.agent)
        .and_then(|one| one.unit.clone());
    let is_in = |definition: &OrgDefinition, team: &Id| {
        let names_holder = definition
            .team_parties(team)
            .is_some_and(|parties| parties.participants.values().any(|one| one == &d.agent));
        let holds_unit = holder_unit
            .as_ref()
            .is_some_and(|unit| subtree(definition, team).contains(unit));
        names_holder || holds_unit
    };
    let changed = before
        .units
        .iter()
        .chain(&after.units)
        .map(|unit| &unit.id)
        .filter(|team| before.team_practices(team) != after.team_practices(team))
        .find(|team| is_in(before, team) || is_in(after, team));
    match changed {
        Some(team) => Err(format!(
            "a version signed by an agent's key does not change the practices of team {team}, which its holder is in"
        )),
        None => Ok(()),
    }
}
