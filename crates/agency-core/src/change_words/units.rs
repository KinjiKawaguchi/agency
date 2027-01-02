//! What a unit says beside its place in the org, and the lists a version keeps of what it took out, in words: who may
//! write to a team's agents, who owns and takes part in a team, a unit's targets, keys that stop being revoked, and
//! retired agent ids.
use super::entries::Entry;
use super::kpis::target_changes;
use super::says::{person_of, Says};
use super::teams::TEAM;
use super::{added, change, changed, removed, Change};
use agency_proto::history::{ChangeOutcome, ChangeStep, ChangeSubject, NamedId, Participant};
use agency_proto::{Custody, Id, OrgDefinition};
use std::collections::BTreeMap;

fn talk_changes(before: &OrgDefinition, after: &OrgDefinition, changes: &mut Vec<Change>) {
    for unit in after.units().filter(|unit| unit.team.is_some()) {
        let id = &unit.id;
        let now = after.talk_custody(id);
        if before.talk_custody(id) == now {
            continue;
        }
        let fields = changed(ChangeSubject::Team)
            .with_id(id)
            .with_name(&unit.label);
        let words = match &now {
            Some(custody) if custody.contains(&Custody::Browser) => {
                format!("let browsers write to the agents of team {id}")
            }
            Some(_) => format!("let only the hardware write to the agents of team {id}"),
            None => format!("set no rule for who may write to the agents of team {id}"),
        };
        let says = now.map_or(Says::step(ChangeStep::NoTalkCustody), |custody| {
            Says::Value(ChangeOutcome::TalkCustody(custody))
        });
        changes.push(change(TEAM, fields, says, words));
    }
}

/// A team's owner and who takes part in it, as the definition writes them.
fn parties(definition: &OrgDefinition, id: &Id) -> (Option<Id>, BTreeMap<Id, Id>) {
    definition
        .written_unit(id)
        .and_then(|unit| unit.team.as_ref())
        .map_or_else(Default::default, |team| {
            (team.owner.clone(), team.participants.clone())
        })
}

fn party_changes(before: &OrgDefinition, after: &OrgDefinition, changes: &mut Vec<Change>) {
    for unit in after.units().filter(|unit| unit.team.is_some()) {
        let id = &unit.id;
        let ((old_owner, old_part), (new_owner, new_part)) =
            (parties(before, id), parties(after, id));
        let of = || {
            changed(ChangeSubject::Team)
                .with_id(id)
                .with_name(&unit.label)
        };
        if old_owner != new_owner {
            let (says, words) = match new_owner {
                None => (
                    Says::step(ChangeStep::NoOwner),
                    format!("clear the owner of team {id}"),
                ),
                Some(owner) => (
                    Says::Value(ChangeOutcome::Owner(person_of(after, &owner))),
                    format!("make {owner} the owner of team {id}"),
                ),
            };
            changes.push(change(TEAM, of(), says, words));
        }
        let entry = Entry::new(TEAM, format!("team {id}"), of());
        for (name, now) in &new_part {
            let was = old_part.get(name);
            if was != Some(now) {
                changes.push(part_line(&entry, [before, after], name, was, now));
            }
        }
        for (name, was) in old_part
            .iter()
            .filter(|(name, _)| !new_part.contains_key(*name))
        {
            let knew = known_as(before, name, was);
            let words = format!(
                "no longer say that {name} of team {id} is {}",
                words_for(&knew)
            );
            let was = ChangeOutcome::TakesPart(knew);
            changes.push(entry.value_changed(was, ChangeOutcome::TakesNoPart(name.clone()), words));
        }
    }
}

/// Whom `definition` knows the participant `name` of a team as, which its parties give as `id`.
fn known_as(definition: &OrgDefinition, name: &Id, id: &Id) -> Participant {
    let agents = definition
        .agents()
        .iter()
        .map(|one| (ChangeSubject::Agent, &one.id, &one.label));
    let people = definition
        .people
        .iter()
        .map(|one| (ChangeSubject::Member, &one.id, &one.label));
    let seats = definition
        .seats
        .iter()
        .map(|one| (ChangeSubject::Seat, &one.id, &one.label));
    let externals = definition
        .externals
        .iter()
        .map(|one| (ChangeSubject::ExternalParty, &one.id, &one.label));
    let mut found = agents
        .chain(people)
        .chain(seats)
        .chain(externals)
        .filter(|one| one.1 == id);
    let (kind, label) = match (found.next(), found.next()) {
        (Some((kind, _, label)), None) => (Some(kind), Some(label.as_str())),
        _ => (None, None),
    };
    Participant::new(name.clone(), kind, NamedId::new(id.clone(), label))
}

fn words_for(one: &Participant) -> String {
    let kind = match one.kind {
        Some(ChangeSubject::Agent) => "agent ",
        Some(ChangeSubject::Member) => "member ",
        Some(ChangeSubject::Seat) => "seat ",
        Some(ChangeSubject::ExternalParty) => "external party ",
        _ => "",
    };
    format!("{kind}{}", one.known_as.id)
}

fn part_line(
    entry: &Entry,
    [before, after]: [&OrgDefinition; 2],
    name: &Id,
    was: Option<&Id>,
    now: &Id,
) -> Change {
    let known = known_as(after, name, now);
    let words = format!(
        "say that {name} of {} is {}",
        entry.words(),
        words_for(&known)
    );
    let now = ChangeOutcome::TakesPart(known);
    match was {
        None => entry.line(Says::Value(now), words),
        Some(was) => {
            let knew = known_as(before, name, was);
            let words = format!("{words}, and no longer {}", words_for(&knew));
            entry.value_changed(ChangeOutcome::TakesPart(knew), now, words)
        }
    }
}

/// Who a unit says added it, which decides what that agent's key may take back.
fn adder_changes(before: &OrgDefinition, after: &OrgDefinition, changes: &mut Vec<Change>) {
    for unit in after.units() {
        let Some(new) = after.written_unit(&unit.id) else {
            continue;
        };
        let old = before.written_unit(&unit.id);
        let id = &unit.id;
        let about = if unit.team.is_some() {
            ChangeSubject::Team
        } else {
            ChangeSubject::Department
        };
        let fields = changed(about).with_id(id).with_name(&unit.label);
        let entry = Entry::new(TEAM, format!("unit {id}"), fields);
        changes.extend(entry.added_by(after, old.and_then(|one| one.added_by()), new.added_by()));
    }
}

/// Keys a version revokes, and keys it takes back off the list, which enrol again.
fn revoked_changes(before: &OrgDefinition, after: &OrgDefinition, changes: &mut Vec<Change>) {
    let keys = |count: usize| match u32::try_from(count) {
        Ok(count) => Says::Value(ChangeOutcome::Keys(count)),
        Err(_) => Says::SentenceOnly("it says how many keys, more than the field holds"),
    };
    let missing = |from: &OrgDefinition, to: &OrgDefinition| {
        from.revoked
            .iter()
            .filter(|key| !to.revoked.contains(key))
            .count()
    };
    let revoked = missing(after, before);
    if revoked > 0 {
        let words = format!("revoke {revoked} key(s)");
        let fields = removed(ChangeSubject::RevokedKeys);
        changes.push(change("revoked key", fields, keys(revoked), words));
    }
    let restored = missing(before, after);
    if restored > 0 {
        let words = format!("stop revoking {restored} key(s)");
        let fields = added(ChangeSubject::RevokedKeys);
        changes.push(change("revoked key", fields, keys(restored), words));
    }
}

/// Agent ids a version retires without removing an agent here, and ids it lets be used again.
fn retired_changes(before: &OrgDefinition, after: &OrgDefinition, changes: &mut Vec<Change>) {
    let (old, new) = (before.retired_agents(), after.retired_agents());
    let is_removed_here = |id: &Id| {
        before.agents().iter().any(|one| &one.id == id)
            && !after.agents().iter().any(|one| &one.id == id)
    };
    for id in new.iter().filter(|id| !old.contains(id)) {
        // The removal of an agent is said, and retiring its id goes with it.
        if !is_removed_here(id) {
            let fields = changed(ChangeSubject::Agent).with_id(id);
            let says = Says::step(ChangeStep::IdRetired);
            let words = format!("retire the agent id {id}");
            changes.push(change("agent", fields, says, words));
        }
    }
    for id in old.iter().filter(|id| !new.contains(id)) {
        let fields = changed(ChangeSubject::Agent).with_id(id);
        let says = Says::step(ChangeStep::IdFreeAgain);
        let words = format!("let the agent id {id} be used again");
        changes.push(change("agent", fields, says, words));
    }
}

pub(super) fn unit_and_list_changes(
    before: &OrgDefinition,
    after: &OrgDefinition,
    changes: &mut Vec<Change>,
) {
    talk_changes(before, after, changes);
    party_changes(before, after, changes);
    adder_changes(before, after, changes);
    target_changes(before, after, changes);
    revoked_changes(before, after, changes);
    retired_changes(before, after, changes);
}
