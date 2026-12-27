//! The keys units are delegated to for agents (`root.agentDelegations`, agency#2024), in words: the unit, the agent,
//! what the key reaches, and the pairing code of a key that is set or replaced, so that the owner sees which key it is.
use super::root::of_unit;
use super::{added, change, changed, removed, Change};
use agency_proto::agent_unit_keys::AgentDelegation;
use agency_proto::history::ChangeSubject;
use agency_proto::org::printable;
use agency_proto::{Id, OrgDefinition};

/// The kind of a change to a key a unit is delegated to for an agent.
const AGENT_KEY: &str = "agent key";

fn listed(what: &str, ids: &[Id]) -> Option<String> {
    let names: Vec<&str> = ids.iter().map(Id::as_str).collect();
    (!names.is_empty()).then(|| format!("{what} {}", names.join(" and ")))
}

fn reach_of(one: &AgentDelegation) -> String {
    if one.whole_subtree {
        return "the whole subtree".to_owned();
    }
    let parts: Vec<String> = [
        listed("units", &one.units),
        listed("agents", &one.agents),
        listed("external parties", &one.externals),
    ]
    .into_iter()
    .flatten()
    .collect();
    if parts.is_empty() {
        "nothing below the unit".to_owned()
    } else {
        parts.join(", ")
    }
}

/// What a new delegation gives: the key's code, what it is below, what it reaches, and where it stops.
fn terms(one: &AgentDelegation) -> String {
    let mut terms = vec![format!("pairing code {}", one.public_key.pairing_code())];
    if let Some(under) = &one.under {
        terms.push(format!("under unit {under}"));
    }
    terms.push(format!("reaching {}", reach_of(one)));
    terms.push(format!(
        "weekly budgets up to {} USD",
        one.weekly_budget_ceiling_usd
    ));
    if let Some(until) = &one.until {
        terms.push(format!("until {}", printable(until)));
    }
    terms.join(", ")
}

/// What differs between two delegations of one unit to one agent.
fn difference(was: &AgentDelegation, now: &AgentDelegation) -> String {
    let mut said = Vec::new();
    if was.public_key != now.public_key {
        said.push(format!(
            "a new key (pairing code {})",
            now.public_key.pairing_code()
        ));
    }
    if was.under != now.under {
        said.push(now.under.as_ref().map_or_else(
            || "under no other key".to_owned(),
            |under| format!("under unit {under}"),
        ));
    }
    if (was.whole_subtree, &was.units, &was.agents, &was.externals)
        != (now.whole_subtree, &now.units, &now.agents, &now.externals)
    {
        said.push(format!("reaching {}", reach_of(now)));
    }
    if was.weekly_budget_ceiling_usd != now.weekly_budget_ceiling_usd {
        said.push(format!(
            "weekly budgets up to {} USD",
            now.weekly_budget_ceiling_usd
        ));
    }
    if was.until != now.until {
        said.push(now.until.as_ref().map_or_else(
            || "with no end".to_owned(),
            |until| format!("until {}", printable(until)),
        ));
    }
    let limits = |one: &AgentDelegation| {
        [
            one.per_hour,
            one.per_day,
            one.removals_per_version,
            one.removals_per_hour,
        ]
    };
    if limits(was) != limits(now) {
        said.push("other limits".to_owned());
    }
    // Whatever else differs, a term added later too, is still a change of the key's terms.
    if said.is_empty() {
        said.push("other terms".to_owned());
    }
    said.join(", ")
}

pub(super) fn agent_key_changes(
    before: &OrgDefinition,
    after: &OrgDefinition,
    changes: &mut Vec<Change>,
) {
    let (old, new) = (
        &before.root.agent_delegations,
        &after.root.agent_delegations,
    );
    let same = |one: &AgentDelegation, other: &AgentDelegation| {
        one.unit == other.unit && one.agent == other.agent
    };
    for one in new {
        let (unit, agent) = (&one.unit, &one.agent);
        let (fields, words) = match old.iter().find(|was| same(was, one)) {
            None => (
                added(ChangeSubject::UnitKey),
                format!(
                    "set a key of unit {unit} for agent {agent} ({})",
                    terms(one)
                ),
            ),
            Some(was) if was != one => (
                changed(ChangeSubject::UnitKey),
                format!(
                    "change the key of unit {unit} for agent {agent}: {}",
                    difference(was, one)
                ),
            ),
            Some(_) => continue,
        };
        changes.push(change(AGENT_KEY, of_unit(fields, after, unit), words));
    }
    for one in old {
        if !new.iter().any(|kept| same(kept, one)) {
            let fields = of_unit(removed(ChangeSubject::UnitKey), before, &one.unit);
            let words = format!(
                "remove the key of unit {} for agent {}",
                one.unit, one.agent
            );
            changes.push(change(AGENT_KEY, fields, words));
        }
    }
}
