//! The keys units are delegated to for agents (`root.agentDelegations`, agency#2024), in words: the unit, the agent,
//! what the key reaches, and the pairing code of a key that is set or replaced, so that the owner sees which key it is.
use super::root::{counted, of_unit};
use super::says::Says;
use super::{added, change, changed, removed, Change};
use agency_proto::agent_unit_keys::{AgentDelegation, DelegationTerms};
use agency_proto::history::ChangeSubject;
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
    /// What a new key says of it; nothing where another term says it.
    of_new: Option<String>,
    /// What a change of it says.
    of_change: String,
}

impl Term {
    fn said(value: Value, words: String) -> Self {
        Self {
            value,
            of_new: Some(words.clone()),
            of_change: words,
        }
    }
}

/// The four limits. A new key that has none of them says so once.
fn limit_terms(limits: [(Option<u32>, &str, &str); 4]) -> Vec<Term> {
    let has_none = limits.iter().all(|(most, _, _)| most.is_none());
    let mut terms: Vec<Term> = limits
        .map(|(most, what, span)| Term::said(json!(most), limit(most, what, span)))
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
/// compile here until it has words.
fn terms_of(one: &AgentDelegation) -> Vec<Term> {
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
    let under_value = json!(under);
    let under = under.map(|under| format!("under unit {under}"));
    let mut terms = vec![
        Term {
            value: json!(public_key),
            of_new: Some(format!("pairing code {code}")),
            of_change: format!("a new key (pairing code {code})"),
        },
        Term {
            value: under_value,
            of_change: under
                .clone()
                .unwrap_or_else(|| "under no other key".to_owned()),
            of_new: under,
        },
        Term::said(
            json!([whole_subtree, units, agents]),
            format!("reaching {}", reach_of(whole_subtree, units, agents)),
        ),
        Term::said(
            json!(externals),
            listed("external parties", externals)
                .unwrap_or_else(|| "no external parties".to_owned()),
        ),
        Term::said(
            json!(weekly_budget_ceiling_usd),
            format!("weekly budgets up to {weekly_budget_ceiling_usd} USD"),
        ),
        Term::said(
            json!(until),
            until.map_or_else(
                || "with no end".to_owned(),
                |until| format!("until {}", printable(until)),
            ),
        ),
    ];
    terms.extend(limit_terms([
        (per_hour, "version", "an hour"),
        (per_day, "version", "a day"),
        (removals_per_version, "removal", "a version"),
        (removals_per_hour, "removal", "an hour"),
    ]));
    terms
}

/// What a new delegation gives and where it stops.
fn new_terms(one: &AgentDelegation) -> String {
    let said: Vec<String> = terms_of(one)
        .into_iter()
        .filter_map(|term| term.of_new)
        .collect();
    said.join(", ")
}

/// What differs between two delegations of one unit to one agent.
fn difference(was: &AgentDelegation, now: &AgentDelegation) -> String {
    let said: Vec<String> = terms_of(was)
        .into_iter()
        .zip(terms_of(now))
        .filter(|(was, now)| was.value != now.value)
        .map(|(_, now)| now.of_change)
        .collect();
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
                    new_terms(one)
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
        let fields = of_unit(fields, after, unit);
        let says = Says::SentenceOnly("it names the agent and the key's terms");
        changes.push(change(AGENT_KEY, fields, says, words));
    }
    for one in old {
        if !new.iter().any(|kept| same(kept, one)) {
            let fields = of_unit(removed(ChangeSubject::UnitKey), before, &one.unit);
            let words = format!(
                "remove the key of unit {} for agent {}",
                one.unit, one.agent
            );
            let says = Says::SentenceOnly("it names the agent");
            changes.push(change(AGENT_KEY, fields, says, words));
        }
    }
}
