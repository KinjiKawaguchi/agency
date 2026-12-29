//! An org written in units (agency#674): moving to it, and the commands that exist only there: units that nest,
//! the org's agents, and the heads. Like everything in the definition, only the root key's node changes them, by
//! signing the next version (`orgs::amend`). A department and a team are changed by the commands of
//! `departments`, `teams` and `orgs`, which work on both shapes; the commands here refuse an org that is not in
//! units, and say how to move it.
use crate::departments::held_by;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs::amend;
use agency_proto::org::{is_node_origin, SignedOrg, MAX_WEEKLY_BUDGET_USD};
use agency_proto::org_units::{Agent, OrgUnit};
use agency_proto::{Id, OrgDefinition};

/// What to change in a unit. `None` leaves a field as it is; `Some(None)` clears it. `team` is the origin of the
/// node whose harness runs the unit, which makes it a team (agency#1168).
#[derive(Clone, Debug, Default)]
pub struct UnitChange {
    pub label: Option<String>,
    pub parent: Option<Option<Id>>,
    pub head: Option<Option<Id>>,
    pub team: Option<Option<String>>,
}

/// What to change in an agent. `None` leaves a field as it is; `Some(None)` takes it out of its unit.
#[derive(Clone, Debug, Default)]
pub struct AgentChange {
    pub label: Option<String>,
    pub unit: Option<Option<Id>>,
}

/// Moves the org to units and nothing else, on the root's node: the one version that is the lift of the current
/// one. `reorganize::move_to_units` makes the same version with the agents and heads of the teams' runtimes.
pub fn org_shape(node: &Node, org: &Id) -> Result<SignedOrg> {
    crate::reorganize::move_to_units(node, org, &crate::reorganize::Reorganization::default())
}

pub(crate) fn require_units(body: &OrgDefinition) -> Result<()> {
    if body.is_in_units() {
        return Ok(());
    }
    Err(Error::new(
        ErrorKind::Conflict,
        format!(
            "org {0} is written with departments and teams: run `agency org-shape --org {0}` to write it in units first",
            body.org
        ),
    ))
}

pub(crate) fn not_found(what: &str, id: &Id, org: &Id) -> Error {
    Error::not_found(format!("no {what} {id} in org {org}"))
}

/// `unit` with its team place as `team` says: `None` leaves it, `Some(origin)` makes the unit a team on that node,
/// `Some(None)` makes it no team. A team already on another node is moved with `team-move`, which says what moving
/// it means, and a team with a plan keeps its place until the plan is cleared, since only a team has one.
pub(crate) fn placed(org: &Id, unit: OrgUnit, team: Option<Option<String>>) -> Result<OrgUnit> {
    let id = &unit.id;
    match (team, &unit.team) {
        (None, _) => Ok(unit),
        (Some(Some(origin)), Some(now)) if now.node == origin => Ok(unit),
        (Some(Some(_)), Some(now)) => Err(Error::new(
            ErrorKind::Conflict,
            format!(
                "unit {id} of org {org} is a team on {} already: move it with agency team-move",
                now.node
            ),
        )),
        (Some(Some(origin)), None) if !is_node_origin(&origin) => Err(Error::bad_request(
            "a team's node must be http(s)://host[:port]",
        )),
        (Some(Some(origin)), None) => Ok(unit.with_team(origin)),
        (Some(None), _) if unit.plan.is_some() => Err(Error::new(
            ErrorKind::Conflict,
            format!(
                "team {id} of org {org} has a plan, which only a team has: clear it first (agency team-plan --org {org} --team {id} --none)"
            ),
        )),
        (Some(None), _) => Ok(unit.without_team()),
    }
}

/// A head is a person of the org (not an account that only hosts teams) or one of its agents.
pub(crate) fn check_head(body: &OrgDefinition, head: &Id) -> Result<()> {
    let is_person = body
        .people
        .iter()
        .any(|one| &one.id == head && one.kind.is_none());
    let is_agent = body.agents().iter().any(|one| &one.id == head);
    if is_person || is_agent {
        return Ok(());
    }
    Err(not_found("person or agent", head, &body.org))
}

pub(crate) fn check_unit_links(body: &OrgDefinition, unit: &OrgUnit) -> Result<()> {
    if let Some(parent) = &unit.parent {
        if parent == &unit.id || !body.may_hold(parent) {
            return Err(not_found("unit", parent, &body.org));
        }
    }
    unit.head
        .as_ref()
        .map_or(Ok(()), |head| check_head(body, head))
}

/// Adds a unit that no harness runs (a team is added with `orgs::add_team`, which names where it runs).
pub fn add(node: &Node, org: &Id, unit: OrgUnit) -> Result<SignedOrg> {
    amend(node, org, |body| {
        require_units(body)?;
        if body.is_unit_id_taken(&unit.id) {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("unit {} already exists", unit.id),
            ));
        }
        check_unit_links(body, &unit)?;
        body.units_mut().push(unit);
        Ok(())
    })
}

/// Changes a unit's label, parent or head (a team's too: where it runs is `orgs::move_team`). A parent that would
/// put the unit under itself, or deeper than the definition allows, is refused by the definition's own check.
pub fn change(node: &Node, org: &Id, id: &Id, change: UnitChange) -> Result<SignedOrg> {
    if change.team == Some(None) {
        crate::teams::refuse_if_hosted(node, org, id)?;
    }
    amend(node, org, |body| {
        require_units(body)?;
        let at = body
            .units_mut()
            .iter()
            .position(|one| &one.id == id)
            .ok_or_else(|| not_found("unit", id, org))?;
        let mut unit = body.units_mut()[at].clone();
        unit.label = change.label.unwrap_or(unit.label);
        unit.parent = change.parent.unwrap_or(unit.parent);
        unit.head = change.head.unwrap_or(unit.head);
        let unit = placed(org, unit, change.team)?;
        check_unit_links(body, &unit)?;
        body.units_mut()[at] = unit;
        Ok(())
    })
}

/// What `set_budgets` did: the units whose budget changed, and the ones that already had the budget asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BudgetsSet {
    pub changed: Vec<Id>,
    pub unchanged: Vec<Id>,
}

/// Sets the weekly budgets of several units in **one version**, signed once (`None` takes a unit's budget away), as
/// `departments::plan_teams` does for plans: every budget is checked before any is set, and a unit that does not
/// exist, one named twice, one with a plan (its budget is its plan's: change the plan) or a budget above the most a
/// plan states refuses all of them. A unit that already has the budget asked for is left as it is and named in
/// `unchanged`; when none changes, it is a conflict. What the units below were given is never checked against the
/// unit's own: it is told by the budget route and never refused.
pub fn set_budgets(
    node: &Node,
    org: &Id,
    budgets: Vec<(Id, Option<u32>)>,
) -> Result<(SignedOrg, BudgetsSet)> {
    if budgets.is_empty() {
        return Err(Error::bad_request("no unit to set a budget for"));
    }
    let mut named = std::collections::BTreeSet::new();
    for (unit, budget) in &budgets {
        if !named.insert(unit.clone()) {
            return Err(Error::bad_request(format!("unit {unit} is named twice")));
        }
        if budget.is_some_and(|usd| usd > MAX_WEEKLY_BUDGET_USD) {
            return Err(Error::bad_request(format!(
                "the weekly budget of unit {unit} is above the most a plan states, {MAX_WEEKLY_BUDGET_USD} USD"
            )));
        }
    }
    let mut set = BudgetsSet {
        changed: vec![],
        unchanged: vec![],
    };
    let doc = amend(node, org, |body| {
        require_units(body)?;
        for (id, budget) in budgets {
            if put_budget(body, &id, budget)? {
                set.changed.push(id);
            } else {
                set.unchanged.push(id);
            }
        }
        if set.changed.is_empty() {
            return Err(Error::new(
                ErrorKind::Conflict,
                "every unit named already has that budget",
            ));
        }
        Ok(())
    })?;
    Ok((doc, set))
}

/// Sets the weekly budget of `unit` to `budget` (`None` takes it away), and says whether it changed: a unit that already
/// has it is left as it is. A unit that does not exist, or one with a plan (its budget is its plan's), refuses it.
pub(crate) fn put_budget(body: &mut OrgDefinition, id: &Id, budget: Option<u32>) -> Result<bool> {
    let org = body.org.clone();
    let has_plan = body
        .units()
        .find(|one| &one.id == id)
        .ok_or_else(|| not_found("unit", id, &org))?
        .team
        .is_some_and(|team| team.plan.is_some());
    if has_plan {
        return Err(Error::bad_request(format!(
            "unit {id} has a plan: its budget is its plan's, set with `team-plan`"
        )));
    }
    let at = body
        .units_mut()
        .iter()
        .position(|one| &one.id == id)
        .ok_or_else(|| not_found("unit", id, &org))?;
    if body.units_mut()[at].weekly_budget_usd == budget {
        return Ok(false);
    }
    let unit = body.units_mut()[at].clone().with_weekly_budget_usd(budget);
    body.units_mut()[at] = unit;
    Ok(true)
}

/// Removes a unit that holds nothing: no unit, member, seat, agent or team in it. A team that still runs from this
/// node's config is taken out of the config first, as for `teams::remove`.
pub fn remove(node: &Node, org: &Id, id: &Id) -> Result<SignedOrg> {
    if node.config().hosted(org, id).is_some() {
        return crate::teams::remove(node, org, id);
    }
    amend(node, org, |body| {
        require_units(body)?;
        if !body.is_unit_id_taken(id) {
            return Err(not_found("unit", id, org));
        }
        let held = held_by(body, id);
        if !held.is_empty() {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("unit {id} still holds {}", held.join(", ")),
            ));
        }
        body.units_mut().retain(|one| &one.id != id);
        Ok(())
    })
}

/// The part of the org whose label `label` is, ignoring case and spaces: a member, seat or external party. An
/// agent's label comes from what a runtime reports, which agents influence, so it may not pass for one of these
/// on the chart or on a card that names whom to talk to.
pub(crate) fn label_of_a_person(body: &OrgDefinition, label: &str) -> Option<String> {
    let plain = |text: &str| -> String {
        text.chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let wanted = plain(label);
    let people = body
        .people
        .iter()
        .map(|one| ("member", &one.id, &one.label));
    let seats = body.seats.iter().map(|one| ("seat", &one.id, &one.label));
    let externals = body
        .externals
        .iter()
        .map(|one| ("external party", &one.id, &one.label));
    people
        .chain(seats)
        .chain(externals)
        .find(|(_, _, one)| plain(one) == wanted)
        .map(|(what, id, _)| format!("{what} {id}"))
}

/// Refuses an agent label that is a member's, a seat's or an external party's.
pub(crate) fn check_agent_label(body: &OrgDefinition, label: &str) -> Result<()> {
    match label_of_a_person(body, label) {
        Some(whose) => Err(Error::new(
            ErrorKind::Conflict,
            format!("the label of an agent may not be the label of {whose}"),
        )),
        None => Ok(()),
    }
}

/// A member, seat, external party or agent of this id is there already.
pub(crate) fn is_party(body: &OrgDefinition, id: &Id) -> bool {
    body.people.iter().any(|one| &one.id == id)
        || body.seats.iter().any(|one| &one.id == id)
        || body.externals.iter().any(|one| &one.id == id)
        || body.agents().iter().any(|one| &one.id == id)
}

pub(crate) fn check_unit_exists(body: &OrgDefinition, unit: &Option<Id>) -> Result<()> {
    match unit {
        Some(unit) if !body.is_unit_id_taken(unit) => Err(not_found("unit", unit, &body.org)),
        _ => Ok(()),
    }
}

pub fn add_agent(node: &Node, org: &Id, agent: Agent) -> Result<SignedOrg> {
    amend(node, org, |body| {
        require_units(body)?;
        if is_party(body, &agent.id) {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!(
                    "{} is the id of a member, seat, external party or agent already",
                    agent.id
                ),
            ));
        }
        check_unit_exists(body, &agent.unit)?;
        check_agent_label(body, &agent.label)?;
        let mut agents = body.agents().to_vec();
        agents.push(agent);
        *body = body.clone().with_agents(agents);
        Ok(())
    })
}

pub fn change_agent(node: &Node, org: &Id, id: &Id, change: AgentChange) -> Result<SignedOrg> {
    amend(node, org, |body| {
        require_units(body)?;
        let mut agents = body.agents().to_vec();
        let agent = agents
            .iter_mut()
            .find(|one| &one.id == id)
            .ok_or_else(|| not_found("agent", id, org))?;
        let renamed = change.label.is_some();
        agent.label = change.label.unwrap_or_else(|| agent.label.clone());
        agent.unit = change.unit.unwrap_or_else(|| agent.unit.clone());
        check_unit_exists(body, &agent.unit)?;
        if renamed {
            check_agent_label(body, &agent.label)?;
        }
        *body = body.clone().with_agents(agents);
        Ok(())
    })
}

/// The units and the org that name `agent` as their head.
pub(crate) fn headed_by(body: &OrgDefinition, agent: &Id) -> Vec<String> {
    let units = body
        .units()
        .filter(|unit| unit.head.as_ref() == Some(agent))
        .map(|unit| format!("unit {}", unit.id));
    let org = (body.head() == Some(agent)).then(|| "the org".to_owned());
    units.chain(org).collect()
}

/// Removes an agent that heads nothing: set another head (`unit-set --head`, `org-head`) first.
pub fn remove_agent(node: &Node, org: &Id, id: &Id) -> Result<SignedOrg> {
    amend(node, org, |body| {
        require_units(body)?;
        if !body.agents().iter().any(|one| &one.id == id) {
            return Err(not_found("agent", id, org));
        }
        let headed = headed_by(body, id);
        if !headed.is_empty() {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("agent {id} heads {}", headed.join(", ")),
            ));
        }
        let agents = body.agents().iter().filter(|one| &one.id != id).cloned();
        *body = body.clone().with_agents(agents.collect());
        Ok(())
    })
}

/// Names the org's head, or with `None` leaves it to the root's person. A head holds no authority.
pub fn set_head(node: &Node, org: &Id, head: Option<Id>) -> Result<SignedOrg> {
    amend(node, org, |body| {
        require_units(body)?;
        if let Some(head) = &head {
            check_head(body, head)?;
        }
        *body = body.clone().with_head(head);
        Ok(())
    })
}
