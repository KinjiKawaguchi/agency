//! What a version changes, in words, for the owner's presence prompt: "acme: add member carol (Carol)",
//! "acme: replace the key of member bob", "acme: move the root to a new key". Every kind of change the
//! version makes is named, or at least counted by kind: a prompt that leaves a change out teaches the owner
//! that it signs only what it says. A member taking a seat (or anything else into its `formerly`, which
//! moves to it what was addressed there) is always named, whatever else the version does.
use agency_proto::history::{ChangeKind, ChangeSubject, HistoryChange};
use agency_proto::org::{printable, Person, Role};
use agency_proto::{Id, OrgDefinition};

#[cfg(test)]
mod fields_tests;
mod nodes;
mod root;
mod settings;

/// The most changes named one by one; the rest are counted by kind. Claims, removals and any change to a team are
/// named whatever their number: a long list of changes cannot hide the one that takes something away.
const MOST_NAMED: usize = 4;

/// The kind of a member taking or giving up an id in its `formerly`: never only counted.
const CLAIM: &str = "claim";

/// Whether the prompt names `change` whatever else the version does: a claim, a change to how an agent or a team
/// works, any change to the org's nodes, any change to a team (a harness's place and its head), and the removal of anything but a seat, which a claim
/// already names.
fn is_always_named(change: &Change) -> bool {
    change.kind == CLAIM
        || change.kind == settings::SETTINGS
        || change.kind == nodes::NODE
        || change.kind == "team"
        || (change.kind != "seat" && change.words.starts_with("remove "))
}

/// One change: its kind ("member", "device", "team", ...), its words, and the same as the history's fields.
struct Change {
    kind: &'static str,
    words: String,
    fields: HistoryChange,
}

fn change(kind: &'static str, fields: HistoryChange, words: String) -> Change {
    Change {
        kind,
        words,
        fields,
    }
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

/// The entries of one list in the definition, compared whole by id: added, removed, or changed in any field.
fn compare<T: PartialEq>(
    (kind, about): (&'static str, ChangeSubject),
    before: &[T],
    after: &[T],
    id_of: impl Fn(&T) -> &Id,
    label_of: impl Fn(&T) -> &str,
    changes: &mut Vec<Change>,
) {
    for entry in after {
        let id = id_of(entry);
        match before.iter().find(|one| id_of(one) == id) {
            None => changes.push(change(
                kind,
                added(about).with_id(id).with_name(label_of(entry)),
                format!("add {kind} {id} ({})", printable(label_of(entry))),
            )),
            Some(old) if old != entry => changes.push(change(
                kind,
                changed(about).with_id(id).with_name(label_of(entry)),
                format!("change {kind} {id}"),
            )),
            Some(_) => {}
        }
    }
    for entry in before {
        let id = id_of(entry);
        if !after.iter().any(|one| id_of(one) == id) {
            let fields = removed(about).with_id(id).with_name(label_of(entry));
            changes.push(change(kind, fields, format!("remove {kind} {id}")));
        }
    }
}

/// Members, with words of their own for what matters most: a new key, a new role, and devices.
fn member_changes(before: &OrgDefinition, after: &OrgDefinition, changes: &mut Vec<Change>) {
    for person in &after.people {
        let of = |fields: HistoryChange| fields.with_id(&person.id).with_name(&person.label);
        let Some(old) = before.people.iter().find(|one| one.id == person.id) else {
            let role = if person.is_node() {
                " as an account that only hosts teams"
            } else if person.role == Role::Answerer {
                " as answerer"
            } else {
                ""
            };
            let label = printable(&person.label);
            changes.push(change(
                "member",
                of(added(ChangeSubject::Member)),
                format!("add member {} ({label}){role}", person.id),
            ));
            claim_changes(before, &[], person, changes);
            continue;
        };
        if old.public_key != person.public_key || old.account != person.account {
            changes.push(change(
                "member",
                of(changed(ChangeSubject::Member)),
                format!("replace the key of member {}", person.id),
            ));
        }
        if old.role != person.role {
            let role = if person.role == Role::Answerer {
                "an answerer"
            } else {
                "a member"
            };
            let words = format!("make {} {role}", person.id);
            changes.push(change("member", of(changed(ChangeSubject::Member)), words));
        }
        let named_before = changes.len();
        if old.is_node() != person.is_node() {
            let what = if person.is_node() {
                "an account that only hosts teams"
            } else {
                "a person"
            };
            let words = format!("make {} {what}", person.id);
            changes.push(change("member", of(changed(ChangeSubject::Member)), words));
        }
        if (&old.label, before.unit_of(old)) != (&person.label, after.unit_of(person)) {
            let words = format!("change member {}", person.id);
            changes.push(change("member", of(changed(ChangeSubject::Member)), words));
        }
        // Any other signed field of a member (one added later, too) is still said.
        let without_devices = |one: &Person| {
            let mut kept = one.clone();
            kept.devices.clear();
            kept.formerly.clear();
            kept
        };
        let is_named = changes.len() > named_before
            || old.public_key != person.public_key
            || old.account != person.account
            || old.role != person.role;
        if !is_named && without_devices(old) != without_devices(person) {
            let words = format!("change member {}", person.id);
            changes.push(change("member", of(changed(ChangeSubject::Member)), words));
        }
        device_changes(old, person, changes);
        claim_changes(before, &old.formerly, person, changes);
    }
    for old in &before.people {
        if !after.people.iter().any(|one| one.id == old.id) {
            let fields = removed(ChangeSubject::Member)
                .with_id(&old.id)
                .with_name(&old.label);
            changes.push(change(
                "member",
                fields,
                format!("remove member {}", old.id),
            ));
        }
    }
}

/// Each id a member takes into its `formerly` or gives up: what was addressed to it then reaches, or no
/// longer reaches, that member. A seat of the version before is named with its label; any other id is
/// said to be no seat, since that is not what a claim is for.
fn claim_changes(before: &OrgDefinition, old: &[Id], person: &Person, changes: &mut Vec<Change>) {
    let of = || {
        changed(ChangeSubject::Member)
            .with_id(&person.id)
            .with_name(&person.label)
    };
    for id in person.formerly.iter().filter(|id| !old.contains(id)) {
        let what = match before.seats.iter().find(|seat| &seat.id == id) {
            Some(seat) => format!("seat {id} ({})", printable(&seat.label)),
            None => format!("{id}, which is no seat"),
        };
        changes.push(change(CLAIM, of(), format!("{} takes {what}", person.id)));
    }
    for id in old.iter().filter(|id| !person.formerly.contains(id)) {
        changes.push(change(CLAIM, of(), format!("{} gives up {id}", person.id)));
    }
}

fn device_changes(old: &Person, person: &Person, changes: &mut Vec<Change>) {
    for device in &person.devices {
        let of = |fields: HistoryChange| {
            fields
                .with_id(&device.id)
                .with_name(&device.label)
                .with_member(person.id.clone())
        };
        match old.devices.iter().find(|one| one.id == device.id) {
            None => {
                let label = printable(&device.label);
                changes.push(change(
                    "device",
                    of(added(ChangeSubject::Device)),
                    format!("add device {label} for {}", person.id),
                ));
            }
            Some(was) if was.public_key != device.public_key => changes.push(change(
                "device",
                of(changed(ChangeSubject::Device)),
                format!("replace the key of device {} of {}", device.id, person.id),
            )),
            Some(was) if was != device => changes.push(change(
                "device",
                of(changed(ChangeSubject::Device)),
                format!("change device {} of {}", device.id, person.id),
            )),
            Some(_) => {}
        }
    }
    for device in &old.devices {
        if !person.devices.iter().any(|one| one.id == device.id) {
            let words = format!("remove device {} of {}", device.id, person.id);
            let fields = removed(ChangeSubject::Device)
                .with_id(&device.id)
                .with_name(&device.label)
                .with_member(person.id.clone());
            changes.push(change("device", fields, words));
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
            let mut changes = vec![change("org", fields, "move the org to units".to_owned())];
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
        changes.push(change("org", fields, words));
    }
    root::root_changes(before, after, &mut changes);
    member_changes(before, after, &mut changes);
    compare(
        ("department", ChangeSubject::Department),
        &before.groups().collect::<Vec<_>>(),
        &after.groups().collect::<Vec<_>>(),
        |one| &one.id,
        |one| &one.label,
        &mut changes,
    );
    compare(
        ("team", ChangeSubject::Team),
        &before.teams().collect::<Vec<_>>(),
        &after.teams().collect::<Vec<_>>(),
        |one| &one.id,
        |one| &one.label,
        &mut changes,
    );
    team_node_changes(before, after, &mut changes);
    compare(
        ("KPI", ChangeSubject::Kpi),
        &before.kpis,
        &after.kpis,
        |one| &one.id,
        |one| &one.label,
        &mut changes,
    );
    compare(
        ("seat", ChangeSubject::Seat),
        &before.seats,
        &after.seats,
        |one| &one.id,
        |one| &one.label,
        &mut changes,
    );
    compare(
        ("external party", ChangeSubject::ExternalParty),
        &before.externals,
        &after.externals,
        |one| &one.id,
        |one| &one.label,
        &mut changes,
    );
    compare(
        ("agent", ChangeSubject::Agent),
        before.agents(),
        after.agents(),
        |one| &one.id,
        |one| &one.label,
        &mut changes,
    );
    head_changes(before, after, &mut changes);
    budget_changes(before, after, &mut changes);
    settings::settings_changes(before, after, &mut changes);
    nodes::node_changes(before, after, &mut changes);
    let revoked = after
        .revoked
        .iter()
        .filter(|key| !before.revoked.contains(key))
        .count();
    if revoked > 0 {
        let fields = removed(ChangeSubject::RevokedKeys);
        let words = format!("revoke {revoked} key(s)");
        changes.push(change("revoked key", fields, words));
    }
    changes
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
                format!("move team {id} to the node {}", team.node),
            )),
            None => changes.push(change(
                "team",
                of(),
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
                format!("set a weekly budget of {usd} USD for unit {id}"),
            )),
            (Some(_), None) => changes.push(change(
                "weekly budget",
                of(removed(ChangeSubject::WeeklyBudget)),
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
            .any(|old| old.id == unit.id && old.team.is_some() && old.head != unit.head);
        if has_another_head {
            let words = format!("make {} the head of team {}", named(&unit.head), unit.id);
            let fields = changed(ChangeSubject::Team)
                .with_id(&unit.id)
                .with_name(&unit.label);
            changes.push(change("team", fields, words));
        }
    }
    if before.head() != after.head() {
        let head = after.head().cloned();
        changes.push(change(
            "org",
            changed(ChangeSubject::Org).with_name(&after.label),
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
    let fields = changed(ChangeSubject::Org).with_name(&after.label);
    vec![(
        "change something these words do not name".to_owned(),
        fields,
    )]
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
    let (claims, others): (Vec<&Change>, Vec<&Change>) =
        changes.iter().partition(|one| is_always_named(one));
    let shown = others.len().min(MOST_NAMED);
    let named: Vec<&str> = claims
        .iter()
        .chain(&others[..shown])
        .map(|one| one.words.as_str())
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
mod tests {
    use super::*;
    use agency_proto::org::Root;
    use agency_proto::AccountKey;

    fn org() -> OrgDefinition {
        let alice = Id::parse("alice").unwrap();
        let root = Root::new(alice, AccountKey::from_seed([1; 32]).public());
        let at = "2026-11-24T12:00:00Z".to_owned();
        OrgDefinition::new(Id::parse("acme").unwrap(), "Acme".into(), root, at)
    }

    #[test]
    fn every_change_says_a_change_no_words_name_and_says_nothing_for_none() {
        let mut before = org();
        before.revoked = vec![AccountKey::from_seed([2; 32]).public()];
        let mut after = before.clone();
        after.version = 2;
        after.revoked.clear();
        assert_eq!(
            every_change(&before, &after),
            ["change something these words do not name"]
        );
        let mut same = before.clone();
        same.version = 2;
        assert!(every_change(&before, &same).is_empty());
    }

    #[test]
    fn a_change_no_words_name_is_still_said() {
        let mut before = org();
        before.revoked = vec![AccountKey::from_seed([2; 32]).public()];
        let mut after = before.clone();
        after.version = 2;
        after.revoked.clear();
        let said = describe(Some(&before), &after);
        assert_eq!(said, "acme: change something this prompt does not name");
        let mut same = before.clone();
        same.version = 2;
        let said = describe(Some(&before), &same);
        assert_eq!(
            said,
            "acme: sign the next version, which changes nothing else"
        );
    }

    fn with_seats(count: usize) -> OrgDefinition {
        let mut before = org();
        before.seats = (0..count)
            .map(|n| {
                agency_proto::seat::Seat::new(
                    Id::parse(&format!("seat-{n}")).unwrap(),
                    format!("Seat {n}"),
                )
            })
            .collect();
        let bob = AccountKey::from_seed([3; 32]).public();
        before.people.push(Person::new(
            Id::parse("bob").unwrap(),
            "Bob",
            Id::parse("bob").unwrap(),
            bob,
        ));
        before
    }

    #[test]
    fn every_claim_is_named_however_many_other_changes_there_are() {
        let before = with_seats(6);
        let mut after = before.clone();
        after.version = 2;
        let taken: Vec<Id> = before.seats.iter().map(|seat| seat.id.clone()).collect();
        after.seats.clear();
        after.people[0].formerly = taken;
        let said = describe(Some(&before), &after);
        for n in 0..6 {
            assert!(
                said.contains(&format!("bob takes seat seat-{n} (Seat {n})")),
                "{said}"
            );
        }
        assert!(
            said.contains("and 2 other changes: seat"),
            "the seats gone are counted: {said}"
        );
    }

    #[test]
    fn a_removal_and_a_change_to_a_team_are_named_however_long_the_list_of_changes() {
        let departments = (0..8)
            .map(|n| agency_proto::org::Department {
                id: Id::parse(&format!("u{n}")).unwrap(),
                label: format!("U{n}"),
                parent: None,
                head: None,
            })
            .collect();
        let shape_one = org().with_departments(departments).with_teams(vec![
            agency_proto::org::TeamPlace::new(
                Id::parse("app").unwrap(),
                "App",
                "https://a.example",
            ),
        ]);
        let before = agency_proto::org_units::lift(&shape_one).unwrap();
        // Seven changes to departments, which are counted past the fourth, and one more change that is not.
        let seven = |edit: &dyn Fn(&mut OrgDefinition)| {
            let mut after = before.clone();
            after.version = 2;
            for unit in after.units_mut().iter_mut().take(7) {
                unit.label = format!("{} again", unit.label);
            }
            edit(&mut after);
            describe(Some(&before), &after)
        };
        let said = seven(&|_| {});
        assert!(
            said.contains("and 3 other changes: department"),
            "plain changes are counted: {said}"
        );
        let said = seven(&|after| after.units_mut().retain(|unit| unit.id.as_str() != "u7"));
        assert!(
            said.contains("remove department u7"),
            "a removal is named: {said}"
        );
        let said = seven(&|after| after.units_mut()[8].head = Some(Id::parse("alice").unwrap()));
        assert!(
            said.contains("make alice the head of team app"),
            "a change to a team is named: {said}"
        );
    }

    #[test]
    fn a_claim_of_an_id_that_is_no_seat_and_giving_one_up_are_said() {
        let before = with_seats(0);
        let mut after = before.clone();
        after.version = 2;
        after.people[0].formerly = vec![Id::parse("alice").unwrap()];
        let said = describe(Some(&before), &after);
        assert_eq!(said, "acme: bob takes alice, which is no seat");
        let mut later = after.clone();
        later.version = 3;
        later.people[0].formerly.clear();
        assert_eq!(describe(Some(&after), &later), "acme: bob gives up alice");
    }

    #[test]
    fn a_new_member_who_takes_a_seat_is_said_to() {
        let before = with_seats(1);
        let mut after = before.clone();
        after.version = 2;
        after.seats.clear();
        let carol = AccountKey::from_seed([4; 32]).public();
        let person = Person::new(
            Id::parse("carol").unwrap(),
            "Carol",
            Id::parse("carol").unwrap(),
            carol,
        )
        .with_formerly(vec![Id::parse("seat-0").unwrap()]);
        after.people.push(person);
        let said = describe(Some(&before), &after);
        assert!(said.contains("carol takes seat seat-0 (Seat 0)"), "{said}");
        assert!(said.contains("add member carol (Carol)"), "{said}");
    }

    /// acme with a department `dev` holding the team `app`, and the root's person in `dev`.
    fn with_a_team() -> OrgDefinition {
        use agency_proto::org::{Department, TeamPlace};
        let id = |raw: &str| Id::parse(raw).unwrap();
        let key = AccountKey::from_seed([1; 32]).public();
        let body = org().with_departments(vec![Department {
            id: id("dev"),
            label: "Dev".into(),
            parent: None,
            head: None,
        }]);
        let alice = body.person_in(
            Person::new(id("alice"), "Alice", id("alice"), key),
            Some(id("dev")),
        );
        body.with_people(vec![alice])
            .with_teams(vec![TeamPlace::new(
                id("app"),
                "App",
                "https://one.example.com",
            )
            .with_department(Some(id("dev")))])
    }

    fn moved(before: &OrgDefinition) -> OrgDefinition {
        let mut after = agency_proto::org_units::lift(before).unwrap();
        after.version = before.version + 1;
        after
    }

    #[test]
    fn the_move_to_units_is_said_once_and_nothing_else_is() {
        let before = with_a_team();
        assert_eq!(
            every_change(&before, &moved(&before)),
            ["move the org to units"]
        );
        assert_eq!(
            describe(Some(&before), &moved(&before)),
            "acme: move the org to units"
        );
    }

    #[test]
    fn what_else_a_move_would_change_is_said_against_the_lift() {
        let before = with_a_team();
        let mut after = moved(&before);
        after.label = "Acme Inc".into();
        assert_eq!(
            every_change(&before, &after),
            ["move the org to units", "rename the org to Acme Inc"]
        );
    }

    #[test]
    fn agents_and_heads_in_units_are_said() {
        use agency_proto::org_units::Agent;
        let id = |raw: &str| Id::parse(raw).unwrap();
        let before = moved(&with_a_team());
        let mut after = before
            .clone()
            .with_agents(vec![Agent::new(id("lead"), "Lead", Some(id("dev")))])
            .with_head(Some(id("lead")));
        after.units_mut()[1].head = Some(id("lead"));
        after.version += 1;
        let said = every_change(&before, &after);
        assert_eq!(
            said,
            [
                "add agent lead (Lead)",
                "make lead the head of team app",
                "make lead the org's head"
            ],
            "{said:?}"
        );
        let named = |about| HistoryChange::new(agency_proto::history::ChangeKind::Changed, about);
        let fields: Vec<_> = every_change_with_fields(&before, &after)
            .into_iter()
            .map(|(_, fields)| fields)
            .collect();
        assert_eq!(
            fields[1..],
            [
                named(ChangeSubject::Team).with_id("app").with_name("App"),
                named(ChangeSubject::Org).with_name("Acme"),
            ]
        );
    }

    /// A team that goes to a node, or is added on one, is said with its node: a held change tells the owner where the work
    /// would run, and a team that stays on its node says nothing of one.
    #[test]
    fn a_team_placed_on_a_node_names_the_node_and_one_left_where_it_was_does_not() {
        use agency_proto::org_units::OrgUnit;
        let mut before = org();
        before
            .units_mut()
            .push(OrgUnit::new(Id::parse("qa").unwrap(), "QA").with_team("https://one.example"));
        let mut moved = before.clone();
        moved.version = 2;
        moved.units_mut()[0] = moved.units_mut()[0]
            .clone()
            .with_team("https://two.example");
        let said = every_change(&before, &moved);
        assert!(
            said.contains(&"move team qa to the node https://two.example".to_owned()),
            "{said:?}"
        );
        let mut added = before.clone();
        added.version = 2;
        added.units_mut().push(
            OrgUnit::new(Id::parse("ops").unwrap(), "Ops").with_team("https://three.example"),
        );
        let said = every_change(&before, &added);
        assert!(
            said.contains(&"place team ops on the node https://three.example".to_owned()),
            "{said:?}"
        );
        let mut relabelled = before.clone();
        relabelled.version = 2;
        relabelled.units_mut()[0].label = "Quality".into();
        let said = every_change(&before, &relabelled);
        assert!(
            said.iter().all(|line| !line.contains("the node")),
            "a team on the node it had says no node: {said:?}"
        );
    }
}
