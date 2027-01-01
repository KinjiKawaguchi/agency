//! The sentences of a unit's key, a person's and an agent's, written from its terms alone.
use super::super::complete_tests::{delegation, key};
use agency_proto::history::{ChangeKind, HistoryChange, KeyBound, KeyReach, KeyTerm, NamedId};
use serde_json::{json, Value};

fn ids(named: &[NamedId]) -> String {
    let ids: Vec<&str> = named.iter().map(|one| one.id.as_str()).collect();
    ids.join(" and ")
}

fn many(count: u32, what: &str) -> String {
    format!("{count} {what}{}", if count == 1 { "" } else { "s" })
}

fn reach(reach: &KeyReach) -> String {
    let mut parts = vec![];
    if reach.whole_subtree {
        parts.push("the whole subtree".to_owned());
    }
    if !reach.units.is_empty() {
        parts.push(format!("units {}", ids(&reach.units)));
    }
    if !reach.agents.is_empty() {
        parts.push(format!("agents {}", ids(&reach.agents)));
    }
    if parts.is_empty() {
        return "reaching nothing below the unit".into();
    }
    format!("reaching {}", parts.join(", "))
}

fn is_limit(bound: KeyBound) -> bool {
    match bound {
        KeyBound::Under | KeyBound::Until => false,
        KeyBound::VersionsPerHour
        | KeyBound::VersionsPerDay
        | KeyBound::RemovalsPerVersion
        | KeyBound::RemovalsPerHour => true,
    }
}

fn without(bound: KeyBound) -> &'static str {
    match bound {
        KeyBound::Under => "under no other key",
        KeyBound::Until => "with no end",
        KeyBound::VersionsPerHour => "no limit on versions an hour",
        KeyBound::VersionsPerDay => "no limit on versions a day",
        KeyBound::RemovalsPerVersion => "no limit on removals a version",
        KeyBound::RemovalsPerHour => "no limit on removals an hour",
    }
}

fn words(term: &KeyTerm) -> String {
    match term {
        KeyTerm::Account(account) => format!("for {account}"),
        KeyTerm::PairingCode(code) => format!("pairing code {code}"),
        KeyTerm::MostUnits(most) => format!("at most {} below it", many(*most, "unit")),
        KeyTerm::MostAgents(most) => format!("at most {} in it", many(*most, "agent")),
        KeyTerm::Under(unit) => format!("under unit {}", unit.id),
        KeyTerm::Reach(of) => reach(of),
        KeyTerm::Externals(none) if none.is_empty() => "no external parties".into(),
        KeyTerm::Externals(parties) => format!("external parties {}", ids(parties)),
        KeyTerm::WeeklyBudgetsUsd(usd) => format!("weekly budgets up to {usd} USD"),
        KeyTerm::Until(at) => format!("until {at}"),
        KeyTerm::VersionsPerHour(most) => format!("at most {} an hour", many(*most, "version")),
        KeyTerm::VersionsPerDay(most) => format!("at most {} a day", many(*most, "version")),
        KeyTerm::RemovalsPerVersion(most) => {
            format!("at most {} a version", many(*most, "removal"))
        }
        KeyTerm::RemovalsPerHour(most) => format!("at most {} an hour", many(*most, "removal")),
        KeyTerm::Without(bound) => without(*bound).into(),
    }
}

/// The terms of a new key of an agent: one that is under no other key does not say so, and one with no limit at all
/// says that once.
fn of_new(terms: &[KeyTerm]) -> Vec<String> {
    let lacks = |term: &KeyTerm| matches!(term, KeyTerm::Without(bound) if is_limit(*bound));
    let has_no_limit = terms.iter().filter(|term| lacks(term)).count() == 4;
    let mut said: Vec<String> = terms
        .iter()
        .filter(|term| **term != KeyTerm::Without(KeyBound::Under))
        .filter(|term| !(has_no_limit && lacks(term)))
        .map(words)
        .collect();
    if has_no_limit {
        said.push("no limits on versions or removals".into());
    }
    said
}

pub(super) fn sentence(fields: &HistoryChange, terms: &[KeyTerm]) -> String {
    let unit = fields.id.as_deref().unwrap_or("?");
    let Some(agent) = &fields.agent else {
        let said: Vec<String> = terms.iter().map(words).collect();
        let (account, rest) = said.split_first().expect("a person's key has its account");
        return format!("set the key of unit {unit} {account} ({})", rest.join(", "));
    };
    let agent = &agent.id;
    if fields.kind == ChangeKind::Added {
        let said = of_new(terms).join(", ");
        return format!("set a key of unit {unit} for agent {agent} ({said})");
    }
    let of_change = |term: &KeyTerm| match term {
        KeyTerm::PairingCode(_) => format!("a new key ({})", words(term)),
        _ => words(term),
    };
    let said: Vec<String> = terms.iter().map(of_change).collect();
    format!(
        "change the key of unit {unit} for agent {agent}: {}",
        said.join(", ")
    )
}

/// Each term of a key, set on the key of `dev` for scout, then keys that come and go. The last one takes the agents'
/// keys away, so it stands after those that change one.
pub(super) fn changes() -> Vec<(&'static str, &'static str, Value)> {
    let of_scout = "/root/agentDelegations/0";
    let person = |units: u32, agents: u32| json!([{ "unit": "dev", "account": "bob", "publicKey": key(20), "units": units, "agents": agents }]);
    let mut limited = delegation();
    limited["unit"] = json!("qa");
    limited["perDay"] = json!(1);
    limited["under"] = json!("dev");
    let mut free = delegation();
    free["unit"] = json!("ops");
    vec![
        (of_scout, "publicKey", key(21)),
        (of_scout, "under", json!("ops")),
        (of_scout, "agents", json!(["scout", "gone"])),
        (of_scout, "weeklyBudgetCeilingUsd", json!(50)),
        (of_scout, "perDay", json!(1)),
        (of_scout, "removalsPerVersion", json!(2)),
        (of_scout, "removalsPerHour", json!(1)),
        ("/root", "delegations", person(1, 3)),
        ("/root", "delegations", person(2, 1)),
        ("/root", "agentDelegations", json!([limited, free])),
        ("/root", "agentDelegations", Value::Null),
    ]
}
