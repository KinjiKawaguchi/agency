//! Members, in words: a new member, a new key or role, devices, and the ids a member takes (`formerly`).
use super::{added, change, changed, removed, Change, CLAIM};
use agency_proto::history::{ChangeSubject, HistoryChange};
use agency_proto::org::{printable, Person, Role};
use agency_proto::{Id, OrgDefinition};

/// Members, with words of their own for what matters most: a new key, a new role, and devices.
pub(super) fn member_changes(
    before: &OrgDefinition,
    after: &OrgDefinition,
    changes: &mut Vec<Change>,
) {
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
