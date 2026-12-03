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
        if !body.may_hold(parent) {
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

/// What a unit still holds, in words: the departments, members, seats, agents and teams in it. A unit that holds
/// something is not removed.
pub(crate) fn held_by(body: &OrgDefinition, id: &Id) -> Vec<String> {
    let is_here = |department: &Option<Id>| department.as_ref() == Some(id);
    let group = if body.is_in_units() {
        "unit"
    } else {
        "department"
    };
    let children = body.groups().filter(|one| is_here(&one.parent));
    let people = body.people.iter().filter(|one| is_here(&body.unit_of(one)));
    let seats = body
        .seats
        .iter()
        .filter(|one| is_here(&body.seat_unit(one)));
    let agents = body.agents().iter().filter(|one| is_here(&one.unit));
    let teams = body.teams().filter(|one| is_here(&one.department));
    let in_it: Vec<String> = children
        .map(|one| format!("{group} {}", one.id))
        .chain(people.map(|one| format!("member {}", one.id)))
        .chain(seats.map(|one| format!("seat {}", one.id)))
        .chain(agents.map(|one| format!("agent {}", one.id)))
        .chain(teams.map(|one| format!("team {}", one.id)))
        .chain(crate::targets::held_targets(body, id))
        .collect();
    in_it
}

pub fn add(node: &Node, org: &Id, department: Department) -> Result<SignedOrg> {
    amend(node, org, |body| {
        if body.group(&department.id).is_some() || body.is_unit_id_taken(&department.id) {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("department {} already exists", department.id),
            ));
        }
        check_links(body, &department)?;
        body.put_group(department).map_err(Error::bad_request)
    })
}

/// Changes a department's label, parent, or head. A parent that would put the department under
/// itself is refused by the definition's own check.
pub fn change(node: &Node, org: &Id, id: &Id, change: Change) -> Result<SignedOrg> {
    amend(node, org, |body| {
        let mut department = body
            .group(id)
            .ok_or_else(|| not_found("department", id, org))?;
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
        body.put_group(department).map_err(Error::bad_request)
    })
}

/// Removes a department that nothing is in: no department under it, and no member, seat, or team in it.
pub fn remove(node: &Node, org: &Id, id: &Id) -> Result<SignedOrg> {
    amend(node, org, |body| {
        if body.group(id).is_none() {
            return Err(not_found("department", id, org));
        }
        let in_it = held_by(body, id);
        if !in_it.is_empty() {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("department {id} still holds {}", in_it.join(", ")),
            ));
        }
        body.drop_group(id);
        Ok(())
    })
}

/// Puts a team in a department, or with `None` in none.
pub fn place_team(node: &Node, org: &Id, team: &Id, department: Option<Id>) -> Result<SignedOrg> {
    amend(node, org, |body| {
        if let Some(department) = &department {
            if !body.may_hold(department) {
                return Err(not_found("department", department, org));
            }
        }
        let place = body
            .team(team)
            .ok_or_else(|| not_found("team", team, org))?;
        if place.department == department {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("team {team} is already there"),
            ));
        }
        body.put_team(place.with_department(department))
            .map_err(Error::bad_request)
    })
}

/// Sets what the org intends for a team (its plan), or with `None` clears it (the aims with it). The
/// allocation must add up to 100, and the weekly budget is at most `MAX_WEEKLY_BUDGET_USD` (a plan already signed
/// with more stays valid; only a new one is held to it). Setting a plan keeps the aims the team's plan already has: they are
/// changed with `kpis::aim` and `kpis::unaim`, not here.
pub fn plan_team(node: &Node, org: &Id, team: &Id, plan: Option<TeamPlan>) -> Result<SignedOrg> {
    if let Some(plan) = &plan {
        check_plan(plan)?;
    }
    amend(node, org, |body| {
        let place = body
            .team(team)
            .ok_or_else(|| not_found("team", team, org))?;
        let plan = keeping_aims(plan, place.plan.as_ref());
        if place.plan == plan {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("team {team} already has that plan"),
            ));
        }
        body.put_team(place.with_plan(plan))
            .map_err(Error::bad_request)
    })
}

/// A plan an org may state now: the allocation adds up to 100 and the weekly budget is within the most a plan states.
fn check_plan(plan: &TeamPlan) -> Result<()> {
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
    Ok(())
}

/// `plan`, with the aims that the team's plan has already (they are changed with `kpis::aim`, not here).
fn keeping_aims(plan: Option<TeamPlan>, current: Option<&TeamPlan>) -> Option<TeamPlan> {
    match (plan, current) {
        (Some(plan), Some(current)) => Some(plan.with_aims(current.aims.clone())),
        (plan, _) => plan,
    }
}

/// What `plan_teams` did: the teams whose plan changed, and the ones that already had the plan asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlansSet {
    pub changed: Vec<Id>,
    pub unchanged: Vec<Id>,
}

/// Sets the plans of several teams in **one version**, signed once: what a root with one prompt of presence for each
/// signature asks for one decision about the plans of five teams, and not five. Every plan is checked before any is
/// set, a team may be named once, and one that does not exist or whose plan is not one the org may state refuses all:
/// the plans are set together or not at all. A team that already has the plan asked for is left as it is and named
/// in `unchanged`; when none changes, it is a conflict, as for one team.
pub fn plan_teams(
    node: &Node,
    org: &Id,
    plans: Vec<(Id, Option<TeamPlan>)>,
) -> Result<(SignedOrg, PlansSet)> {
    if plans.is_empty() {
        return Err(Error::bad_request("no team to set a plan for"));
    }
    let mut named = std::collections::BTreeSet::new();
    for (team, plan) in &plans {
        if !named.insert(team.clone()) {
            return Err(Error::bad_request(format!("team {team} is named twice")));
        }
        if let Some(plan) = plan {
            check_plan(plan).map_err(|error| {
                Error::bad_request(format!("the plan of team {team}: {}", error.message))
            })?;
        }
    }
    let mut set = PlansSet {
        changed: vec![],
        unchanged: vec![],
    };
    let doc = amend(node, org, |body| {
        for (team, plan) in plans {
            let place = body
                .team(&team)
                .ok_or_else(|| not_found("team", &team, org))?;
            let plan = keeping_aims(plan, place.plan.as_ref());
            if place.plan == plan {
                set.unchanged.push(team);
                continue;
            }
            body.put_team(place.with_plan(plan))
                .map_err(Error::bad_request)?;
            set.changed.push(team);
        }
        if set.changed.is_empty() {
            return Err(Error::new(
                ErrorKind::Conflict,
                "every team named already has that plan",
            ));
        }
        Ok(())
    })?;
    Ok((doc, set))
}
