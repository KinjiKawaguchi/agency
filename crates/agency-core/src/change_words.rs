//! What a version changes, in words, for the owner's presence prompt: "acme: add member carol (Carol)",
//! "acme: replace the key of member bob", "acme: move the root to a new key". Every kind of change the
//! version makes is named, or at least counted by kind: a prompt that leaves a change out teaches the owner
//! that it signs only what it says. A member taking a seat (or anything else into its `formerly`, which
//! moves to it what was addressed there) is always named, whatever else the version does.
use agency_proto::history::{ChangeKind, ChangeOutcome, ChangeStep, ChangeSubject, HistoryChange};
use agency_proto::org::{printable, Department, TeamPlace};
use agency_proto::org_units::Agent;
use agency_proto::seat::Seat;
use agency_proto::{Id, OrgDefinition};

mod agent_keys;
#[cfg(test)]
mod complete_tests;
#[cfg(test)]
mod fields_tests;
#[cfg(test)]
mod held_tests;
mod nodes;
mod people;
mod places;
#[cfg(test)]
mod places_tests;
#[cfg(test)]
mod property_tests;
mod rank;
mod root;
mod says;
#[cfg(test)]
mod sentences_tests;
mod settings;
#[cfg(test)]
mod terms_tests;
mod units;
mod unnamed;
#[cfg(test)]
mod values_tests;

pub use rank::lead_rank;
pub use rank::AFTER_THE_LEADING;
use rank::UNNAMED_RANK;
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
/// harness's place, its head, and who writes to it) are always named.
fn place_in_the_prompt(change: &Change) -> Option<u8> {
    if change.kind == UNNAMED {
        return Some(UNNAMED_RANK);
    }
    let is_always_named = [CLAIM, settings::SETTINGS, nodes::NODE, "team"].contains(&change.kind);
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

/// The entries of one list in the definition, compared whole by id: added, removed, or changed in any field. `more_of`
/// adds the fields that a list has of its own to those of an entry that is added, or changed from what it was, and says
/// what became of it.
fn compare<T: PartialEq>(
    (kind, about): (&'static str, ChangeSubject),
    before: &[T],
    after: &[T],
    id_of: impl Fn(&T) -> &Id,
    label_of: impl Fn(&T) -> &str,
    more_of: impl Fn(HistoryChange, Option<&T>, &T) -> (HistoryChange, Says),
    changes: &mut Vec<Change>,
) {
    for entry in after {
        let id = id_of(entry);
        match before.iter().find(|one| id_of(one) == id) {
            None => {
                let fields = added(about).with_id(id).with_name(label_of(entry));
                let (fields, says) = more_of(fields, None, entry);
                let words = format!("add {kind} {id} ({})", printable(label_of(entry)));
                changes.push(change(kind, fields, says, words));
            }
            Some(old) if old != entry => {
                let fields = changed(about).with_id(id).with_name(label_of(entry));
                let (fields, says) = more_of(fields, Some(old), entry);
                changes.push(change(kind, fields, says, format!("change {kind} {id}")));
            }
            Some(_) => {}
        }
    }
    for entry in before {
        let id = id_of(entry);
        if !after.iter().any(|one| id_of(one) == id) {
            let fields = removed(about).with_id(id).with_name(label_of(entry));
            let words = format!("remove {kind} {id}");
            changes.push(change(kind, fields, Says::InFields, words));
        }
    }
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
        let words = format!("rename the org to {}", printable(&after.label));
        let fields = changed(ChangeSubject::Org).with_name(&after.label);
        let says = Says::Value(ChangeOutcome::name(&after.label));
        changes.push(change("org", fields, says, words));
    }
    root::root_changes(before, after, &mut changes);
    agent_keys::agent_key_changes(before, after, &mut changes);
    people::member_changes(before, after, &mut changes);
    department_and_team_changes(before, after, &mut changes);
    compare(
        ("KPI", ChangeSubject::Kpi),
        &before.kpis,
        &after.kpis,
        |one| &one.id,
        |one| &one.label,
        |fields, _, _| (fields, Says::InFields),
        &mut changes,
    );
    staffing_changes(before, after, &mut changes);
    head_changes(before, after, &mut changes);
    budget_changes(before, after, &mut changes);
    settings::settings_changes(before, after, &mut changes);
    nodes::node_changes(before, after, &mut changes);
    units::unit_and_list_changes(before, after, &mut changes);
    if unnamed::is_left_unsaid(before, after) {
        changes.push(unnamed_change(after));
    }
    changes
}

fn department_and_team_changes(
    before: &OrgDefinition,
    after: &OrgDefinition,
    changes: &mut Vec<Change>,
) {
    compare(
        ("department", ChangeSubject::Department),
        &before.groups().collect::<Vec<_>>(),
        &after.groups().collect::<Vec<_>>(),
        |one| &one.id,
        |one| &one.label,
        |fields, was, now| group_fields(fields, after, was, now),
        changes,
    );
    compare(
        ("team", ChangeSubject::Team),
        &before.teams().collect::<Vec<_>>(),
        &after.teams().collect::<Vec<_>>(),
        |one| &one.id,
        |one| &one.label,
        |fields, was, now| team_fields(fields, before, after, was, now),
        changes,
    );
    team_node_changes(before, after, changes);
}

fn staffing_changes(before: &OrgDefinition, after: &OrgDefinition, changes: &mut Vec<Change>) {
    compare(
        ("seat", ChangeSubject::Seat),
        &before.seats,
        &after.seats,
        |one| &one.id,
        |one| &one.label,
        |fields, was, now| seat_fields(fields, after, was, now),
        changes,
    );
    compare(
        ("external party", ChangeSubject::ExternalParty),
        &before.externals,
        &after.externals,
        |one| &one.id,
        |one| &one.label,
        |fields, _, _| (fields, Says::InFields),
        changes,
    );
    compare(
        ("agent", ChangeSubject::Agent),
        before.agents(),
        after.agents(),
        |one| &one.id,
        |one| &one.label,
        |fields, was, now| agent_fields(fields, after, was, now),
        changes,
    );
}

/// The fields of a unit that is no team: what it was put in, or what it was moved under or who heads it, where nothing
/// else of it changed.
fn group_fields(
    fields: HistoryChange,
    after: &OrgDefinition,
    was: Option<&Department>,
    now: &Department,
) -> (HistoryChange, Says) {
    let parent = now.parent.as_ref();
    let Some(was) = was else {
        return (places::put_in(fields, after, parent), Says::InFields);
    };
    let mut headed = was.clone();
    headed.head = now.head.clone();
    if &headed == now {
        return (fields, Says::head(after, now.head.as_ref()));
    }
    let mut moved = was.clone();
    moved.parent = now.parent.clone();
    (fields, places::moved_to(after, parent, &moved == now))
}

/// The fields of a team: what it was put in, moved under, or the node it went to. One that did both is only said to have
/// changed here; its node has a line of its own (`team_node_changes`).
fn team_fields(
    fields: HistoryChange,
    before: &OrgDefinition,
    after: &OrgDefinition,
    was: Option<&TeamPlace>,
    now: &TeamPlace,
) -> (HistoryChange, Says) {
    let unit = now.department.as_ref();
    let Some(was) = was else {
        return (places::put_in(fields, after, unit), Says::InFields);
    };
    let mut on_the_node = was.clone();
    on_the_node.node = now.node.clone();
    if &on_the_node == now {
        return (fields, places::node_outcome(before, after, &now.node));
    }
    let mut moved = was.clone();
    moved.department = now.department.clone();
    (fields, places::moved_to(after, unit, &moved == now))
}

fn seat_fields(
    fields: HistoryChange,
    after: &OrgDefinition,
    was: Option<&Seat>,
    now: &Seat,
) -> (HistoryChange, Says) {
    let unit = after.seat_unit(now);
    match was {
        None => (places::put_in(fields, after, unit.as_ref()), Says::InFields),
        Some(was) => {
            let is_only_move = &after.seat_in(was.clone(), unit.clone()) == now;
            (fields, places::moved_to(after, unit.as_ref(), is_only_move))
        }
    }
}

fn agent_fields(
    fields: HistoryChange,
    after: &OrgDefinition,
    was: Option<&Agent>,
    now: &Agent,
) -> (HistoryChange, Says) {
    let unit = now.unit.as_ref();
    let Some(was) = was else {
        return (places::put_in(fields, after, unit), Says::InFields);
    };
    let mut moved = was.clone();
    moved.unit = now.unit.clone();
    (fields, places::moved_to(after, unit, &moved == now))
}

/// Where a team goes: the node it moves to, and the node of a team that is added, which the words of a team's change do
/// not say. A node is where the org's work runs, so a version that places a team on another one says so in its own line.
fn team_node_changes(before: &OrgDefinition, after: &OrgDefinition, changes: &mut Vec<Change>) {
    let was: Vec<_> = before.teams().collect();
    for team in after.teams() {
        let id = &team.id;
        let of = || {
            changed(ChangeSubject::Team)
                .with_id(id)
                .with_name(&team.label)
        };
        match was.iter().find(|old| old.id == team.id) {
            Some(old) if old.node != team.node => changes.push(change(
                "team",
                of(),
                places::node_outcome(before, after, &team.node),
                format!("move team {id} to the node {}", team.node),
            )),
            None => changes.push(change(
                "team",
                of().with_place(places::node_name(before, after, &team.node)),
                Says::InFields,
                format!("place team {id} on the node {}", team.node),
            )),
            Some(_) => {}
        }
    }
}

/// The weekly budget a unit carries of its own (`weeklyBudgetUsd`, which the words of a department's or a team's
/// change do not say): set, changed or taken away. A unit's budget that is its plan's is said with the team's change.
fn budget_changes(before: &OrgDefinition, after: &OrgDefinition, changes: &mut Vec<Change>) {
    let own = |definition: &OrgDefinition, id: &Id| {
        definition
            .units()
            .find(|unit| &unit.id == id)
            .and_then(|unit| unit.weekly_budget_usd)
    };
    for unit in after.units() {
        let (old, new) = (own(before, &unit.id), unit.weekly_budget_usd);
        let id = &unit.id;
        let of = |fields: HistoryChange| fields.with_id(id).with_name(&unit.label);
        let was_set = old.is_some();
        match (old, new) {
            (old, Some(usd)) if old != Some(usd) => changes.push(change(
                "weekly budget",
                of(if was_set {
                    changed(ChangeSubject::WeeklyBudget)
                } else {
                    added(ChangeSubject::WeeklyBudget)
                }),
                Says::Value(ChangeOutcome::WeeklyBudgetUsd(usd)),
                format!("set a weekly budget of {usd} USD for unit {id}"),
            )),
            (Some(_), None) => changes.push(change(
                "weekly budget",
                of(removed(ChangeSubject::WeeklyBudget)),
                Says::InFields,
                format!("clear the weekly budget of unit {id}"),
            )),
            _ => {}
        }
    }
}

/// Who heads a team, and the org, where the words of a department's change do not say it: a team's head is the
/// unit's, in a definition written in units.
fn head_changes(before: &OrgDefinition, after: &OrgDefinition, changes: &mut Vec<Change>) {
    let named = |head: &Option<Id>| {
        head.as_ref()
            .map_or("no one".to_owned(), |one| one.to_string())
    };
    for unit in after.units().filter(|unit| unit.team.is_some()) {
        let has_another_head = before
            .units()
            .any(|old| old.id == unit.id && old.head != unit.head);
        if has_another_head {
            let words = format!("make {} the head of team {}", named(&unit.head), unit.id);
            let fields = changed(ChangeSubject::Team)
                .with_id(&unit.id)
                .with_name(&unit.label);
            let says = Says::head(after, unit.head.as_ref());
            changes.push(change("team", fields, says, words));
        }
    }
    if before.head() != after.head() {
        let head = after.head().cloned();
        changes.push(change(
            "org",
            changed(ChangeSubject::Org).with_name(&after.label),
            Says::head(after, head.as_ref()),
            format!("make {} the org's head", named(&head)),
        ));
    }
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
