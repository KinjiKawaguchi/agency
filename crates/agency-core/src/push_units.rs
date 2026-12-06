//! The notices of an agent's versions: the owner is told when an agent's unit key signed a version of an org the owner is
//! the root of and the root's node took it (docs/protocol.md, "An agent-held delegation" and "Push notifications"). They
//! are worked out from the history, by the rule that a unit is told of once an hour: the first version of a unit in an
//! hour is pushed, later ones of that hour are in the history only, and a version that removes something is told apart
//! from the others of the hour. The words are the node's own, written from the difference, never the agent's `note`.
use crate::audit::recent_agent_entries;
use crate::node::Node;
use crate::notice::{Notice, NoticeKind};
use crate::push::Candidate;
use agency_proto::clock::Duration;
use agency_proto::history::HistoryEntry;
use agency_proto::OrgDefinition;
use std::collections::BTreeSet;

/// How many of an org's newest versions are looked at, and how long back: a version older than either is never news.
pub(crate) const VERSIONS_CONSIDERED: u64 = 200;
pub(crate) const WITHIN_HOURS: i64 = 24;

/// The most changes a notice names; the rest are counted.
const MOST_NAMED: usize = 3;

/// The hour a version was signed in, as the key of a group: `2026-12-06T09`.
fn hour_of(at: &str) -> Option<&str> {
    let hour = at.get(..13)?;
    hour.as_bytes().get(10).filter(|byte| **byte == b'T')?;
    Some(hour)
}

/// Whether a version's words say it removes something.
fn is_removal(changes: &[String]) -> bool {
    changes.iter().any(|one| one.starts_with("remove "))
}

/// The first changes in words, and how many more there are.
fn what(changes: &[String]) -> String {
    let named: Vec<&str> = changes
        .iter()
        .take(MOST_NAMED)
        .map(String::as_str)
        .collect();
    let mut words = named.join("; ");
    if changes.len() > MOST_NAMED {
        words.push_str(&format!("; and {} more", changes.len() - MOST_NAMED));
    }
    words
}

fn label_of(definition: &OrgDefinition, agent: &agency_proto::Id) -> Option<String> {
    definition
        .agents()
        .iter()
        .find(|one| &one.id == agent)
        .map(|one| one.label.clone())
}

fn candidate(
    definition: &OrgDefinition,
    entry: &HistoryEntry,
    is_hidden: bool,
) -> Option<Candidate> {
    let (unit, agent, at) = (
        entry.unit.as_ref()?,
        entry.agent.as_ref()?,
        entry.at.as_deref()?,
    );
    let is_removal = is_removal(&entry.changes);
    let key = format!(
        "unit/{}/{unit}/{}/{}",
        definition.org,
        hour_of(at)?,
        if is_removal { "remove" } else { "change" }
    );
    Some(Candidate {
        key,
        notice: Notice {
            kind: NoticeKind::Unit {
                org: definition.org.clone(),
                unit: unit.clone(),
                agent: agent.clone(),
                label: (!is_hidden).then(|| label_of(definition, agent)).flatten(),
                what: (!is_hidden && !entry.changes.is_empty()).then(|| what(&entry.changes)),
                is_removal,
            },
            badge: 0,
        },
    })
}

/// The agents' versions of the orgs this node's account is the root of, by the key of their unit, hour and kind: the first
/// of each group.
pub(crate) fn unit_candidates(node: &Node, is_hidden: bool) -> Vec<Candidate> {
    let account = node.account();
    let since = node.now() - Duration::hours(WITHIN_HOURS);
    let mut told = BTreeSet::new();
    let mut found = vec![];
    for doc in node
        .store()
        .orgs()
        .into_iter()
        .filter(|doc| doc.body.root.account == account)
    {
        let Ok(entries) = recent_agent_entries(node, &doc.body.org, VERSIONS_CONSIDERED, since)
        else {
            continue;
        };
        for entry in entries {
            if let Some(one) = candidate(&doc.body, &entry, is_hidden) {
                if told.insert(one.key.clone()) {
                    found.push(one);
                }
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(items: &[&str]) -> Vec<String> {
        items.iter().map(|one| (*one).to_owned()).collect()
    }

    #[test]
    fn an_hour_is_the_first_thirteen_characters_of_a_time_and_nothing_else_is() {
        assert_eq!(hour_of("2026-12-06T09:41:07Z"), Some("2026-12-06T09"));
        assert_eq!(hour_of("2026-12-06 09:41:07Z"), None, "not a time");
        assert_eq!(hour_of("2026-12-06"), None, "no hour");
        assert_eq!(hour_of(""), None);
    }

    #[test]
    fn a_version_removes_when_one_of_its_changes_does() {
        assert!(is_removal(&words(&["add agent x", "remove agent y"])));
        assert!(!is_removal(&words(&["add agent x", "rename unit z"])));
        assert!(!is_removal(&[]));
    }

    #[test]
    fn the_first_three_changes_are_named_and_the_rest_counted() {
        assert_eq!(what(&words(&["a", "b", "c"])), "a; b; c");
        assert_eq!(what(&words(&["a", "b", "c", "d"])), "a; b; c; and 1 more");
        assert_eq!(
            what(&words(&["a", "b", "c", "d", "e", "f"])),
            "a; b; c; and 3 more"
        );
    }
}
