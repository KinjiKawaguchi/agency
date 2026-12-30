//! What an org measures (its KPIs) and what a team's plan aims at, changed on the root key's node like the
//! rest of the definition: the next version, signed (`orgs::amend`). Only labels and ids are here; the
//! numbers are business data kept on the owner's node and never in the definition.
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs::amend;
use agency_proto::org::{SignedOrg, TeamPlan};
use agency_proto::outcome::{Aim, GoodWhen, Kpi, KpiUnit, MAX_AIMS};
use agency_proto::refusal::RefusalCode;
use agency_proto::{Id, OrgDefinition};

/// What to change in a KPI. `None` leaves a field as it is.
#[derive(Clone, Debug, Default)]
pub struct Change {
    pub label: Option<String>,
    pub unit: Option<KpiUnit>,
    pub good_when: Option<GoodWhen>,
    /// Whether a team whose plan aims at the KPI may be shown its latest number (`Kpi::shown_to_teams`).
    pub shown_to_teams: Option<bool>,
}

fn not_found(what: &str, id: &Id, org: &Id) -> Error {
    Error::not_found(format!("no {what} {id} in org {org}"))
}

fn find_kpi<'a>(body: &'a mut OrgDefinition, id: &Id) -> Result<&'a mut Kpi> {
    let org = body.org.clone();
    body.kpis
        .iter_mut()
        .find(|kpi| &kpi.id == id)
        .ok_or_else(|| not_found("KPI", id, &org))
}

/// States a KPI of the org. Its id must be new.
pub fn add(node: &Node, org: &Id, kpi: Kpi) -> Result<SignedOrg> {
    amend(node, org, |body| put_kpi(body, kpi))
}

/// Puts `kpi` in the definition under a new id.
pub(crate) fn put_kpi(body: &mut OrgDefinition, kpi: Kpi) -> Result<()> {
    if body.kpis.iter().any(|one| one.id == kpi.id) {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!("KPI {} already exists", kpi.id),
        )
        .with_code(RefusalCode::KpiExists));
    }
    body.kpis.push(kpi);
    Ok(())
}

/// Changes a KPI's label, unit, or direction. A KPI's kind and id stay: the numbers kept for it on the
/// owner's node are filed under them.
pub fn change(node: &Node, org: &Id, id: &Id, change: Change) -> Result<SignedOrg> {
    amend(node, org, |body| {
        let kpi = find_kpi(body, id)?;
        let before = kpi.clone();
        if let Some(label) = change.label {
            kpi.label = label;
        }
        if let Some(unit) = change.unit {
            kpi.unit = unit;
        }
        if let Some(good_when) = change.good_when {
            kpi.good_when = good_when;
        }
        if let Some(shown) = change.shown_to_teams {
            kpi.shown_to_teams = shown;
        }
        if *kpi == before {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("KPI {id} is already like that"),
            )
            .with_code(RefusalCode::KpiUnchanged));
        }
        Ok(())
    })
}

/// Takes a KPI out of the definition. Refused while a team's plan aims at it or a unit has a target for it, which
/// names the teams or the units.
pub fn remove(node: &Node, org: &Id, id: &Id) -> Result<SignedOrg> {
    amend(node, org, |body| {
        check_removal(body, id)?;
        let before = body.kpis.len();
        body.kpis.retain(|kpi| &kpi.id != id);
        if body.kpis.len() == before {
            return Err(not_found("KPI", id, &body.org));
        }
        Ok(())
    })
}

/// A KPI referenced by a plan or a target stays until the reference is cleared.
pub(crate) fn check_removal(body: &OrgDefinition, id: &Id) -> Result<()> {
    let aimed_by: Vec<String> = body
        .teams()
        .filter(|team| {
            let aims = team.plan.iter().flat_map(|plan| &plan.aims);
            aims.into_iter().any(|aim| &aim.kpi == id)
        })
        .map(|team| team.id.to_string())
        .collect();
    if !aimed_by.is_empty() {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!(
                "KPI {id} is still aimed at by team {}; take the aim out first (plan-unaim)",
                aimed_by.join(", ")
            ),
        )
        .with_code(RefusalCode::KpiStillAimed));
    }
    let targeted_by: Vec<String> = body
        .units()
        .filter(|unit| {
            body.targets_of(&unit.id)
                .iter()
                .any(|target| &target.kpi == id)
        })
        .map(|unit| unit.id.to_string())
        .collect();
    if !targeted_by.is_empty() {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!(
                "KPI {id} is still the target of unit {}; take the target out first (target-clear)",
                targeted_by.join(", ")
            ),
        )
        .with_code(RefusalCode::KpiStillTargeted));
    }
    Ok(())
}

/// Changes the plan of `team` through `change`, written back to the definition. A team with no plan has no aims.
fn edit_plan<T>(
    body: &mut OrgDefinition,
    team: &Id,
    change: impl FnOnce(&mut TeamPlan) -> Result<T>,
) -> Result<T> {
    let org = body.org.clone();
    let place = body
        .team(team)
        .ok_or_else(|| not_found("team", team, &org))?;
    let mut plan = place.plan.clone().ok_or_else(|| {
        Error::new(
            ErrorKind::Conflict,
            format!("team {team} has no plan; set one with team-plan first"),
        )
        .with_code(RefusalCode::PlanMissing)
    })?;
    let done = change(&mut plan)?;
    body.put_team(place.with_plan(Some(plan)))
        .map_err(Error::bad_request)?;
    Ok(done)
}

/// States that a team's plan aims `epic` (an item reference) at a KPI of the org. With `replaces`, the aim of `epic`
/// at that KPI is taken out in the same change, so a project's aim moves from one KPI to another in one version.
pub(crate) fn put_aim(
    body: &mut OrgDefinition,
    team: &Id,
    epic: &str,
    kpi: &Id,
    replaces: Option<&Id>,
) -> Result<()> {
    if !body.kpis.iter().any(|one| &one.id == kpi) {
        return Err(not_found("KPI", kpi, &body.org));
    }
    if let Some(old) = replaces {
        if !body.kpis.iter().any(|one| &one.id == old) {
            return Err(not_found("KPI", old, &body.org));
        }
    }
    edit_plan(body, team, |plan| {
        if let Some(old) = replaces {
            let before = plan.aims.len();
            plan.aims
                .retain(|aim| !(aim.epic == epic && &aim.kpi == old));
            if plan.aims.len() == before {
                return Err(Error::new(
                    ErrorKind::Conflict,
                    format!("team {team} does not aim {epic} at {old}"),
                )
                .with_code(RefusalCode::AimMissing));
            }
        }
        let aim = Aim {
            epic: epic.to_owned(),
            kpi: kpi.clone(),
        };
        if plan.aims.contains(&aim) {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("team {team} already aims {} at {kpi}", aim.epic),
            )
            .with_code(RefusalCode::AimExists));
        }
        if plan.aims.len() >= MAX_AIMS {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("team {team} has {MAX_AIMS} aims already"),
            )
            .with_code(RefusalCode::AimsFull));
        }
        plan.aims.push(aim);
        Ok(())
    })
}

/// Takes an aim out of a team's plan.
pub(crate) fn drop_aim(body: &mut OrgDefinition, team: &Id, epic: &str, kpi: &Id) -> Result<()> {
    edit_plan(body, team, |plan| {
        let before = plan.aims.len();
        plan.aims
            .retain(|aim| !(aim.epic == epic && &aim.kpi == kpi));
        if plan.aims.len() == before {
            return Err(Error::not_found(format!(
                "team {team} does not aim {epic} at {kpi}"
            )));
        }
        Ok(())
    })
}

/// States that a team's plan aims `epic` (an item reference) at a KPI of the org.
pub fn aim(node: &Node, org: &Id, team: &Id, epic: String, kpi: &Id) -> Result<SignedOrg> {
    amend(node, org, |body| put_aim(body, team, &epic, kpi, None))
}

/// Takes an aim out of a team's plan.
pub fn unaim(node: &Node, org: &Id, team: &Id, epic: &str, kpi: &Id) -> Result<SignedOrg> {
    amend(node, org, |body| drop_aim(body, team, epic, kpi))
}
