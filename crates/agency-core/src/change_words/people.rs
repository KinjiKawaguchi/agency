//! Members, in words: a new member, a new key or role, devices, and the ids a member takes (`formerly`).
use super::places::{moved_to, put_in};
use super::says::{seat_of, Says};
use super::{added, change, changed, removed, Change, CLAIM};
use agency_proto::history::{ChangeOutcome, ChangeStep, ChangeSubject, HistoryChange};
use agency_proto::org::{printable, Device, Person, Role};
use agency_proto::{Id, OrgDefinition};

/// Members, with words of their own for what matters most: a new key, a new role, and devices.
pub(super) fn member_changes(
    before: &OrgDefinition,
    after: &OrgDefinition,
    changes: &mut Vec<Change>,
) {
    for person in &after.people {
        let Some(old) = before.people.iter().find(|one| one.id == person.id) else {
            changes.push(added_member(after, person));
            device_changes(&[], person, changes);
            claim_changes(before, after, &[], person, changes);
            continue;
        };
        account_changes(old, person, changes);
        let is_node_changed = old.is_node() != person.is_node();
        if old.label != person.label
            || rest_of(old, is_node_changed) != rest_of(person, is_node_changed)
        {
            let words = format!("change member {}", person.id);
            let unit = after.unit_of(person);
            let moved = after.person_in(old.clone(), unit.clone());
            let is_only_move = old.label == person.label
                && rest_of(&moved, is_node_changed) == rest_of(person, is_node_changed);
            let fields = member_fields(person, changed(ChangeSubject::Member));
            let (fields, says) = moved_to(fields, after, unit.as_ref(), is_only_move);
            changes.push(change("member", fields, says, words));
        }
        device_changes(&old.devices, person, changes);
        claim_changes(before, after, &old.formerly, person, changes);
    }
    for old in &before.people {
        if !after.people.iter().any(|one| one.id == old.id) {
            let fields = removed(ChangeSubject::Member)
                .with_id(&old.id)
                .with_name(&old.label);
            changes.push(change(
                "member",
                fields,
                Says::InFields,
                format!("remove member {}", old.id),
            ));
        }
    }
}

fn member_fields(person: &Person, fields: HistoryChange) -> HistoryChange {
    fields.with_id(&person.id).with_name(&person.label)
}

fn added_member(after: &OrgDefinition, person: &Person) -> Change {
    let role = if person.is_node() {
        " as an account that only hosts teams"
    } else if person.role == Role::Answerer {
        " as answerer"
    } else {
        ""
    };
    let label = printable(&person.label);
    let unit = after.unit_of(person);
    let fields = put_in(
        member_fields(person, added(ChangeSubject::Member)),
        after,
        unit.as_ref(),
    );
    let says = if person.is_node() {
        Says::step(ChangeStep::HostsTeams)
    } else if person.role == Role::Answerer {
        Says::Value(ChangeOutcome::Role(person.role))
    } else {
        Says::InFields
    };
    change(
        "member",
        fields,
        says,
        format!("add member {} ({label}){role}", person.id),
    )
}

fn account_changes(old: &Person, person: &Person, changes: &mut Vec<Change>) {
    let fields = || member_fields(person, changed(ChangeSubject::Member));
    if old.public_key != person.public_key || old.account != person.account {
        changes.push(change(
            "member",
            fields(),
            Says::step(ChangeStep::NewKey),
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
        let says = Says::Value(ChangeOutcome::Role(person.role));
        changes.push(change("member", fields(), says, words));
    }
    let is_node_changed = old.is_node() != person.is_node();
    if is_node_changed {
        let (step, what) = if person.is_node() {
            (ChangeStep::HostsTeams, "an account that only hosts teams")
        } else {
            (ChangeStep::Person, "a person")
        };
        let words = format!("make {} {what}", person.id);
        changes.push(change("member", fields(), Says::step(step), words));
    }
}

/// The signed fields of a member that no words above say, one added later too: what is left when the ones with words
/// of their own are taken out.
fn rest_of(person: &Person, is_node_changed: bool) -> serde_json::Value {
    let mut rest = serde_json::to_value(person).expect("a member is JSON");
    if let Some(fields) = rest.as_object_mut() {
        for said in [
            "publicKey",
            "account",
            "role",
            "label",
            "devices",
            "formerly",
        ] {
            fields.remove(said);
        }
        if is_node_changed {
            fields.remove("kind");
        }
    }
    rest
}

/// Each id a member takes into its `formerly` or gives up: what was addressed to it then reaches, or no
/// longer reaches, that member. A seat of the version before is named with its label; any other id is
/// said to be no seat, since that is not what a claim is for.
fn claim_changes(
    before: &OrgDefinition,
    after: &OrgDefinition,
    old: &[Id],
    person: &Person,
    changes: &mut Vec<Change>,
) {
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
        let says = Says::Value(ChangeOutcome::Takes(seat_of(before, id)));
        let words = format!("{} takes {what}", person.id);
        changes.push(change(CLAIM, of(), says, words));
    }
    for id in old.iter().filter(|id| !person.formerly.contains(id)) {
        let says = Says::Value(ChangeOutcome::GivesUp(seat_of(after, id)));
        let words = format!("{} gives up {id}", person.id);
        changes.push(change(CLAIM, of(), says, words));
    }
}

/// The devices of a member against those of the version before, none for a member who is added: a device signs
/// decisions, so each is named.
fn device_changes(before: &[Device], person: &Person, changes: &mut Vec<Change>) {
    for device in &person.devices {
        let of = |fields: HistoryChange| {
            fields
                .with_id(&device.id)
                .with_name(&device.label)
                .with_member(person.id.clone())
                .with_place(&person.label)
        };
        match before.iter().find(|one| one.id == device.id) {
            None => {
                let label = printable(&device.label);
                changes.push(change(
                    "device",
                    of(added(ChangeSubject::Device)),
                    Says::InFields,
                    format!("add device {label} for {}", person.id),
                ));
            }
            Some(was) => {
                let mut said = Vec::new();
                if was.public_key != device.public_key {
                    let says = Says::step(ChangeStep::NewKey);
                    said.push((says, "replace the key of device"));
                }
                // Beside a new key, whatever else of the device differs is said too.
                let mut kept = was.clone();
                kept.public_key = device.public_key.clone();
                if &kept != device {
                    said.push((Says::InFields, "change device"));
                }
                for (says, what) in said {
                    let words = format!("{what} {} of {}", device.id, person.id);
                    let fields = of(changed(ChangeSubject::Device));
                    changes.push(change("device", fields, says, words));
                }
            }
        }
    }
    for device in before {
        if !person.devices.iter().any(|one| one.id == device.id) {
            let words = format!("remove device {} of {}", device.id, person.id);
            let fields = removed(ChangeSubject::Device)
                .with_id(&device.id)
                .with_name(&device.label)
                .with_member(person.id.clone())
                .with_place(&person.label);
            changes.push(change("device", fields, Says::InFields, words));
        }
    }
}
