//! The owner's take-back of an agent-held delegation (agency#2024), on the root's node: one version the root key signs
//! that returns everything the delegation may change to an earlier version, and in the same step the suspension of the
//! key of the unit and of every delegation below it. What the delegation cannot change is not touched.
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs::{amend, refuse_departed_proof_key};
use crate::ports::SuspendedKey;
use crate::unit_delegations::root_only;
use agency_proto::agent_unit_keys::{delegation_of, taken_back};
use agency_proto::org::{OrgDefinition, SignedOrg};
use agency_proto::unit_keys::subtree;
use agency_proto::Id;
use std::collections::BTreeSet;

/// What a take-back would do, for the owner to read before the key signs it.
#[derive(Debug, PartialEq, Eq)]
pub struct TakeBackPlan {
    /// The version the reach returns to.
    pub target: u64,
    /// The difference, as words: what the take-back adds, removes and changes. Empty when the reach is as it was.
    pub lines: Vec<String>,
    /// The units whose keys are suspended with it: the unit and every unit below it that holds a delegation, now or in
    /// the version the reach returns to.
    pub suspends: Vec<Id>,
}

/// What a take-back did.
#[derive(Debug)]
pub struct TakenBack {
    /// The version the root key signed, or `None` when the reach was as it was and only the keys were suspended.
    pub doc: Option<SignedOrg>,
    pub plan: TakeBackPlan,
}

/// What taking back the delegation of `unit` to `version` (default: the version before the newest one this unit's key
/// signed) would do.
pub fn plan(node: &Node, org: &Id, unit: &Id, version: Option<u64>) -> Result<TakeBackPlan> {
    let current = root_only(node, org)?;
    let delegation = delegation_of(&current.body, unit).ok_or_else(|| {
        Error::new(
            ErrorKind::NotFound,
            format!("unit {unit} of org {org} is delegated to no agent"),
        )
    })?;
    let target = match version {
        Some(version) => version,
        None => version_before_the_keys_newest(node, &current, unit)?,
    };
    let earlier = earlier_version(node, &current, target)?;
    let since = versions_since(node, &current, target)?;
    let restored = taken_back(current.body.clone(), &earlier.body, &since, delegation);
    // The owner reads the refusal before the key is asked for.
    refuse_departed_proof_key(&current.body, &restored)?;
    let mut suspends: Vec<Id> = keys_in_reach(&current.body, &restored, unit)
        .into_iter()
        .map(|one| one.unit)
        .collect();
    suspends.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    suspends.dedup();
    Ok(TakeBackPlan {
        target,
        lines: difference(&current.body, &restored),
        suspends,
    })
}

/// The keys a take-back of `unit` suspends: of the unit and of every delegation below it, as they are in `current` and as
/// they are in `restored`, since the earlier version may bring back a delegation, or the key one had then.
fn keys_in_reach(
    current: &OrgDefinition,
    restored: &OrgDefinition,
    unit: &Id,
) -> Vec<SuspendedKey> {
    let in_one = |definition: &OrgDefinition| {
        let below = subtree(definition, unit);
        let delegations = definition.root.agent_delegations.iter();
        delegations
            .filter(|one| below.contains(&one.unit))
            .map(|one| SuspendedKey::new(one.unit.clone(), one.public_key.clone()))
            .collect::<Vec<_>>()
    };
    let now = in_one(current);
    let brought_back = in_one(restored);
    let others = brought_back.into_iter().filter(|one| !now.contains(one));
    now.iter().cloned().chain(others).collect()
}

/// Signs the take-back `plan` names, and suspends the keys of the units it lists. The keys are suspended first, so that the holder
/// cannot sign on the version before this one while it is signed; they are let again when the signing fails.
pub fn take_back(node: &Node, org: &Id, unit: &Id, plan: TakeBackPlan) -> Result<TakenBack> {
    let current = root_only(node, org)?;
    let delegation = delegation_of(&current.body, unit).cloned().ok_or_else(|| {
        Error::new(
            ErrorKind::NotFound,
            format!("unit {unit} has no delegation"),
        )
    })?;
    let earlier = earlier_version(node, &current, plan.target)?;
    let since = versions_since(node, &current, plan.target)?;
    let was_suspended = node.store().suspended_unit_keys(org)?;
    let restored = taken_back(current.body.clone(), &earlier.body, &since, &delegation);
    let newly: Vec<SuspendedKey> = keys_in_reach(&current.body, &restored, unit)
        .into_iter()
        .filter(|one| !was_suspended.contains(one))
        .collect();
    for key in &newly {
        node.store().set_unit_key_suspended(org, key, true)?;
    }
    let signed = if plan.lines.is_empty() {
        Ok(None)
    } else {
        amend(node, org, |body| {
            *body = taken_back(body.clone(), &earlier.body, &since, &delegation);
            Ok(())
        })
        .map(Some)
    };
    match signed {
        Ok(doc) => Ok(TakenBack { doc, plan }),
        Err(error) => {
            for key in &newly {
                let _ = node.store().set_unit_key_suspended(org, key, false);
            }
            Err(error)
        }
    }
}

/// The version `target` of `current`'s org, which must be one before `current`.
fn earlier_version(node: &Node, current: &SignedOrg, target: u64) -> Result<SignedOrg> {
    let org = &current.body.org;
    if target >= current.body.version {
        return Err(Error::bad_request(format!(
            "version {target} of org {org} is not before the newest, {}",
            current.body.version
        )));
    }
    let earlier = node.store().load_org_version(org, target)?.ok_or_else(|| {
        Error::not_found(format!("this node kept no version {target} of org {org}"))
    })?;
    if !earlier.body.is_in_units() {
        return Err(Error::bad_request(format!(
            "version {target} of org {org} is not in units"
        )));
    }
    Ok(earlier)
}

/// The versions of `current`'s org this node kept after `target`, up to `current`, in order: what the take-back reads to
/// tell which ids a list lost to a version of a delegated key.
fn versions_since(node: &Node, current: &SignedOrg, target: u64) -> Result<Vec<SignedOrg>> {
    let org = &current.body.org;
    crate::kept_versions::kept_among(node, org, target + 1..=current.body.version).collect()
}

/// The version before the newest one the key of `unit` signed.
fn version_before_the_keys_newest(node: &Node, current: &SignedOrg, unit: &Id) -> Result<u64> {
    let org = &current.body.org;
    let newest = crate::kept_versions::kept_among(node, org, (1..=current.body.version).rev())
        .find(|doc| {
            doc.as_ref()
                .map_or(true, |doc| doc.unit.as_ref() == Some(unit))
        })
        .transpose()?
        .map(|doc| doc.body.version);
    match newest {
        Some(version) => Ok(version.saturating_sub(1)),
        None => Err(Error::new(
            ErrorKind::Conflict,
            format!(
                "the key of unit {unit} signed no version of org {org}: name one with --version"
            ),
        )),
    }
}

/// What `after` has that `before` has not, and the other way round, by id, in words.
fn difference(before: &OrgDefinition, after: &OrgDefinition) -> Vec<String> {
    let (mut old_units, mut new_units) = (before.clone(), after.clone());
    let mut lines = BTreeSet::new();
    compare(
        &mut lines,
        "unit",
        &keyed(
            old_units
                .units_mut()
                .iter()
                .map(|one| (one.id.to_string(), one)),
        ),
        &keyed(
            new_units
                .units_mut()
                .iter()
                .map(|one| (one.id.to_string(), one)),
        ),
    );
    compare(
        &mut lines,
        "agent",
        &keyed(before.agents().iter().map(|one| (one.id.to_string(), one))),
        &keyed(after.agents().iter().map(|one| (one.id.to_string(), one))),
    );
    compare(
        &mut lines,
        "external party",
        &keyed(before.externals.iter().map(|one| (one.id.to_string(), one))),
        &keyed(after.externals.iter().map(|one| (one.id.to_string(), one))),
    );
    compare(
        &mut lines,
        "seat",
        &keyed(before.seats.iter().map(|one| (one.id.to_string(), one))),
        &keyed(after.seats.iter().map(|one| (one.id.to_string(), one))),
    );
    compare(
        &mut lines,
        "agent delegation of the unit",
        &keyed(
            before
                .root
                .agent_delegations
                .iter()
                .map(|one| (one.unit.to_string(), one)),
        ),
        &keyed(
            after
                .root
                .agent_delegations
                .iter()
                .map(|one| (one.unit.to_string(), one)),
        ),
    );
    compare(
        &mut lines,
        "member",
        &keyed(before.people.iter().map(|one| (one.id.to_string(), one))),
        &keyed(after.people.iter().map(|one| (one.id.to_string(), one))),
    );
    lines.into_iter().collect()
}
fn keyed<'a, T>(items: impl Iterator<Item = (String, &'a T)>) -> Vec<(String, &'a T)> {
    items.collect()
}

fn compare<T: PartialEq>(
    lines: &mut BTreeSet<String>,
    kind: &str,
    before: &[(String, &T)],
    after: &[(String, &T)],
) {
    for (id, old) in before {
        match after.iter().find(|(other, _)| other == id) {
            None => lines.insert(format!("removes the {kind} {id}")),
            Some((_, new)) if new != old => {
                lines.insert(format!("returns the {kind} {id} to what it was"))
            }
            Some(_) => false,
        };
    }
    for (id, _) in after {
        if before.iter().all(|(other, _)| other != id) {
            lines.insert(format!("brings back the {kind} {id}"));
        }
    }
}
