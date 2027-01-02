//! The keys units are delegated to for agents (`root.agentDelegations`, agency#2024), in words: the unit, the agent,
//! what the key reaches, and the pairing code of a key that is set or replaced, so that the owner sees which key it is.
use super::root::{counted, of_unit};
use super::says::{agent_of, agent_of_either, external_of, unit_of, Says};
use super::{added, change, changed, removed, Change};
use agency_proto::agent_unit_keys::{AgentDelegation, DelegationTerms};
use agency_proto::history::{ChangeOutcome, ChangeSubject, KeyBound, KeyReach, KeyTerm, NamedId};
use agency_proto::org::printable;
use agency_proto::{Id, OrgDefinition};
use serde_json::{json, Value};

/// The kind of a change to a key a unit is delegated to for an agent.
const AGENT_KEY: &str = "agent key";

fn listed(what: &str, ids: &[Id]) -> Option<String> {
    let names: Vec<&str> = ids.iter().map(Id::as_str).collect();
    (!names.is_empty()).then(|| format!("{what} {}", names.join(" and ")))
}

/// The units and agents in reach. The whole subtree does not stand for what is listed beside it.
fn reach_of(whole_subtree: bool, units: &[Id], agents: &[Id]) -> String {
    let parts: Vec<String> = [
        whole_subtree.then(|| "the whole subtree".to_owned()),
        listed("units", units),
        listed("agents", agents),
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

/// A limit of a key, or that it has none.
fn limit(most: Option<u32>, what: &str, span: &str) -> String {
    match most {
        Some(most) => format!("at most {} {span}", counted(most, what)),
        None => format!("no limit on {what}s {span}"),
    }
}

/// One term of a delegation in words.
struct Term {
    /// What two delegations are compared by: two terms that differ may read alike, as two pairing codes may.
    value: Value,
    /// The same as a field of the change.
    field: KeyTerm,
    /// What a new key says of it; nothing where another term says it.
    of_new: Option<String>,
    /// What a change of it says.
    of_change: String,
}

impl Term {
    fn said(value: Value, field: KeyTerm, words: String) -> Self {
        Self {
            value,
            field,
            of_new: Some(words.clone()),
            of_change: words,
        }
    }
}

/// One of the four limits: the most of it, the field that says it, the bound a key without it lacks, and its words.
type Limit = (
    Option<u32>,
    fn(u32) -> KeyTerm,
    KeyBound,
    &'static str,
    &'static str,
);

/// The four limits. A new key that has none of them says so once.
fn limit_terms(limits: [Limit; 4]) -> Vec<Term> {
    let has_none = limits.iter().all(|(most, ..)| most.is_none());
    let mut terms: Vec<Term> = limits
        .map(|(most, term, bound, what, span)| {
            let field = most.map_or(KeyTerm::Without(bound), term);
            Term::said(json!(most), field, limit(most, what, span))
        })
        .into();
    if has_none {
        for term in &mut terms {
            term.of_new = None;
        }
        terms[0].of_new = Some("no limits on versions or removals".to_owned());
    }
    terms
}

/// Each term of a delegation: what it gives, and that it gives none of it. The list and its order are fixed, so two
/// delegations are compared term by term. The terms are taken apart whole: one added to the delegation does not
/// compile here until it has words. `definition` is the version it stands in, which names what it reaches.
fn terms_of(definition: &OrgDefinition, one: &AgentDelegation) -> Vec<Term> {
    let DelegationTerms {
        public_key,
        under,
        whole_subtree,
        units,
        agents,
        externals,
        until,
        weekly_budget_ceiling_usd,
        per_hour,
        per_day,
        removals_per_version,
        removals_per_hour,
    } = one.terms();
    let code = public_key.pairing_code();
    let named = |ids: &[Id], name: fn(&OrgDefinition, &Id) -> NamedId| -> Vec<NamedId> {
        ids.iter().map(|id| name(definition, id)).collect()
    };
    let under_field = under.map_or(KeyTerm::Without(KeyBound::Under), |under| {
        KeyTerm::Under(unit_of(definition, under))
    });
    let under_value = json!(under);
    let under = under.map(|under| format!("under unit {under}"));
    let mut terms = vec![
        Term {
            value: json!(public_key),
            field: KeyTerm::PairingCode(code.clone()),
            of_new: Some(format!("pairing code {code}")),
            of_change: format!("a new key (pairing code {code})"),
        },
        Term {
            value: under_value,
            field: under_field,
            of_change: under
                .clone()
                .unwrap_or_else(|| "under no other key".to_owned()),
            of_new: under,
        },
        Term::said(
            json!([whole_subtree, units, agents]),
            KeyTerm::Reach(KeyReach {
                whole_subtree,
                units: named(units, unit_of),
                agents: named(agents, agent_of),
            }),
            format!("reaching {}", reach_of(whole_subtree, units, agents)),
        ),
        Term::said(
            json!(externals),
            KeyTerm::Externals(named(externals, external_of)),
            listed("external parties", externals)
                .unwrap_or_else(|| "no external parties".to_owned()),
        ),
        Term::said(
            json!(weekly_budget_ceiling_usd),
            KeyTerm::WeeklyBudgetsUsd(weekly_budget_ceiling_usd),
            format!("weekly budgets up to {weekly_budget_ceiling_usd} USD"),
        ),
        Term::said(
            json!(until),
            until.map_or(KeyTerm::Without(KeyBound::Until), |until| {
                KeyTerm::Until(printable(until))
            }),
            until.map_or_else(
                || "with no end".to_owned(),
                |until| format!("until {}", printable(until)),
            ),
        ),
    ];
    terms.extend(limit_terms([
        (
            per_hour,
            KeyTerm::VersionsPerHour,
            KeyBound::VersionsPerHour,
            "version",
            "an hour",
        ),
        (
            per_day,
            KeyTerm::VersionsPerDay,
            KeyBound::VersionsPerDay,
            "version",
            "a day",
        ),
        (
            removals_per_version,
            KeyTerm::RemovalsPerVersion,
            KeyBound::RemovalsPerVersion,
            "removal",
            "a version",
        ),
        (
            removals_per_hour,
            KeyTerm::RemovalsPerHour,
            KeyBound::RemovalsPerHour,
            "removal",
            "an hour",
        ),
    ]));
    terms
}

/// What a new delegation of `after` gives and where it stops: its words, and every term.
fn new_terms(after: &OrgDefinition, one: &AgentDelegation) -> (String, Vec<KeyTerm>) {
    let terms = terms_of(after, one);
    let said: Vec<&str> = terms
        .iter()
        .filter_map(|term| term.of_new.as_deref())
        .collect();
    let words = said.join(", ");
    (words, terms.into_iter().map(|term| term.field).collect())
}

/// What differs between two delegations of one unit to one agent, `now` in `after`.
fn difference(
    after: &OrgDefinition,
    was: &AgentDelegation,
    now: &AgentDelegation,
) -> (String, Vec<KeyTerm>) {
    let (said, terms): (Vec<String>, Vec<KeyTerm>) = terms_of(after, was)
        .into_iter()
        .zip(terms_of(after, now))
        .filter(|(was, now)| was.value != now.value)
        .map(|(_, now)| (now.of_change, now.field))
        .unzip();
    (said.join(", "), terms)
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
        let (fields, words, terms) = match old.iter().find(|was| same(was, one)) {
            None => {
                let (said, terms) = new_terms(after, one);
                let words = format!("set a key of unit {unit} for agent {agent} ({said})");
                (added(ChangeSubject::UnitKey), words, terms)
            }
            Some(was) if was != one => {
                let (said, terms) = difference(after, was, one);
                let words = format!("change the key of unit {unit} for agent {agent}: {said}");
                (changed(ChangeSubject::UnitKey), words, terms)
            }
            Some(_) => continue,
        };
        let fields = of_unit(fields, after, unit).with_agent(agent_of(after, agent));
        let says = Says::Value(ChangeOutcome::KeyTerms(terms));
        changes.push(change(AGENT_KEY, fields, says, words));
    }
    for one in old {
        if !new.iter().any(|kept| same(kept, one)) {
            let fields = of_unit(removed(ChangeSubject::UnitKey), before, &one.unit)
                .with_agent(agent_of_either([before, after], &one.agent));
            let words = format!(
                "remove the key of unit {} for agent {}",
                one.unit, one.agent
            );
            changes.push(change(AGENT_KEY, fields, Says::InFields, words));
        }
    }
}
