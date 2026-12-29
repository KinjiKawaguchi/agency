//! The org's root, in words: its key, the recovery key and a recovery, the account that holds it, and what only the
//! root sets: the sequencer key and the keys units are delegated to (agency#684).
use super::{added, change, changed, removed, Change};
use agency_proto::history::{ChangeSubject, HistoryChange};
use agency_proto::unit_keys::Delegation;
use agency_proto::{Id, OrgDefinition};

pub(super) fn root_changes(
    before: &OrgDefinition,
    after: &OrgDefinition,
    changes: &mut Vec<Change>,
) {
    let (old, new) = (&before.root, &after.root);
    let mut say = |fields: HistoryChange, words: String| {
        changes.push(change("root", fields, words));
    };
    if old.public_key != new.public_key {
        say(
            changed(ChangeSubject::Root),
            "move the root to a new key".into(),
        );
    }
    if old.recovery != new.recovery {
        let (fields, words) = match (&old.recovery, &new.recovery) {
            (None, _) => (added(ChangeSubject::RecoveryKey), "add a recovery key"),
            (Some(_), None) => (
                removed(ChangeSubject::RecoveryKey),
                "remove the recovery key",
            ),
            (Some(_), Some(_)) => (
                changed(ChangeSubject::RecoveryKey),
                "replace the recovery key",
            ),
        };
        say(fields, words.into());
    }
    if new.pending.is_some() && old.pending != new.pending {
        say(changed(ChangeSubject::Root), "start a recovery".into());
    }
    if old.pending.is_some() && new.pending.is_none() && old.public_key == new.public_key {
        say(
            changed(ChangeSubject::Root),
            "cancel the waiting recovery".into(),
        );
    }
    if old.account != new.account {
        let fields = of_holder(changed(ChangeSubject::Root), after, &new.account);
        let fields = match after.people.iter().find(|one| one.account == new.account) {
            Some(person) => fields.with_name(&person.label),
            None => fields,
        };
        say(fields, format!("make {} the root", new.account));
    }
    unit_key_changes(before, after, changes);
}

/// The org's sequencer key and its delegations, which only the root sets.
fn unit_key_changes(before: &OrgDefinition, after: &OrgDefinition, changes: &mut Vec<Change>) {
    let (old, new) = (&before.root, &after.root);
    let sequencer = match (&old.sequencer, &new.sequencer) {
        (None, Some(_)) => Some((added(ChangeSubject::SequencerKey), "set the sequencer key")),
        (Some(_), None) => Some((
            removed(ChangeSubject::SequencerKey),
            "remove the sequencer key",
        )),
        (Some(was), Some(now)) if was != now => Some((
            changed(ChangeSubject::SequencerKey),
            "replace the sequencer key",
        )),
        _ => None,
    };
    if let Some((fields, words)) = sequencer {
        changes.push(change("root", fields, words.into()));
    }
    for one in &new.delegations {
        if old.delegations.contains(one) {
            continue;
        }
        let is_new = old.delegations.iter().all(|was| was.unit != one.unit);
        let fields = if is_new {
            added(ChangeSubject::UnitKey)
        } else {
            changed(ChangeSubject::UnitKey)
        };
        let fields = of_holder(of_unit(fields, after, &one.unit), after, &one.account);
        changes.push(change("root", fields, key_words(one)));
    }
    for one in &old.delegations {
        if new.delegations.iter().all(|kept| kept.unit != one.unit) {
            let fields = of_unit(removed(ChangeSubject::UnitKey), before, &one.unit);
            let words = format!("remove the key of unit {}", one.unit);
            changes.push(change("root", fields, words));
        }
    }
}

/// A count of things, in words: `1 version`, `3 versions`.
pub(super) fn counted(count: u32, what: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {what}{plural}")
}

/// A person's key of a unit: which key, and how much its versions may hold. The delegation is taken apart whole, so a
/// term added to it does not compile here until it has words.
fn key_words(one: &Delegation) -> String {
    let Delegation {
        unit,
        account,
        public_key,
        units,
        agents,
    } = one;
    format!(
        "set the key of unit {unit} for {account} (pairing code {}, at most {} below it, at most {} in it)",
        public_key.pairing_code(),
        counted(*units, "unit"),
        counted(*agents, "agent")
    )
}

/// `fields` with the unit `id` of `definition`, and its name where the definition lists it.
pub(super) fn of_unit(fields: HistoryChange, definition: &OrgDefinition, id: &Id) -> HistoryChange {
    let name = definition
        .groups()
        .find(|one| &one.id == id)
        .map(|one| one.label.clone())
        .or_else(|| {
            definition
                .teams()
                .find(|one| &one.id == id)
                .map(|one| one.label.clone())
        });
    let fields = fields.with_id(id);
    match name {
        Some(name) => fields.with_name(&name),
        None => fields,
    }
}

/// `fields` with the member of `definition` whose account is `account`, where there is one.
fn of_holder(fields: HistoryChange, definition: &OrgDefinition, account: &Id) -> HistoryChange {
    match definition.people.iter().find(|one| &one.account == account) {
        Some(person) => fields.with_member(person.id.clone()),
        None => fields,
    }
}
