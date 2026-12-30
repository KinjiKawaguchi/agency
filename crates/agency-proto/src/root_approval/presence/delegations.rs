//! The short words for a machine's prompt. The device still gets every field in the draft's canonical lines.
use super::{Impact, PROMPT_LINE_CHARS};
use crate::agent_unit_keys::AgentDelegation;
use crate::org::OrgDefinition;
use crate::unit_keys::Delegation;
use crate::Id;

type Line = (Impact, String);

pub(super) fn agents(before: &[AgentDelegation], after: &[AgentDelegation]) -> Vec<Line> {
    changes(
        before,
        after,
        "agent",
        |one| (&one.unit, &one.agent),
        agent_change,
    )
}

pub(super) fn people(before: &[Delegation], after: &[Delegation]) -> Vec<Line> {
    changes(
        before,
        after,
        "person",
        |one| (&one.unit, &one.account),
        |old, new| {
            let names = (&new.unit, &new.account);
            if old.public_key != new.public_key {
                (
                    Impact::Gives,
                    named(
                        "new key for person delegation",
                        "new person key",
                        names,
                        true,
                    ),
                )
            } else if new.units > old.units || new.agents > old.agents {
                (
                    Impact::Gives,
                    named("widen person delegation", "widen person", names, true),
                )
            } else {
                (
                    Impact::Changes,
                    named("change person delegation", "change person", names, true),
                )
            }
        },
    )
}

fn changes<T: PartialEq>(
    before: &[T],
    after: &[T],
    kind: &str,
    names: impl Fn(&T) -> (&Id, &Id),
    change: impl Fn(&T, &T) -> Line,
) -> Vec<Line> {
    let mut words = Vec::new();
    for old in before {
        let current = after.iter().find(|new| names(new) == names(old));
        match current {
            None => words.push((
                Impact::Takes,
                named(
                    &format!("remove {kind} delegation"),
                    &format!("remove {kind} grant"),
                    names(old),
                    false,
                ),
            )),
            Some(new) if new != old => words.push(change(old, new)),
            Some(_) => {}
        }
    }
    for new in after {
        if !before.iter().any(|old| names(old) == names(new)) {
            words.push((
                Impact::Gives,
                named(
                    &format!("add {kind} delegation"),
                    &format!("add {kind} grant"),
                    names(new),
                    true,
                ),
            ));
        }
    }
    words
}

fn agent_change(old: &AgentDelegation, new: &AgentDelegation) -> Line {
    let new_key = old.public_key != new.public_key;
    let new_giver = old.under != new.under;
    let grows = widens(old, new);
    let (impact, full, short) = match (new_key, new_giver, grows) {
        (true, true, _) => (
            Impact::Gives,
            "new key and giver for agent delegation",
            "new key and giver",
        ),
        (true, false, _) => (
            Impact::Gives,
            "new key for agent delegation",
            "new agent key",
        ),
        (false, true, true) => (
            Impact::Gives,
            "widen and change who gives agent delegation",
            "wider, new giver",
        ),
        (false, true, false) => (
            Impact::Changes,
            "change who gives agent delegation",
            "new agent giver",
        ),
        (false, false, true) => (Impact::Gives, "widen agent delegation", "widen agent grant"),
        (false, false, false) => (Impact::Changes, "change agent delegation", "change agent"),
    };
    (impact, named(full, short, (&new.unit, &new.agent), true))
}

fn named(action: &str, short: &str, (unit, holder): (&Id, &Id), has_terms: bool) -> String {
    let terms = if has_terms { "; terms in the app" } else { "" };
    let full = format!("{action}: unit {unit}, holder {holder}{terms}");
    if full.chars().count() <= PROMPT_LINE_CHARS {
        return full;
    }
    format!("{short}: {unit} → {holder}{terms}")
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

/// Names every key that moves in or out of the revoked list.
pub(super) fn revocations(before: &OrgDefinition, after: &OrgDefinition) -> Vec<Line> {
    let mut lines = Vec::new();
    for key in &after.revoked {
        if before.revoked.contains(key) {
            continue;
        }
        let line = if let Some(one) = before
            .root
            .agent_delegations
            .iter()
            .find(|one| &one.public_key == key)
        {
            named(
                "revoke agent key",
                "revoke agent key",
                (&one.unit, &one.agent),
                false,
            )
        } else if let Some(one) = before
            .root
            .delegations
            .iter()
            .find(|one| &one.public_key == key)
        {
            named(
                "revoke person key",
                "revoke person key",
                (&one.unit, &one.account),
                false,
            )
        } else {
            format!("revoke key {}", String::from(key.clone()))
        };
        lines.push((Impact::Takes, line));
    }
    for key in &before.revoked {
        if !after.revoked.contains(key) {
            lines.push((
                Impact::Gives,
                format!("restore key {}", String::from(key.clone())),
            ));
        }
    }
    lines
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
            (agents(&[], std::slice::from_ref(&delegated)), "add"),
            (agents(std::slice::from_ref(&delegated), &[]), "remove"),
            (
                agents(std::slice::from_ref(&delegated), &[widened]),
                "widen",
            ),
        ] {
            let (_, line) = &lines[0];
            assert!(line.starts_with(verb));
            assert!(line.contains(unit.as_str()) && line.contains(holder.as_str()));
            assert!(line.chars().count() <= PROMPT_LINE_CHARS);
            assert_eq!(line.ends_with("; terms in the app"), verb != "remove");
        }
    }
}
