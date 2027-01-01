//! Members, in words: a new member, a new key or role, devices, and the ids a member takes (`formerly`).
use super::entries::Entry;
use super::places::put_in;
use super::says::{seat_of, Says};
use super::{added, change, changed, removed, Change, CLAIM};
use agency_proto::history::{ChangeOutcome, ChangeStep, ChangeSubject, HistoryChange};
use agency_proto::org::{printable, Custody, Device, HostedBy, Person, Role};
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
        changes.extend(member_lines([before, after], old, person));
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

/// What changed of a member beside its account, its role, its devices and the ids it takes.
fn member_lines(both: [&OrgDefinition; 2], old: &Person, person: &Person) -> Vec<Change> {
    let [before, after] = both;
    let fields = member_fields(person, changed(ChangeSubject::Member));
    let entry = Entry::new("member", format!("member {}", person.id), fields);
    let (was, now) = (before.unit_of(old), after.unit_of(person));
    let is_node_changed = old.is_node() != person.is_node();
    let moved = after.person_in(old.clone(), now.clone());
    let hosted = (old.hosted_by != person.hosted_by).then(|| {
        let (step, verb) = match person.hosted_by {
            Some(HostedBy::Root) => (ChangeStep::HostedByRoot, "let"),
            None => (ChangeStep::NotHostedByRoot, "no longer let"),
        };
        let words = format!("{verb} the root's node host member {}", person.id);
        entry.line(Says::step(step), words)
    });
    let is_said = rest_of(&moved, is_node_changed) == rest_of(person, is_node_changed);
    [
        hosted,
        entry.moved(both, was.as_ref(), now.as_ref()),
        entry.renamed(&old.label, &person.label),
        entry.asked(&old.ask_about, &person.ask_about),
        (!is_said).then(|| entry.changed_otherwise()),
    ]
    .into_iter()
    .flatten()
    .collect()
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
    if old.public_key != person.public_key {
        changes.push(change(
            "member",
            fields(),
            Says::step(ChangeStep::NewKey),
            format!("replace the key of member {}", person.id),
        ));
    }
    if old.account != person.account {
        let (was, now) = (&old.account, &person.account);
        let words = format!(
            "move member {} from account {was} to account {now}",
            person.id
        );
        let fields = fields().with_was(ChangeOutcome::Account(was.clone()));
        let says = Says::Value(ChangeOutcome::Account(now.clone()));
        changes.push(change("member", fields, says, words));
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
            "askAbout",
            "hostedBy",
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
                let words = format!("device {} of {}", device.id, person.id);
                let entry = Entry::new("device", words, of(changed(ChangeSubject::Device)));
                changes.extend(device_lines(&entry, was, device));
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

/// Each thing of a device that changed, where its key is kept among them: who may approve what rests on it.
fn device_lines(entry: &Entry, was: &Device, now: &Device) -> Vec<Change> {
    let device = entry.words();
    let mut said = was.clone();
    said.label = now.label.clone();
    said.public_key = now.public_key.clone();
    said.added_at = now.added_at.clone();
    said.custody = now.custody;
    let key = (was.public_key != now.public_key).then(|| {
        let words = format!("replace the key of {device}");
        entry.line(Says::step(ChangeStep::NewKey), words)
    });
    let kept = (was.custody != now.custody).then(|| {
        let (from, to) = (custody_words(was.custody), custody_words(now.custody));
        let words = format!("change where the key of {device} is kept, from {from} to {to}");
        entry.from_to(custody(was.custody), custody(now.custody), words)
    });
    let added = (was.added_at != now.added_at).then(|| {
        let (from, to) = (was.added_at.as_str(), now.added_at.as_str());
        let words = format!("change when {device} was added, from {from} to {to}");
        let value = |at: &str| ChangeOutcome::AddedAt(at.to_owned());
        entry.from_to(value(from), value(to), words)
    });
    [
        key,
        kept,
        added,
        entry.renamed(&was.label, &now.label),
        (&said != now).then(|| entry.changed_otherwise()),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn custody(custody: Option<Custody>) -> ChangeOutcome {
    custody.map_or(
        ChangeOutcome::Step(ChangeStep::NoCustody),
        ChangeOutcome::Custody,
    )
}

fn custody_words(custody: Option<Custody>) -> &'static str {
    match custody {
        Some(Custody::Hardware) => "hardware",
        Some(Custody::Browser) => "a browser",
        Some(Custody::File) => "a file",
        None => "no place stated",
    }
}
