//! A unit's targets (docs/protocol.md, "A unit's targets"): the value a KPI of the org should reach by a date, signed
//! into the definition by the root key. `agency target-set` and `target-clear` change them on the root's node; the
//! owner's app asks for the same change ("A target, from the owner's client"), which the root's node holds for the
//! owner's `agency root-sign` when its root key asks for presence and signs at once when it does not (`owner_changes`).
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs::amend;
use crate::owner_changes::{self, quoted, OwnerChange};
use crate::units::require_units;
use agency_proto::org::SignedOrg;
use agency_proto::refusal::RefusalCode;
use agency_proto::root_change::RootAnswer;
use agency_proto::target::{Target, MAX_TARGETS};
use agency_proto::{Id, OrgDefinition};

/// What the owner asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TargetChange {
    /// Gives `unit` this target, in place of the one it has for the same KPI.
    Set { unit: Id, target: Target },
    /// Takes the target of `unit` for `kpi` out.
    Clear { unit: Id, kpi: Id },
}

impl TargetChange {
    fn unit(&self) -> &Id {
        match self {
            Self::Set { unit, .. } | Self::Clear { unit, .. } => unit,
        }
    }

    fn held(self, by: Id) -> OwnerChange {
        match self {
            Self::Set { unit, target } => OwnerChange::SetTarget { by, unit, target },
            Self::Clear { unit, kpi } => OwnerChange::ClearTarget { by, unit, kpi },
        }
    }
}

/// Where `unit` is among the units as written, or why the change cannot be made there.
fn unit_at(body: &mut OrgDefinition, unit: &Id) -> Result<usize> {
    require_units(body)?;
    let org = body.org.clone();
    body.units_mut()
        .iter()
        .position(|one| &one.id == unit)
        .ok_or_else(|| Error::not_found(format!("no unit {unit} in org {org}")))
}

/// Gives `unit` `target`, replacing the target it has for the same KPI in the same version, so a target is changed in
/// one signed version and never left with none or with two. The KPI is one the org lists, and the org's limit holds.
pub(crate) fn put_target(body: &mut OrgDefinition, unit: &Id, target: Target) -> Result<()> {
    let at = unit_at(body, unit)?;
    if !body.kpis.iter().any(|one| one.id == target.kpi) {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!("the org lists no KPI {}", target.kpi),
        )
        .with_code(RefusalCode::KpiUnlisted));
    }
    let current = body.units_mut()[at].targets.clone();
    if current.contains(&target) {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!("unit {unit} already has that target for {}", target.kpi),
        )
        .with_code(RefusalCode::TargetExists));
    }
    let is_new = !current.iter().any(|one| one.kpi == target.kpi);
    let in_org: usize = body.units().map(|one| body.targets_of(&one.id).len()).sum();
    if is_new && in_org >= MAX_TARGETS {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!("the org has {MAX_TARGETS} targets already"),
        )
        .with_code(RefusalCode::TargetsFull));
    }
    let targets = if is_new {
        current.into_iter().chain([target]).collect()
    } else {
        let replace = |one: Target| {
            if one.kpi == target.kpi {
                target.clone()
            } else {
                one
            }
        };
        current.into_iter().map(replace).collect()
    };
    let changed = body.units_mut()[at].clone().with_targets(targets);
    body.units_mut()[at] = changed;
    Ok(())
}

/// Takes the target of `unit` for `kpi` out. A target that is not there is a state the change cannot take.
pub(crate) fn drop_target(body: &mut OrgDefinition, unit: &Id, kpi: &Id) -> Result<()> {
    let at = unit_at(body, unit)?;
    let current = body.units_mut()[at].targets.clone();
    if !current.iter().any(|one| &one.kpi == kpi) {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!("unit {unit} has no target for {kpi}"),
        )
        .with_code(RefusalCode::TargetMissing));
    }
    let kept = current.into_iter().filter(|one| &one.kpi != kpi).collect();
    let changed = body.units_mut()[at].clone().with_targets(kept);
    body.units_mut()[at] = changed;
    Ok(())
}

/// `agency target-set`: gives a unit a target, or a new value or date for the one it has for that KPI.
pub fn set(node: &Node, org: &Id, unit: &Id, target: Target) -> Result<SignedOrg> {
    amend(node, org, |body| put_target(body, unit, target))
}

/// `agency target-clear`: takes a unit's target for a KPI out.
pub fn clear(node: &Node, org: &Id, unit: &Id, kpi: &Id) -> Result<SignedOrg> {
    amend(node, org, |body| drop_target(body, unit, kpi))
}

/// Checks the owner's request against the org's definition and the nodes that must read the version, then holds it for
/// `agency root-sign` (`RootAnswer::Pending`) or, when the root key signs without asking, signs the version at once.
/// The same request again while one waits answers the same handle. A unit the definition does not name, in an org
/// written in units, is not found.
pub fn request(node: &Node, org: &Id, change: TargetChange) -> Result<RootAnswer> {
    let unit = change.unit().clone();
    let checks = |current: &OrgDefinition| {
        let is_named = current.is_in_units() && current.units().any(|one| one.id == unit);
        if is_named {
            Ok(())
        } else {
            Err(Error::not_found(format!("no unit {unit} in org {org}")))
        }
    };
    owner_changes::request(node, org, change.held(node.account()), checks)
}

/// The words of a target change, for the desk and the presence prompt. `current` is the org's definition now, when
/// there is one to read: it gives the unit's and the KPI's labels and the target being changed. Labels are text someone
/// wrote, so each is quoted; the value and the date have one form each and are shown as they are. `target` is `None`
/// for taking the target for `kpi` out.
pub(crate) fn words(
    unit: &Id,
    kpi: &Id,
    target: Option<&Target>,
    current: Option<&OrgDefinition>,
) -> String {
    let named = current.and_then(|body| body.units().find(|one| &one.id == unit));
    let unit_label = quoted(&named.map_or_else(|| unit.to_string(), |one| one.label));
    let kpi_named = current.and_then(|body| body.kpis.iter().find(|one| &one.id == kpi));
    let kpi_label = quoted(kpi_named.map_or(kpi.as_str(), |one| one.label.as_str()));
    let Some(target) = target else {
        return format!("take the target for {kpi_label} off unit {unit_label}");
    };
    let before = current.and_then(|body| body.targets_of(unit).iter().find(|one| &one.kpi == kpi));
    let to = format!("{} by {}", target.value.as_str(), target.by.as_str());
    match before {
        Some(old) => format!(
            "change the target of unit {unit_label} for {kpi_label} from {} by {} to {to}",
            old.value.as_str(),
            old.by.as_str()
        ),
        None => format!("set the target of unit {unit_label} for {kpi_label} to {to}"),
    }
}

/// The targets a unit holds, named as `held_by` names what keeps a unit from being removed.
pub(crate) fn held_targets(body: &OrgDefinition, unit: &Id) -> Vec<String> {
    let shown = |one: &Target| format!("target for {}", one.kpi);
    body.targets_of(unit).iter().map(shown).collect()
}
