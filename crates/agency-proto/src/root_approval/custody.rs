//! What custody a device must have to approve a draft (docs/protocol.md, "An approval from the owner's device", the
//! table of what an approval may sign). The rule is read from the two bodies, never from a kind the client names:
//!
//! - Never approved: a draft that changes the root's account, key, recovery key, pending recovery or sequencer key.
//!   Those are the root's own, signed at its terminal (`agency root-sign`, a recovery, a rotation).
//! - `Browser` or better: a draft whose only changes are a team's aims, a unit's targets, a unit's own weekly budget
//!   made lower, taking browsers out of who may write to a team's agents, and, in an org written in units, the changes
//!   of units, teams, agents and seats that `browser_rows` lists, when none of `exceptions` holds.
//! - Removing or renaming a device: at least the custody of the device it removes or renames (the device change's own
//!   rule, `custody_needs_presence`), so a browser never removes or renames the owner's phone.
//! - `Hardware`, for everything else: a person, a device added, a weekly budget raised, given where the unit had none,
//!   or taken away, a delegation made or changed, a team on a node that runs none of the org's,
//!   letting browsers write, the text and settings agents work by, and any field a later release adds, until this table
//!   lists it. Ending a delegation needs no more than `Browser`.
//!
//! The browser row is an allow-list over the bodies' JSON: whatever it does not erase must be equal, so a field no row
//! names needs the hardware.
use super::{browser_rows::with_rows, exceptions, past::OrgPast};
use crate::org::{Custody, Device, OrgDefinition, Person};
use crate::team_talk::{talk_custody_needs_presence, DEFAULT_TALK_CUSTODY};
use serde_json::Value;
use std::collections::HashSet;

/// Why a draft is approved by no device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NeverApproved {
    /// It changes the root's account or one of its keys.
    #[error(
        "a change of the root's account or keys is signed at the root's node, never on an approval"
    )]
    RootKeys,
    /// A body cannot be read as JSON.
    #[error("the draft cannot be read")]
    Unreadable,
}

/// The least custody of the device that may approve `draft` as the version after `newest`, in an org with this `past`.
pub fn approval_custody_needed(
    newest: &OrgDefinition,
    draft: &OrgDefinition,
    past: &OrgPast,
) -> Result<Custody, NeverApproved> {
    if root_keys(newest) != root_keys(draft) {
        return Err(NeverApproved::RootKeys);
    }
    let devices = device_custody_needed(newest, draft);
    let is_armed = !only_ends(&newest.root.delegations, &draft.root.delegations)
        || !only_ends(
            &newest.root.agent_delegations,
            &draft.root.agent_delegations,
        )
        || lets_browsers_write(newest, draft)
        || is_any_budget_raised(newest, draft)
        || devices.is_none()
        || exceptions::is_any(newest, draft, past)
        || !is_browser_row(newest, draft, past)?;
    if is_armed {
        return Ok(Custody::Hardware);
    }
    Ok(devices.map_or(Custody::Browser, at_least_browser))
}

fn at_least_browser(custody: Custody) -> Custody {
    if custody.rank() >= Custody::Browser.rank() {
        custody
    } else {
        Custody::Browser
    }
}

/// The root without its delegations: what an approval never changes.
fn root_keys(body: &OrgDefinition) -> crate::org::Root {
    crate::org::Root {
        delegations: vec![],
        agent_delegations: vec![],
        ..body.root.clone()
    }
}

/// Whether `after` only takes delegations out of `before`: each one it lists is one `before` lists, unchanged.
fn only_ends<T: PartialEq>(before: &[T], after: &[T]) -> bool {
    after.iter().all(|one| before.contains(one))
}

/// Whether some team of `draft` takes messages from browsers that it did not take in `newest`, or leaves its setting to
/// its node (which may let browsers write) where `newest` wrote one.
fn lets_browsers_write(newest: &OrgDefinition, draft: &OrgDefinition) -> bool {
    draft.teams().any(|team| {
        let before = newest.talk_custody(&team.id);
        let taken = before
            .clone()
            .unwrap_or_else(|| DEFAULT_TALK_CUSTODY.to_vec());
        match draft.talk_custody(&team.id) {
            Some(after) => talk_custody_needs_presence(&taken, &after),
            None => before.is_some(),
        }
    })
}

/// Whether some unit of `draft` may spend more in a week than in `newest`: its own weekly budget raised, given where
/// it had none, or taken away (no budget is no limit). Only a budget made lower is in the browser row.
fn is_any_budget_raised(newest: &OrgDefinition, draft: &OrgDefinition) -> bool {
    draft.units().any(|unit| {
        let before = newest
            .units()
            .find(|one| one.id == unit.id)
            .and_then(|one| one.weekly_budget_usd);
        match (before, unit.weekly_budget_usd) {
            (Some(before), Some(after)) => after > before,
            (None, None) => false,
            _ => true,
        }
    })
}

/// The custody the draft's device changes need: `Some(custody)` of the best kept device it removes or renames, or
/// `Some(File)` when it changes none; `None` when it adds a device, changes a device in anything but its label, or
/// revokes a key that is no removed device's (these are hardware).
fn device_custody_needed(newest: &OrgDefinition, draft: &OrgDefinition) -> Option<Custody> {
    let mut needed = Custody::File;
    let mut removed_keys = HashSet::new();
    for person in &newest.people {
        let after = draft
            .people
            .iter()
            .find(|one| one.account == person.account);
        let after_devices = after.map_or(&[][..], |one| &one.devices[..]);
        for device in &person.devices {
            match after_devices.iter().find(|one| one.id == device.id) {
                None => {
                    removed_keys.insert(&device.public_key);
                }
                Some(kept) if kept == device => continue,
                Some(kept) if is_only_renamed(device, kept) => {}
                Some(_) => return None,
            }
            needed = best(needed, device.custody());
        }
    }
    let is_device_added = draft.people.iter().any(|person| {
        let before = newest
            .people
            .iter()
            .find(|one| one.account == person.account);
        person.devices.iter().any(|device| !lists(before, device))
    });
    let before: HashSet<_> = newest.revoked.iter().collect();
    let after: HashSet<_> = draft.revoked.iter().collect();
    let expected: HashSet<_> = before.union(&removed_keys).copied().collect();
    (!is_device_added && after == expected).then_some(needed)
}

fn lists(person: Option<&Person>, device: &Device) -> bool {
    person.is_some_and(|one| one.devices.iter().any(|listed| listed.id == device.id))
}

fn is_only_renamed(before: &Device, after: &Device) -> bool {
    Device {
        label: after.label.clone(),
        ..before.clone()
    } == *after
}

fn best(one: Custody, other: Custody) -> Custody {
    if other.rank() > one.rank() {
        other
    } else {
        one
    }
}

/// Whether the two bodies are equal once the browser's changes of units, teams, agents and seats are taken (`with_rows`)
/// and the browser row's fields, the chain's own fields, and what the other rules
/// judge (delegations, who may write, devices and revoked keys) are erased from both.
fn is_browser_row(
    newest: &OrgDefinition,
    draft: &OrgDefinition,
    past: &OrgPast,
) -> Result<bool, NeverApproved> {
    match with_rows(newest, draft, past) {
        Some((moved, kept)) => Ok(erased(&moved)? == erased(&kept)?),
        None => Ok(false),
    }
}

fn erased(body: &OrgDefinition) -> Result<Value, NeverApproved> {
    let mut value = serde_json::to_value(body).map_err(|_| NeverApproved::Unreadable)?;
    let Value::Object(map) = &mut value else {
        return Err(NeverApproved::Unreadable);
    };
    for field in ["version", "prev", "at", "revoked"] {
        map.remove(field);
    }
    if let Some(Value::Object(root)) = map.get_mut("root") {
        root.remove("delegations");
        root.remove("agentDelegations");
    }
    for person in each(map.get_mut("people")) {
        person.remove("devices");
    }
    for unit in each(map.get_mut("units")) {
        unit.remove("targets");
        unit.remove("weeklyBudgetUsd");
        erase_aims(unit);
        if let Some(Value::Object(team)) = unit.get_mut("team") {
            team.remove("talk");
        }
    }
    for team in each(map.get_mut("teams")) {
        erase_aims(team);
    }
    Ok(value)
}

fn erase_aims(holder: &mut serde_json::Map<String, Value>) {
    if let Some(Value::Object(plan)) = holder.get_mut("plan") {
        plan.remove("aims");
    }
}

/// The objects of a JSON array, or none.
fn each(list: Option<&mut Value>) -> impl Iterator<Item = &mut serde_json::Map<String, Value>> {
    let items = match list {
        Some(Value::Array(items)) => items.iter_mut(),
        _ => [].iter_mut(),
    };
    items.filter_map(|item| match item {
        Value::Object(map) => Some(map),
        _ => None,
    })
}
