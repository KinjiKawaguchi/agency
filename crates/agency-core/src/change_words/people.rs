//! Members, in words: a new member, a new key or role, devices, and the ids a member takes (`formerly`).
use super::entries::{named_in, quoted, unit_field, Entry};
use super::places::put_in;
use super::says::{seat_of, Says};
use super::{added, change, changed, removed, Change, CLAIM};
use agency_proto::history::{ChangeOutcome, ChangeStep, ChangeSubject, HistoryChange};
use agency_proto::org::{Custody, Device, HostedBy, Person, Role};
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
            changes.extend(first_member_lines(person));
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

/// The fields of a member that have lines of their own, beside the unit it is in and its kind.
const SAID_OF_A_MEMBER: [&str; 8] = [
    "publicKey",
    "account",
    "role",
    "label",
    "devices",
    "formerly",
    "askAbout",
    "hostedBy",
];

/// What changed of a member beside its account, its role, its devices and the ids it takes.
fn member_lines(both: [&OrgDefinition; 2], old: &Person, person: &Person) -> Vec<Change> {
    let [before, after] = both;
    let fields = member_fields(person, changed(ChangeSubject::Member));
    let entry = Entry::new("member", format!("member {}", person.id), fields);
    let (was, now) = (before.unit_of(old), after.unit_of(person));
    let hosted = (old.hosted_by != person.hosted_by).then(|| hosted_line(&entry, person));
    // The line on hosting teams only says a kind that comes or goes. Any other kind, which a later release may add, is left
    // to `beside`, so that it does not go unsaid.
    let kind = (old.is_node() != person.is_node()).then_some("kind");
    let said: Vec<&str> = SAID_OF_A_MEMBER
        .into_iter()
        .chain([unit_field(after)])
        .chain(kind)
        .collect();
    [
        hosted,
        entry.moved(both, was.as_ref(), now.as_ref()),
        entry.renamed(&old.label, &person.label),
        entry.asked(&old.ask_about, &person.ask_about),
        entry.beside(&said, old, person),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn role_line(person: &Person) -> Change {
    let role = if person.role == Role::Answerer {
        "an answerer"
    } else {
        "a member"
    };
    let words = format!("make {} {role}", person.id);
    let says = Says::Value(ChangeOutcome::Role(person.role));
    let fields = member_fields(person, changed(ChangeSubject::Member));
    change("member", fields, says, words)
}

fn hosted_line(entry: &Entry, person: &Person) -> Change {
    let (step, verb) = match person.hosted_by {
        Some(HostedBy::Root) => (ChangeStep::HostedByRoot, "let"),
        None => (ChangeStep::NotHostedByRoot, "no longer let"),
    };
    let words = format!("{verb} the root's node host member {}", person.id);
    entry.line(Says::step(step), words)
}

/// What a member who is added brings beside the name, the unit, the role and the kind, which the line that adds them says,
/// and beside their devices and the ids they take. The account is said where it is another word than the member's id, and the
/// role of an account that only hosts teams where it may answer, since the line that adds it says only what it is for.
fn first_member_lines(person: &Person) -> Vec<Change> {
    let fields = member_fields(person, changed(ChangeSubject::Member));
    let entry = Entry::new("member", format!("member {}", person.id), fields);
    let account = (person.account != person.id).then(|| {
        let words = format!("let account {} act as member {}", person.account, person.id);
        entry.line(
            Says::Value(ChangeOutcome::Account(person.account.clone())),
            words,
        )
    });
    let role = (person.is_node() && person.role == Role::Answerer).then(|| role_line(person));
    let hosted = person
        .hosted_by
        .is_some()
        .then(|| hosted_line(&entry, person));
    [account, role, hosted, entry.asked(&[], &person.ask_about)]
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
    let words = format!(
        "add member {} {}{role}",
        person.id,
        named_in(&person.label, &fields)
    );
    change("member", fields, says, words)
}

fn account_changes(old: &Person, person: &Person, changes: &mut Vec<Change>) {
    let fields = || member_fields(person, changed(ChangeSubject::Member));
    if old.public_key != person.public_key {
        let id = &person.id;
        let (step, words) = match (&old.public_key, &person.public_key) {
            (None, _) => (ChangeStep::FirstKey, format!("give member {id} a key")),
            (Some(_), None) => (
                ChangeStep::NoKey,
                format!("take the key of member {id} away"),
            ),
            (Some(_), Some(_)) => (
                ChangeStep::NewKey,
                format!("replace the key of member {id}"),
            ),
        };
        changes.push(change("member", fields(), Says::step(step), words));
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
        changes.push(role_line(person));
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
            Some(seat) => format!("seat {id} ({})", quoted(&seat.label)),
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
        let words = format!("device {} of {}", device.id, person.id);
        let entry = Entry::new("device", words, of(changed(ChangeSubject::Device)));
        match before.iter().find(|one| one.id == device.id) {
            None => {
                let words = format!("add device {} for {}", quoted(&device.label), person.id);
                let fields = of(added(ChangeSubject::Device));
                changes.push(change("device", fields, Says::InFields, words));
                changes.push(first_custody(&entry, device));
            }
            Some(was) => changes.extend(device_lines(&entry, was, device)),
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

/// Where the key of a device that is added is kept, also where nothing says so: what rests on it goes by that.
fn first_custody(entry: &Entry, device: &Device) -> Change {
    let of = entry.words();
    let words = match device.custody {
        Some(_) => format!("keep the key of {of} in {}", custody_words(device.custody)),
        None => format!("state no place where the key of {of} is kept"),
    };
    entry.line(Says::Value(custody(device.custody)), words)
}

/// Each thing of a device that changed, where its key is kept among them: who may approve what rests on it.
fn device_lines(entry: &Entry, was: &Device, now: &Device) -> Vec<Change> {
    let device = entry.words();
    let said = ["publicKey", "custody", "addedAt", "label"];
    let key = (was.public_key != now.public_key).then(|| {
        let words = format!("replace the key of {device}");
        entry.line(Says::step(ChangeStep::NewKey), words)
    });
    let kept = (was.custody != now.custody).then(|| {
        let (from, to) = (custody_words(was.custody), custody_words(now.custody));
        let words = format!("change where the key of {device} is kept, from {from} to {to}");
        entry.value_changed(custody(was.custody), custody(now.custody), words)
    });
    let added = (was.added_at != now.added_at).then(|| {
        let (from, to) = (was.added_at.as_str(), now.added_at.as_str());
        let words = format!("change when {device} was added, from {from} to {to}");
        let value = |at: &str| ChangeOutcome::AddedAt(at.to_owned());
        entry.value_changed(value(from), value(to), words)
    });
    [
        key,
        kept,
        added,
        entry.renamed(&was.label, &now.label),
        entry.beside(&said, was, now),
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
