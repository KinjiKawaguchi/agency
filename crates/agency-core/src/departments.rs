//! An org's departments, the department each team is in, and what the org intends for each team. Like everything in an org's definition,
//! only the root key's node changes them, by signing the next version (`orgs::amend`).
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs::amend;
use agency_proto::org::{Department, SignedOrg, TeamPlan, MAX_WEEKLY_BUDGET_USD};
use agency_proto::{Id, OrgDefinition};

/// What to change in a department. `None` leaves a field as it is; `Some(None)` clears it.
#[derive(Clone, Debug, Default)]
pub struct Change {
    pub label: Option<String>,
    pub parent: Option<Option<Id>>,
    pub head: Option<Option<Id>>,
}

fn not_found(what: &str, id: &Id, org: &Id) -> Error {
    Error::not_found(format!("no {what} {id} in org {org}"))
}

/// The parent is a department of the org, and the head one of its members (by member id).
fn check_links(body: &OrgDefinition, department: &Department) -> Result<()> {
    if let Some(parent) = &department.parent {
        if body.group(parent).is_none() {
            return Err(not_found("department", parent, &body.org));
        }
    }
    if let Some(head) = &department.head {
        if !body.people.iter().any(|one| &one.id == head) {
            return Err(not_found("member", head, &body.org));
        }
    }
    Ok(())
}

pub fn add(node: &Node, org: &Id, department: Department) -> Result<SignedOrg> {
    amend(node, org, |body| {
        if body.group(&department.id).is_some() {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("department {} already exists", department.id),
            ));
        }
        check_links(body, &department)?;
        body.departments_mut().push(department);
        Ok(())
    })
}

/// Changes a department's label, parent, or head. A parent that would put the department under
/// itself is refused by the definition's own check.
pub fn change(node: &Node, org: &Id, id: &Id, change: Change) -> Result<SignedOrg> {
    amend(node, org, |body| {
        let index = body
            .departments_mut()
            .iter()
            .position(|one| &one.id == id)
            .ok_or_else(|| not_found("department", id, org))?;
        let mut department = body.departments_mut()[index].clone();
        if let Some(label) = change.label {
            department.label = label;
        }
        if let Some(parent) = change.parent {
            department.parent = parent;
        }
        if let Some(head) = change.head {
            department.head = head;
        }
        check_links(body, &department)?;
        body.departments_mut()[index] = department;
        Ok(())
    })
}

/// Removes a department that nothing is in: no department under it, and no member, seat, or team in it.
pub fn remove(node: &Node, org: &Id, id: &Id) -> Result<SignedOrg> {
    amend(node, org, |body| {
        if body.group(id).is_none() {
            return Err(not_found("department", id, org));
        }
        let is_here = |department: &Option<Id>| department.as_ref() == Some(id);
        let children = body.groups().filter(|one| is_here(&one.parent));
        let people = body.people.iter().filter(|one| is_here(&body.unit_of(one)));
        let seats = body
            .seats
            .iter()
            .filter(|one| is_here(&body.seat_unit(one)));
        let agents = body.agents().iter().filter(|one| is_here(&one.unit));
        let teams = body.teams().filter(|one| is_here(&one.department));
        let in_it: Vec<String> = children
            .map(|one| format!("department {}", one.id))
            .chain(people.map(|one| format!("member {}", one.id)))
            .chain(seats.map(|one| format!("seat {}", one.id)))
            .chain(agents.map(|one| format!("agent {}", one.id)))
            .chain(teams.map(|one| format!("team {}", one.id)))
            .collect();
        if !in_it.is_empty() {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("department {id} still holds {}", in_it.join(", ")),
            ));
        }
        if body.is_in_units() {
            body.units_mut().retain(|one| &one.id != id);
        } else {
            body.departments_mut().retain(|one| &one.id != id);
        }
        Ok(())
    })
}

/// Puts a team in a department, or with `None` in none.
pub fn place_team(node: &Node, org: &Id, team: &Id, department: Option<Id>) -> Result<SignedOrg> {
    amend(node, org, |body| {
        if let Some(department) = &department {
            if body.group(department).is_none() {
                return Err(not_found("department", department, org));
            }
        }
        let place = body
            .teams_mut()
            .iter_mut()
            .find(|one| &one.id == team)
            .ok_or_else(|| not_found("team", team, org))?;
        if place.department == department {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("team {team} is already there"),
            ));
        }
        place.department = department;
        Ok(())
    })
}

/// Sets what the org intends for a team (its plan), or with `None` clears it (the aims with it). The
/// allocation must add up to 100, and the weekly budget is at most `MAX_WEEKLY_BUDGET_USD` (a plan already signed
/// with more stays valid; only a new one is held to it). Setting a plan keeps the aims the team's plan already has: they are
/// changed with `kpis::aim` and `kpis::unaim`, not here.
pub fn plan_team(node: &Node, org: &Id, team: &Id, plan: Option<TeamPlan>) -> Result<SignedOrg> {
    if let Some(plan) = &plan {
        let total = plan.allocation.total();
        if total != 100 {
            return Err(Error::bad_request(format!(
                "the allocation adds up to {total}, not 100"
            )));
        }
        if plan.weekly_budget_usd > MAX_WEEKLY_BUDGET_USD {
            return Err(Error::bad_request(format!(
                "the weekly budget is {} USD; the most a plan states is {MAX_WEEKLY_BUDGET_USD}",
                plan.weekly_budget_usd
            )));
        }
    }
    amend(node, org, |body| {
        let place = body
            .teams_mut()
            .iter_mut()
            .find(|one| &one.id == team)
            .ok_or_else(|| not_found("team", team, org))?;
        let aims = place.plan.as_ref().map(|one| one.aims.clone());
        let plan = match (plan, aims) {
            (Some(plan), Some(aims)) => Some(plan.with_aims(aims)),
            (plan, _) => plan,
        };
        if place.plan == plan {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("team {team} already has that plan"),
            ));
        }
        place.plan = plan;
        Ok(())
    })
}
