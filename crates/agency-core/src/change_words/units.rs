//! What a unit says beside its place in the org, and the lists a version keeps of what it took out, in words: who may
//! write to a team's agents, who owns and takes part in a team, a unit's targets, keys that stop being revoked, and
//! retired agent ids.
use super::says::{agent_of, person_of, Says};
use super::{added, change, changed, removed, Change};
use agency_proto::history::{ChangeOutcome, ChangeStep, ChangeSubject};
use agency_proto::{Custody, Id, OrgDefinition};
use std::collections::BTreeMap;

/// The kind of a change to a team: never only counted.
const TEAM: &str = "team";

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
        if old_part != new_part {
            let says = Says::SentenceOnly("it says that the list changed, and not how");
            let words = format!("change who takes part in team {id}");
            changes.push(change(TEAM, of(), says, words));
        }
    }
}

/// Who a unit says added it, which decides what that agent's key may take back.
fn adder_changes(before: &OrgDefinition, after: &OrgDefinition, changes: &mut Vec<Change>) {
    for unit in after.units() {
        let (Some(old), Some(new)) = (before.written_unit(&unit.id), after.written_unit(&unit.id))
        else {
            continue;
        };
        if old.added_by() == new.added_by() {
            continue;
        }
        let id = &unit.id;
        let about = if unit.team.is_some() {
            ChangeSubject::Team
        } else {
            ChangeSubject::Department
        };
        let (says, words) = match new.added_by() {
            None => (
                Says::step(ChangeStep::NoAdder),
                format!("say that no agent added unit {id}"),
            ),
            Some(agent) => (
                Says::Value(ChangeOutcome::AddedBy(agent_of(after, agent))),
                format!("say that agent {agent} added unit {id}"),
            ),
        };
        let fields = changed(about).with_id(id).with_name(&unit.label);
        changes.push(change(TEAM, fields, says, words));
    }
}

fn target_changes(before: &OrgDefinition, after: &OrgDefinition, changes: &mut Vec<Change>) {
    for unit in after.units() {
        let id = &unit.id;
        if before.targets_of(id) == after.targets_of(id) {
            continue;
        }
        let about = if unit.team.is_some() {
            ChangeSubject::Team
        } else {
            ChangeSubject::Department
        };
        let fields = changed(about).with_id(id).with_name(&unit.label);
        let words = format!("change the targets of unit {id}");
        let says = Says::SentenceOnly("it says that the list changed, and not how");
        changes.push(change("target", fields, says, words));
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
