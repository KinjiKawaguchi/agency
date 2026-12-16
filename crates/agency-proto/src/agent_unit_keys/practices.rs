//! A team's practices go into the prompt of every agent of the team (`units[].team.practices`, agency#4633), so a key
//! that could write the practices of a team its holder is in would write words into its own prompt, as a brief would.
//! The holder's own entry is compared whole by `check_agent_change`; this is the same rule for the practices around it.
use super::AgentDelegation;
use crate::org::OrgDefinition;
use crate::unit_keys::subtree;

/// In a version an agent's key signs, the practices of every team the holder is in, in the version before or in this
/// one, are as they were. The holder is in a team when its unit is the team's unit or below it, as a team's
/// participants are; a move of the holder's unit or of a unit above it does not open a way round the rule, since where
/// each team reaches is read in both versions. A holder in no unit is in no team.
pub(super) fn check_own_practices(
    before: &OrgDefinition,
    after: &OrgDefinition,
    d: &AgentDelegation,
) -> Result<(), String> {
    // The holder's entry is the same in both versions (`check_agent_change` refuses one that changes it), so its unit
    // is read once; the units around it may move, so where each team reaches is read in both.
    let Some(holder_unit) = before
        .agents()
        .iter()
        .find(|one| one.id == d.agent)
        .and_then(|one| one.unit.clone())
    else {
        return Ok(());
    };
    let is_holders_team = |team: &crate::Id| {
        [before, after]
            .iter()
            .any(|definition| subtree(definition, team).contains(&holder_unit))
    };
    let changed = before
        .units
        .iter()
        .chain(&after.units)
        .map(|unit| &unit.id)
        .filter(|team| before.team_practices(team) != after.team_practices(team))
        .find(|team| is_holders_team(team));
    match changed {
        Some(team) => Err(format!(
            "a version signed by an agent's key does not change the practices of team {team}, which its holder is in"
        )),
        None => Ok(()),
    }
}
