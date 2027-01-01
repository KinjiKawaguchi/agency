//! The notices of an agent's versions: the owner is told when an agent's unit key signed a version of an org the owner is
//! the root of and the root's node took it (docs/protocol.md, "An agent-held delegation" and "Push notifications"). They
//! are worked out from the history, by the rule that a unit is told of once an hour: the first version of a unit in an
//! hour is pushed, later ones of that hour are in the history only, and a version that removes something is told apart
//! from the others of the hour. The words are the node's own, written from the difference, never the agent's `note`.
use crate::audit::recent_agent_entries;
use crate::change_words::{place_in_a_list, AFTER_THE_LEADING};
use crate::error::Result;
use crate::node::Node;
use crate::notice::{Notice, NoticeKind};
use crate::push::Candidate;
use agency_proto::clock::Duration;
use agency_proto::history::{HistoryChange, HistoryEntry};
use agency_proto::OrgDefinition;
use std::collections::BTreeSet;
use told::told;

mod told;

/// How many of an org's newest versions are looked at, and how long back: a version older than either is never news.
pub(crate) const VERSIONS_CONSIDERED: u64 = 200;
pub(crate) const WITHIN_HOURS: i64 = 24;

/// The most changes a notice names beside those that lead; the rest are counted.
const MOST_NAMED: usize = 3;
/// The most octets of changes a notice names: what every push carries beside its title and the facts it is opened
/// with. What leads comes first, so it is what a notice of more than that keeps.
const MOST_OCTETS: usize = 750;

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

/// What a notice says of each change, with its place. Several changes of one plan or one KPI are said in the same words:
/// once, at the first place any of them has.
fn placed(changes: &[String], details: &[HistoryChange]) -> Vec<(u8, String)> {
    let mut found: Vec<(u8, String)> = vec![];
    for (index, words) in changes.iter().enumerate() {
        let (place, said) = match details.get(index) {
            Some(fields) => (place_in_a_list(words, fields), told(words, fields)),
            None => (AFTER_THE_LEADING, words.clone()),
        };
        match found.iter_mut().find(|(_, one)| *one == said) {
            Some((first, _)) => *first = place.min(*first),
            None => found.push((place, said)),
        }
    }
    found
}

/// Each change that leads ("What the owner is told") by name, then the first of the rest, as far as `MOST_OCTETS`
/// holds them, and how many more there are. `details` are the changes as fields, in the order of the words.
fn what(changes: &[String], details: &[HistoryChange]) -> String {
    let (mut led, rest): (Vec<_>, Vec<_>) = placed(changes, details)
        .into_iter()
        .partition(|(place, _)| *place < AFTER_THE_LEADING);
    let count = led.len() + rest.len();
    led.sort_by_key(|(place, _)| *place);
    let ordered = led.into_iter().chain(rest.into_iter().take(MOST_NAMED));
    let mut words = String::new();
    let mut named = 0;
    for (_, one) in ordered {
        let joint = if named == 0 { "" } else { "; " };
        if named > 0 && words.len() + joint.len() + one.len() > MOST_OCTETS {
            break;
        }
        words.push_str(joint);
        words.push_str(&one);
        named += 1;
    }
    // A first change longer than a push carries is cut, at a character.
    if words.len() > MOST_OCTETS {
        let mut end = MOST_OCTETS - '\u{2026}'.len_utf8();
        while !words.is_char_boundary(end) {
            end -= 1;
        }
        words.truncate(end);
        words.push('\u{2026}');
    }
    let counted = count - named;
    if counted > 0 {
        words.push_str(&format!("; and {counted} more"));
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
                what: (!is_hidden && !entry.changes.is_empty()).then(|| {
                    what(
                        &entry.changes,
                        entry.change_details.as_deref().unwrap_or_default(),
                    )
                }),
                is_removal,
            },
            badge: 0,
        },
    })
}

/// The agents' versions of the orgs this node's account is the root of, by the key of their unit, hour and kind: the first
/// of each group.
pub(crate) fn unit_candidates(node: &Node, is_hidden: bool) -> Result<Vec<Candidate>> {
    let account = node.account();
    let since = node.now() - Duration::hours(WITHIN_HOURS);
    let mut told = BTreeSet::new();
    let mut found = vec![];
    for doc in node
        .store()
        .read_orgs()?
        .into_iter()
        .filter(|doc| doc.body.root.account == account)
    {
        for entry in recent_agent_entries(node, &doc.body.org, VERSIONS_CONSIDERED, since)? {
            if let Some(one) = candidate(&doc.body, &entry, is_hidden) {
                if told.insert(one.key.clone()) {
                    found.push(one);
                }
            }
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change_words::UNNAMED_WORDS;
    use agency_proto::history::{ChangeKind, ChangeSubject};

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
        assert_eq!(what(&words(&["a", "b", "c"]), &[]), "a; b; c");
        assert_eq!(
            what(&words(&["a", "b", "c", "d"]), &[]),
            "a; b; c; and 1 more"
        );
        assert_eq!(
            what(&words(&["a", "b", "c", "d", "e", "f"]), &[]),
            "a; b; c; and 3 more"
        );
    }

    #[test]
    fn what_leads_is_named_however_many_other_changes_stand_before_it() {
        let of = |kind, about| HistoryChange::new(kind, about);
        let plain = of(ChangeKind::Changed, ChangeSubject::Department);
        let changes = words(&[
            "a",
            "b",
            "c",
            "d",
            "remove agent x",
            "change the node",
            UNNAMED_WORDS,
        ]);
        let mut details = vec![plain; 4];
        details.push(of(ChangeKind::Removed, ChangeSubject::Agent));
        details.push(of(ChangeKind::Changed, ChangeSubject::Node));
        details.push(of(ChangeKind::Changed, ChangeSubject::Org));
        assert_eq!(
            what(&changes, &details),
            format!("{UNNAMED_WORDS}; change the node; remove agent x; a; b; c; and 1 more")
        );
    }

    #[test]
    fn a_notice_holds_what_a_push_carries_and_counts_the_rest() {
        let removed = HistoryChange::new(ChangeKind::Removed, ChangeSubject::Agent);
        let long = "x".repeat(MOST_OCTETS / 2 - 1);
        let second = format!("y{}", &long[1..]);
        let changes = vec![long.clone(), second.clone(), format!("z{}", &long[1..])];
        let details = vec![removed; 3];
        assert_eq!(
            what(&changes, &details),
            format!("{long}; {second}; and 1 more")
        );
        // Three octets a character, so that the cut falls between two.
        let one = "あ".repeat(MOST_OCTETS);
        let said = what(std::slice::from_ref(&one), &details);
        assert!(
            said.len() <= MOST_OCTETS && said.ends_with('\u{2026}'),
            "{said}"
        );
        assert!(said.trim_end_matches('\u{2026}').chars().all(|c| c == 'あ'));
    }

    #[test]
    fn a_change_too_long_for_a_push_is_cut_at_the_last_character_that_fits() {
        let cut = |one: String| what(std::slice::from_ref(&one), &[]);
        let kept = |count: usize| "あ".repeat(count) + "\u{2026}";
        assert_eq!(cut("あ".repeat(MOST_OCTETS)), kept(249));
        let offset = "a".to_owned() + &"あ".repeat(MOST_OCTETS);
        assert_eq!(cut(offset), "a".to_owned() + &kept(248));
    }
}
