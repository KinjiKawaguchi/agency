//! The short words for a machine's prompt. The device still gets every field in the draft's canonical lines.
use crate::agent_unit_keys::AgentDelegation;
use crate::org::OrgDefinition;

pub(super) fn changes(before: &[AgentDelegation], after: &[AgentDelegation]) -> Vec<String> {
    let mut words = Vec::new();
    for old in before {
        let current = after
            .iter()
            .find(|new| new.unit == old.unit && new.agent == old.agent);
        match current {
            None => words.push(format!(
                "remove agent delegation: unit {}, holder {}",
                old.unit, old.agent
            )),
            Some(new) if new != old => {
                let verb = if widens(old, new) { "widen" } else { "change" };
                words.push(format!(
                    "{verb} agent delegation: unit {}, holder {}",
                    new.unit, new.agent
                ));
            }
            Some(_) => {}
        }
    }
    for new in after {
        if !before
            .iter()
            .any(|old| old.unit == new.unit && old.agent == new.agent)
        {
            words.push(format!(
                "add agent delegation: unit {}, holder {}",
                new.unit, new.agent
            ));
        }
    }
    words
}

fn widens(old: &AgentDelegation, new: &AgentDelegation) -> bool {
    let permits_more =
        |was: Option<u32>, is: Option<u32>| was.is_some_and(|was| is.is_none_or(|is| is > was));
    let old_end = old.until.as_deref().and_then(crate::clock::parse);
    let new_end = new.until.as_deref().and_then(crate::clock::parse);
    (!old.whole_subtree
        && (new.whole_subtree
            || new.units.iter().any(|unit| !old.units.contains(unit))
            || new.agents.iter().any(|agent| !old.agents.contains(agent))))
        || new
            .externals
            .iter()
            .any(|party| !old.externals.contains(party))
        || new.weekly_budget_ceiling_usd > old.weekly_budget_ceiling_usd
        || permits_more(old.per_hour, new.per_hour)
        || permits_more(old.per_day, new.per_day)
        || permits_more(old.removals_per_version, new.removals_per_version)
        || permits_more(old.removals_per_hour, new.removals_per_hour)
        || old_end.is_some_and(|was| new_end.is_none_or(|is| is > was))
}

/// Revoked keys already named by a delegation can be named by their unit and holder. Other keys keep their full line.
pub(super) fn revocations(before: &OrgDefinition, after: &OrgDefinition) -> Vec<String> {
    if before
        .revoked
        .iter()
        .any(|key| !after.revoked.contains(key))
    {
        return vec![];
    }
    after
        .revoked
        .iter()
        .filter(|key| !before.revoked.contains(key))
        .map(|key| {
            let one = before
                .root
                .agent_delegations
                .iter()
                .find(|one| &one.public_key == key)?;
            Some(format!(
                "revoke agent key: unit {}, holder {}",
                one.unit, one.agent
            ))
        })
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AccountKey, Id};

    #[test]
    fn a_delegation_line_names_both_ids_even_at_their_full_length() {
        let unit = Id::parse(&"u".repeat(40)).unwrap();
        let holder = Id::parse(&"a".repeat(40)).unwrap();
        let delegated = AgentDelegation::new(
            unit.clone(),
            holder.clone(),
            AccountKey::from_seed([4; 32]).public(),
        );
        let widened = delegated.clone().with_ceiling(100);
        for (lines, verb) in [
            (changes(&[], std::slice::from_ref(&delegated)), "add"),
            (changes(std::slice::from_ref(&delegated), &[]), "remove"),
            (changes(&[delegated], &[widened]), "widen"),
        ] {
            assert_eq!(
                lines,
                [format!(
                    "{verb} agent delegation: unit {unit}, holder {holder}"
                )]
            );
            assert!(lines[0].len() <= 120);
        }
    }
}
