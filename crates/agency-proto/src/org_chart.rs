//! What a screen draws of an org's structure (the design is on #674, section 5): the
//! units with their parents, heads and teams, the people and agents in them, and who reports to whom. The node
//! works all of it out and a screen only draws it, so the web client and the apps draw the same chart:
//! the nodes of the chart are people and agents, a line means "reports to", units are areas that nest, and an
//! agent or a person that heads several units is in each, marked.
//!
//! Nothing here is authority: a head decides nothing. It holds labels and ids only: no key, no account, no
//! device, no address.
use crate::ids::Id;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a member of the chart is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ChartMemberKind {
    /// A member of the org with an account (a person).
    Person,
    /// An agent: a participant that has no account, no key and no devices.
    Agent,
}

/// The team that runs a unit: where, as the definition says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChartTeam {
    /// The origin of the node the team runs on.
    pub node: String,
    /// Who may write to the team's agents, as the definition says (`units[].team.talk.custody`). Left out when it says
    /// nothing: the team's node then reads its own setting, the hardware only unless its owner set more.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<crate::org::Custody>>")]
    pub talk_custody: Vec<crate::org::Custody>,
}

/// How many people and agents are in a unit and in every unit under it, so that a screen that folds a unit shows
/// the count without adding up the units it hides. A screen that wants who sits in the unit itself counts the
/// `members` whose `unit` is its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChartHolds {
    pub people: u32,
    pub agents: u32,
}

/// Who a team's harness says leads it, when that is not who the definition names as the unit's head. The
/// definition wins and the chart draws its head; this is for a screen to mark "the team's harness says
/// otherwise".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct ChartRuntimeLead {
    /// The lead as the team's runtime names them.
    pub name: String,
    /// Their id in the org, when the team's `people` map names it. Left out when the runtime's lead is no one
    /// the org knows by that name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub party: Option<Id>,
}

/// A unit of the org: an area of the chart, with a team when a harness runs it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct ChartUnit {
    pub id: Id,
    pub label: String,
    /// The unit it sits in. Left out for a unit at the top.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Id>,
    /// The person or agent that heads it (`ChartMember::id`). Left out when the unit names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<Id>,
    /// Set when a harness runs the unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<ChartTeam>,
    /// The people and agents in this unit and every unit under it.
    pub holds: ChartHolds,
    /// How many requests wait for an answer in the teams of this unit and of every unit under it: the sum of each
    /// team's whole view (the same for every viewer), as this node knows it (the view it serves, or the replica it
    /// keeps of a team on another node). On a team it is that team's own, with the teams under it when it has any.
    /// Left out when no unit in the subtree has a team, and unless the node has read the view of **every** team in
    /// the subtree: a number on a screen is always the node's, never a part of it and never 0 for "not known".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting: Option<u32>,
    /// Left out unless the team's runtime names a lead who is not the unit's head (or the unit names none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime_lead: Option<ChartRuntimeLead>,
    /// The unit's own targets as the signed definition states them, in its order; left out when it has none. A screen
    /// shows the targets of the units above as a reference, by `parent`, never as this unit's own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<crate::target::Target>>", optional)]
    pub targets: Vec<crate::target::Target>,
}

/// A person or an agent on the chart.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct ChartMember {
    pub id: Id,
    pub label: String,
    pub kind: ChartMemberKind,
    /// What the person may see: `member` reads and answers, `answerer` only answers and reads the requests addressed
    /// to them. The role the signed definition gives them, never a default. Left out for an agent (it has no role) and
    /// by a node older than this field, which a client reads as "not known", never as `member`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<crate::org::Role>,
    /// The unit it sits in. Left out for a person the org put in no unit; a screen draws them at the top.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<Id>,
    /// Who they report to (`ChartMember::id`), worked out from the heads: the head of their unit, and a head
    /// reports to the nearest head above its unit, then the org's head. Left out for the org's head and for
    /// anyone with no head above them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reports_to: Option<Id>,
    /// The units (`ChartUnit::id`) they head, in the order of `units`. Always there, `[]` when they head none, so
    /// a screen decodes it as required.
    #[serde(default)]
    pub heads: Vec<Id>,
    /// The team (`ChartUnit::id` of a unit that has a team) whose view says what they are doing: for a person the
    /// nearest unit at or above their `unit` that has a team, for an agent its own `unit` when that unit has one. Left
    /// out for a member in no team (a person in a department above the teams, or in no unit), for whom a client has no
    /// state to draw: unknown, never idle. The node works it out so that a client climbs nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<Id>,
}

/// A seat on the chart: a place in the org that no one has taken. It is not a member: it counts in no unit's
/// `holds`, and no one reports to it or from it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct ChartSeat {
    pub id: Id,
    pub label: String,
    /// The unit it is placed in (`ChartUnit::id`). Left out for a seat placed in no unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<Id>,
}

/// `GET /api/orgs/<org>/chart`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct OrgChart {
    pub org: Id,
    pub label: String,
    /// The version of the org definition the chart is worked out from.
    #[ts(type = "number")]
    pub version: u64,
    /// The shape the definition is written in: 1 for departments and teams, 2 for units (`OrgDefinition::shape`,
    /// which is absent for 1). A node that has the chart route always says it; a client that finds none reads it
    /// as 1, an org that has not moved to units. A screen draws this chart for 2 and the older one for 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<u8>,
    /// The org's head (`ChartMember::id`): the person or agent the org names, else the root's person. Left out
    /// when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<Id>,
    /// The member (`ChartMember::id`) the reader of this answer is: the account of the node that answers, as the
    /// signed definition places it. Computed by the node, never from a label, so that a screen can tell the owner's
    /// own page from another person's and mark them. Left out when the account has no member on the chart (an
    /// account that only hosts teams is not drawn), and for a reader the node cannot place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewer: Option<Id>,
    /// The KPIs that a unit's target names, in the definition's order, so that a screen says a target in its KPI's
    /// words and unit; left out when no unit has a target. The KPIs' numbers are not here: they are the owner's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<crate::outcome::Kpi>>", optional)]
    pub kpis: Vec<crate::outcome::Kpi>,
    /// Every unit, a parent before the units in it.
    pub units: Vec<ChartUnit>,
    /// Every person and agent drawn: not a seat, an external party or a node account.
    pub members: Vec<ChartMember>,
    /// The seats no one has taken, in the definition's order, `[]` when there are none. Left out for a reader who
    /// does not read the org's people (an answerer), and by a node older than this field: a client reads that as
    /// "not known", never as "no seats".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seats: Option<Vec<ChartSeat>>,
}

impl OrgChart {
    /// Why this is not a chart a screen can draw, in words that name the part: a reference that names no unit or
    /// member, a unit before its parent, an id used twice, a head that is not a member, a `reportsTo` or `heads`
    /// that disagree with the units' heads. A node never answers one that fails; a screen reads one that does
    /// not without checking it again.
    pub fn check(&self) -> Result<(), String> {
        if !matches!(self.shape, None | Some(1 | 2)) {
            return Err(format!("shape {:?} is neither 1 nor 2", self.shape));
        }
        let mut unit_at = std::collections::HashMap::new();
        for (index, unit) in self.units.iter().enumerate() {
            if unit_at.insert(&unit.id, index).is_some() {
                return Err(format!("unit {} is listed twice", unit.id));
            }
            if let Some(parent) = &unit.parent {
                match unit_at.get(parent) {
                    Some(at) if *at < index => {}
                    _ => return Err(format!("unit {} comes before its parent {parent}", unit.id)),
                }
            }
            if unit.runtime_lead.is_some() && unit.team.is_none() {
                return Err(format!(
                    "unit {} has no team and names its runtime's lead",
                    unit.id
                ));
            }
        }
        self.check_targets()?;
        let mut member_at = std::collections::HashMap::new();
        for member in &self.members {
            if member_at.insert(&member.id, member).is_some() {
                return Err(format!("{} is listed twice", member.id));
            }
        }
        self.check_seats(&unit_at, &member_at)?;
        let known_member = |id: &Id, what: &str| {
            member_at
                .contains_key(id)
                .then_some(())
                .ok_or_else(|| format!("{what} {id} is no one on the chart"))
        };
        if let Some(head) = &self.head {
            known_member(head, "the org's head")?;
        }
        for unit in &self.units {
            if let Some(head) = &unit.head {
                known_member(head, &format!("the head of unit {}", unit.id))?;
            }
        }
        if let Some(viewer) = &self.viewer {
            known_member(viewer, "the viewer")?;
            if member_at.get(viewer).map(|one| one.kind) != Some(ChartMemberKind::Person) {
                return Err(format!("the viewer {viewer} is not a person"));
            }
        }
        for member in &self.members {
            if member.kind == ChartMemberKind::Agent && member.role.is_some() {
                return Err(format!("{} is an agent and has a role", member.id));
            }
            if let Some(unit) = &member.unit {
                if !unit_at.contains_key(unit) {
                    return Err(format!(
                        "{} sits in unit {unit}, which is not listed",
                        member.id
                    ));
                }
            }
            if let Some(boss) = &member.reports_to {
                known_member(boss, &format!("who {} reports to", member.id))?;
                if boss == &member.id {
                    return Err(format!("{} reports to themselves", member.id));
                }
            }
            let headed: Vec<&Id> = self
                .units
                .iter()
                .filter(|unit| unit.head.as_ref() == Some(&member.id))
                .map(|unit| &unit.id)
                .collect();
            if headed.iter().copied().ne(member.heads.iter()) {
                return Err(format!(
                    "{} heads {:?} and the units name them head of {headed:?}",
                    member.id, member.heads
                ));
            }
            if let Some(team) = &member.team {
                if self.team_of(member, &unit_at) != Some(team) {
                    return Err(format!(
                        "{} is in team {team}, and the units say {:?}",
                        member.id,
                        self.team_of(member, &unit_at)
                    ));
                }
            } else if let Some(team) = self.team_of(member, &unit_at) {
                return Err(format!(
                    "{} is in team {team} and does not say it",
                    member.id
                ));
            }
            let expected = self.reports_to(member, &unit_at);
            if member.reports_to.as_ref() != expected {
                return Err(format!(
                    "{} reports to {:?} and the heads say {expected:?}",
                    member.id, member.reports_to
                ));
            }
        }
        self.check_totals(&unit_at)
    }

    /// The team of `member` by the rule of the design: the nearest unit at or above theirs that has a team, for a
    /// person and for an agent.
    fn team_of(
        &self,
        member: &ChartMember,
        unit_at: &std::collections::HashMap<&Id, usize>,
    ) -> Option<&Id> {
        let mut at = member
            .unit
            .as_ref()
            .and_then(|unit| unit_at.get(unit))
            .copied();
        while let Some(index) = at {
            let unit = &self.units[index];
            if unit.team.is_some() {
                return Some(&unit.id);
            }
            at = unit
                .parent
                .as_ref()
                .and_then(|parent| unit_at.get(parent))
                .copied();
        }
        None
    }

    /// Who `member` reports to by the rule of the design: the head of their unit, and for that unit's head the
    /// nearest head above it, then the org's head; a unit with no head passes its people up, and the org's head
    /// reports to no one. A head that is the member themselves is passed over. Because it goes up the units
    /// only, what it gives can never loop.
    fn reports_to(
        &self,
        member: &ChartMember,
        unit_at: &std::collections::HashMap<&Id, usize>,
    ) -> Option<&Id> {
        // The org's head reports to no one, wherever they sit: in a unit another person heads too.
        if self.head.as_ref() == Some(&member.id) {
            return None;
        }
        let mut at = member
            .unit
            .as_ref()
            .and_then(|unit| unit_at.get(unit))
            .copied();
        while let Some(index) = at {
            let unit = &self.units[index];
            if let Some(head) = unit.head.as_ref().filter(|head| *head != &member.id) {
                return Some(head);
            }
            at = unit
                .parent
                .as_ref()
                .and_then(|parent| unit_at.get(parent))
                .copied();
        }
        self.head.as_ref()
    }
}

impl OrgChart {
    /// `holds` and `waiting` of a unit are the totals of its subtree: the members whose unit is in it, and the
    /// teams' counts, which a unit has only when every team in it has one.
    fn check_totals(&self, index: &std::collections::HashMap<&Id, usize>) -> Result<(), String> {
        let count = self.units.len();
        let mut holds = vec![(0u32, 0u32); count];
        for member in &self.members {
            let Some(at) = member.unit.as_ref().and_then(|unit| index.get(unit)) else {
                continue;
            };
            match member.kind {
                ChartMemberKind::Person => holds[*at].0 += 1,
                ChartMemberKind::Agent => holds[*at].1 += 1,
            }
        }
        // What the units below a unit say of their teams: whether any has one, and the sum when each has its count.
        let mut below_has_team = vec![false; count];
        let mut below_sum: Vec<Option<u32>> = vec![Some(0); count];
        // A parent is listed before the units in it, so going backwards meets every unit after the units in it.
        for at in (0..count).rev() {
            let unit = &self.units[at];
            let expected = ChartHolds {
                people: holds[at].0,
                agents: holds[at].1,
            };
            if unit.holds != expected {
                return Err(format!(
                    "unit {} holds {:?} and its members and the units under it add up to {expected:?}",
                    unit.id, unit.holds
                ));
            }
            let has_team = unit.team.is_some() || below_has_team[at];
            let is_wrong = match (&unit.team, below_sum[at]) {
                (None, sum) => unit.waiting != if has_team { sum } else { None },
                (Some(_), None) => unit.waiting.is_some(),
                (Some(_), Some(sum)) => unit.waiting.is_some_and(|waiting| waiting < sum),
            };
            if is_wrong {
                return Err(format!(
                    "unit {} counts {:?} waiting, which is not what the teams in it add up to",
                    unit.id, unit.waiting
                ));
            }
            if let Some(parent) = unit.parent.as_ref().and_then(|parent| index.get(parent)) {
                holds[*parent].0 += holds[at].0;
                holds[*parent].1 += holds[at].1;
                if has_team {
                    below_has_team[*parent] = true;
                    below_sum[*parent] = below_sum[*parent]
                        .zip(unit.waiting)
                        .map(|(sum, own)| sum + own);
                }
            }
        }
        Ok(())
    }
}

impl OrgChart {
    /// Each seat has an id of its own, that no member has, and names a unit of the chart or none.
    fn check_seats(
        &self,
        unit_at: &std::collections::HashMap<&Id, usize>,
        member_at: &std::collections::HashMap<&Id, &ChartMember>,
    ) -> Result<(), String> {
        let mut seen = std::collections::HashSet::new();
        for seat in self.seats.iter().flatten() {
            if member_at.contains_key(&seat.id) || !seen.insert(&seat.id) {
                return Err(format!("{} is listed twice", seat.id));
            }
            if let Some(unit) = &seat.unit {
                if !unit_at.contains_key(unit) {
                    return Err(format!(
                        "seat {} is in unit {unit}, which the chart does not have",
                        seat.id
                    ));
                }
            }
        }
        Ok(())
    }

    /// Each target names a KPI of `kpis` once in its unit, and `kpis` lists those and no other, each once.
    fn check_targets(&self) -> Result<(), String> {
        let mut named = std::collections::HashSet::new();
        for unit in &self.units {
            let mut in_unit = std::collections::HashSet::new();
            for target in &unit.targets {
                if !self.kpis.iter().any(|kpi| kpi.id == target.kpi) {
                    return Err(format!(
                        "unit {} has a target for {}, which the chart does not list",
                        unit.id, target.kpi
                    ));
                }
                if !in_unit.insert(&target.kpi) {
                    return Err(format!(
                        "unit {} has two targets for {}",
                        unit.id, target.kpi
                    ));
                }
                named.insert(&target.kpi);
            }
        }
        let mut listed = std::collections::HashSet::new();
        for kpi in &self.kpis {
            if !listed.insert(&kpi.id) || !named.contains(&kpi.id) {
                return Err(format!(
                    "KPI {} is listed twice, or names no unit's target",
                    kpi.id
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
