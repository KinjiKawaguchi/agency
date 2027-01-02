//! What a version changes, in words, for the owner's presence prompt: "acme: add member carol ("Carol")",
//! "acme: replace the key of member bob", "acme: move the root to a new key". Every kind of change the
//! version makes is named, or at least counted by kind: a prompt that leaves a change out teaches the owner
//! that it signs only what it says. A member taking a seat (or anything else into its `formerly`, which
//! moves to it what was addressed there) is always named, whatever else the version does.
use agency_proto::history::{ChangeKind, ChangeStep, ChangeSubject, HistoryChange};
use agency_proto::org::printable;
use agency_proto::OrgDefinition;

#[cfg(test)]
mod added_tests;
mod agent_keys;
#[cfg(test)]
mod complete_tests;
mod entries;
#[cfg(test)]
mod fields_tests;
#[cfg(test)]
mod held_tests;
mod kpis;
mod nodes;
#[cfg(test)]
mod one_thing_tests;
mod people;
mod places;
#[cfg(test)]
mod places_tests;
mod plans;
#[cfg(test)]
mod property_tests;
mod rank;
mod root;
mod says;
#[cfg(test)]
mod sentences_tests;
mod settings;
mod staffing;
mod teams;
#[cfg(test)]
mod terms_tests;
#[cfg(test)]
mod turned_tests;
mod units;
mod unnamed;
#[cfg(test)]
mod values_tests;
#[cfg(test)]
mod weight_tests;

pub use rank::lead_rank;
pub use rank::{AFTER_THE_LEADING, UNNAMED_RANK};
use says::Says;

/// The most changes named one by one beside those that lead (`lead_rank`) and those always named; the rest are
/// counted by kind.
const MOST_NAMED: usize = 4;

/// The kind of a member taking or giving up an id in its `formerly`: never only counted.
const CLAIM: &str = "claim";

/// The kind of a change no words name.
const UNNAMED: &str = "other";

/// How the history says that a version differs in something no words name.
pub const UNNAMED_WORDS: &str = "change something these words do not name";

/// Where the prompt names `change`, the smallest first; `None` for one that may be counted. Beside the leading kinds,
/// a claim, a change to how an agent or a team works, any change to the org's nodes and any change to a team (a
/// harness's place, who heads it, and who writes to it) are always named.
fn place_in_the_prompt(change: &Change) -> Option<u8> {
    if change.kind == UNNAMED {
        return Some(UNNAMED_RANK);
    }
    let is_always_named =
        [CLAIM, settings::SETTINGS, nodes::NODE, teams::TEAM].contains(&change.kind);
    lead_rank(&change.fields).or_else(|| is_always_named.then_some(AFTER_THE_LEADING))
}

/// One change: its kind ("member", "device", "team", ...), its words, and the same as the history's fields.
struct Change {
    kind: &'static str,
    words: String,
    fields: HistoryChange,
}

/// One change. `says` is how much of `words` the fields say, which they then carry as their mark (`says_all`).
fn change(kind: &'static str, fields: HistoryChange, says: Says, words: String) -> Change {
    let fields = match says {
        Says::InFields => fields.with_says_all(true),
        Says::Value(became) => fields.with_outcome(became).with_says_all(true),
        Says::SentenceOnly(why) => {
            debug_assert!(!why.is_empty(), "{words} says more than its fields: why");
            fields.with_says_all(false)
        }
    };
    Change {
        kind,
        words,
        fields,
    }
}

/// The fields of a change that no words name.
fn unnamed_change(after: &OrgDefinition) -> Change {
    change(
        UNNAMED,
        changed(ChangeSubject::Org).with_name(&after.label),
        Says::step(ChangeStep::Unnamed),
        UNNAMED_WORDS.to_owned(),
    )
}

fn added(about: ChangeSubject) -> HistoryChange {
    HistoryChange::new(ChangeKind::Added, about)
}

fn changed(about: ChangeSubject) -> HistoryChange {
    HistoryChange::new(ChangeKind::Changed, about)
}

fn removed(about: ChangeSubject) -> HistoryChange {
    HistoryChange::new(ChangeKind::Removed, about)
}

fn all_changes(before: &OrgDefinition, after: &OrgDefinition) -> Vec<Change> {
    // The version that moves an org to units is said once, and whatever else differs from the lift of the version
    // before it (which every node refuses) is said against that lift, so the move is not every department and team
    // removed and added again.
    if !before.is_in_units() && after.is_in_units() {
        if let Ok(mut lifted) = agency_proto::org_units::lift(before) {
            lifted.version = before.version;
            lifted.prev = before.prev.clone();
            lifted.at = before.at.clone();
            let fields = changed(ChangeSubject::Org).with_name(&after.label);
            let says = Says::step(ChangeStep::MovedToUnits);
            let words = "move the org to units".to_owned();
            let mut changes = vec![change("org", fields, says, words)];
            changes.extend(same_shape_changes(&lifted, after));
            return changes;
        }
    }
    same_shape_changes(before, after)
}

fn same_shape_changes(before: &OrgDefinition, after: &OrgDefinition) -> Vec<Change> {
    let mut changes = vec![];
    if before.label != after.label {
        let fields = changed(ChangeSubject::Org).with_name(&after.label);
        let org = entries::Entry::new("org", "the org".to_owned(), fields);
        changes.extend(org.renamed(&before.label, &after.label));
    }
    root::root_changes(before, after, &mut changes);
    agent_keys::agent_key_changes(before, after, &mut changes);
    people::member_changes(before, after, &mut changes);
    teams::department_and_team_changes(before, after, &mut changes);
    kpis::kpi_changes(before, after, &mut changes);
    staffing::staffing_changes(before, after, &mut changes);
    teams::head_changes(before, after, &mut changes);
    teams::budget_changes(before, after, &mut changes);
    settings::settings_changes(before, after, &mut changes);
    nodes::node_changes(before, after, &mut changes);
    units::unit_and_list_changes(before, after, &mut changes);
    if unnamed::is_left_unsaid(before, after) {
        changes.push(unnamed_change(after));
    }
    changes
}

/// Every change from `before` to `after` in words, one each, none left out: what an audit of the org lists
/// (`audit`). A change these words do not know yet is said as such, never left unsaid.
pub fn every_change(before: &OrgDefinition, after: &OrgDefinition) -> Vec<String> {
    every_change_with_fields(before, after)
        .into_iter()
        .map(|(words, _)| words)
        .collect()
}

/// `every_change`, each with the same change as the history's fields.
pub fn every_change_with_fields(
    before: &OrgDefinition,
    after: &OrgDefinition,
) -> Vec<(String, HistoryChange)> {
    let changes: Vec<(String, HistoryChange)> = all_changes(before, after)
        .into_iter()
        .map(|one| (one.words, one.fields))
        .collect();
    if !changes.is_empty() {
        return changes;
    }
    let mut same_place = after.clone();
    same_place.version = before.version;
    same_place.prev = before.prev.clone();
    same_place.at = before.at.clone();
    if &same_place == before {
        return vec![];
    }
    let unnamed = unnamed_change(after);
    vec![(unnamed.words, unnamed.fields)]
}

/// Where a change the history words leads ("What the owner is told"), the smallest first; after every leading one for
/// the rest.
pub fn place_in_a_list(words: &str, fields: &HistoryChange) -> u8 {
    if words == UNNAMED_WORDS {
        return UNNAMED_RANK;
    }
    lead_rank(fields).unwrap_or(AFTER_THE_LEADING)
}

/// `every_change_with_fields`, those that lead first: a list the owner reads before signing.
pub fn every_change_leading_first(
    before: &OrgDefinition,
    after: &OrgDefinition,
) -> Vec<(String, HistoryChange)> {
    let mut changes = every_change_with_fields(before, after);
    changes.sort_by_key(|(words, fields)| place_in_a_list(words, fields));
    changes
}

/// The fields of `said`, the sentences that `every_change_leading_first` gave for `before` and `after`, in their order.
/// `None` unless it gives the very same sentences now: where a release words them otherwise, no field is said of any.
pub fn fields_of_sentences(
    said: &[String],
    before: &OrgDefinition,
    after: &OrgDefinition,
) -> Option<Vec<HistoryChange>> {
    let (sentences, fields): (Vec<String>, Vec<HistoryChange>) =
        every_change_leading_first(before, after)
            .into_iter()
            .unzip();
    (sentences == said).then_some(fields)
}

/// The changes from `before` to `after`, for org `after.org`: up to `MOST_NAMED` named one by one, and the
/// rest counted with their kinds, so nothing a press signs goes unsaid.
pub fn describe(before: Option<&OrgDefinition>, after: &OrgDefinition) -> String {
    let org = &after.org;
    let Some(before) = before else {
        return format!("{org}: create the org {}", printable(&after.label));
    };
    let changes = all_changes(before, after);
    if changes.is_empty() {
        // A kind of change these words do not know yet is never left unsaid.
        let mut same_place = after.clone();
        same_place.version = before.version;
        same_place.prev = before.prev.clone();
        same_place.at = before.at.clone();
        if &same_place != before {
            return format!("{org}: change something this prompt does not name");
        }
        return format!("{org}: sign the next version, which changes nothing else");
    }
    let (mut led, others): (Vec<&Change>, Vec<&Change>) = changes
        .iter()
        .partition(|one| place_in_the_prompt(one).is_some());
    led.sort_by_key(|one| place_in_the_prompt(one));
    let shown = others.len().min(MOST_NAMED);
    let named: Vec<&str> = led
        .iter()
        .chain(&others[..shown])
        .map(|one| match one.kind {
            UNNAMED => "change something this prompt does not name",
            _ => one.words.as_str(),
        })
        .collect();
    let rest = &others[shown..];
    let mut words = format!("{org}: {}", named.join(", "));
    if !rest.is_empty() {
        let mut kinds: Vec<&str> = rest.iter().map(|one| one.kind).collect();
        kinds.sort_unstable();
        kinds.dedup();
        words.push_str(&format!(
            ", and {} other changes: {}",
            rest.len(),
            kinds.join(", ")
        ));
    }
    words
}

#[cfg(test)]
mod tests;
