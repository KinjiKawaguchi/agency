//! One agent-held unit key. Work grants and team ownership have no bearing on a signed version.
use super::removals;
use super::{line, Action, Changes, Level, PermissionLine, PermissionUnit, Read, Rule, Scope};
use crate::unit_versions::{check_mark_count, needs_owner_signature, rate_limits, removed};
use agency_proto::agent_unit_keys::{
    added_agents, added_units, budget_limit, budget_total, check_agent_change, check_term,
    editable_ids, AgentDelegation, MAX_ADDED_AGENTS, MAX_ADDED_UNITS,
};
use agency_proto::org_units::{MAX_AGENTS, MAX_UNITS};
use agency_proto::{Id, Timestamp};

pub(super) fn key(read: &Read<'_>, d: &AgentDelegation, out: &mut Changes) {
    let unit = &d.unit;
    if !read.active(unit, out) {
        return;
    }
    if check_term(read.body, d, Some(read.now)).is_err() {
        out.refused(unit, Rule::DelegationExpired);
        return;
    }
    let Some(marks) = &read.marks else {
        return;
    };
    // Some definitions would require the holder to put a parent or an agent back in
    // reach before even an unrelated edit could pass. Leave those to the actual edit.
    if check_agent_change(read.body, read.body, d).is_err() {
        return;
    }
    // check_within validates that a child cannot outlive any delegation above it.
    let Ok(until) = d.until.as_deref().map(Timestamp::parse).transpose() else {
        return;
    };
    let (units, agents) = editable_ids(read.body, d);
    let allowance = Allowance {
        delegation: d,
        removed: removed(marks, read.now, unit),
        mark: check_mark_count(marks, read.now, unit, rate_limits(read.body, unit)).is_ok(),
        hold: read.room_for_hold,
    };
    let removed = removals::candidates(read.body, d, &units, &agents);
    allowance.lines(!units.is_empty(), removed.count(), out);
    out.units
        .push(scope(read, d, units, agents, until, removed));
}

fn scope(
    read: &Read<'_>,
    d: &AgentDelegation,
    units: Vec<Id>,
    agents: Vec<Id>,
    until: Option<Timestamp>,
    removed: removals::Removals,
) -> PermissionUnit {
    let total = budget_total(read.body, &d.unit);
    PermissionUnit::AgentKey {
        unit: d.unit.clone(),
        additional_units: MAX_ADDED_UNITS
            .saturating_sub(added_units(read.body, d))
            .min(MAX_UNITS.saturating_sub(read.body.units().count()))
            as u32,
        additional_agents: MAX_ADDED_AGENTS
            .saturating_sub(added_agents(read.body, d))
            .min(MAX_AGENTS.saturating_sub(read.body.agents().len()))
            as u32,
        removable_agents: removed.agents,
        removable_seats: removed.seats,
        retirement_slots: removed.slots,
        whole_subtree: d.whole_subtree,
        units,
        agents,
        until,
        per_hour: d.per_hour,
        per_day: d.per_day,
        removals_per_version: d.removals_per_version,
        removals_per_hour: d.removals_per_hour,
        weekly_budget_ceiling_usd: d.weekly_budget_ceiling_usd,
        weekly_budget_total_usd: total,
        weekly_budget_limit_usd: budget_limit(total, d),
    }
}

struct Allowance<'a> {
    delegation: &'a AgentDelegation,
    removed: usize,
    mark: bool,
    hold: bool,
}

impl Allowance<'_> {
    fn lines(&self, has_units: bool, count: u32, out: &mut Changes) {
        use Action::*;
        let unit = &self.delegation.unit;
        out.lines.push(line(
            unit,
            ChangeDelegatedUnit,
            Rule::AgentUnitKey,
            Level::Cannot,
        ));
        out.lines.extend(self.answer(EditWithinReach, false, 0));
        out.lines.extend(self.answer(ArmUnitChange, true, 0));
        if has_units {
            out.lines.extend(self.answer(SetWeeklyBudget, false, 0));
            out.lines.push(line(
                unit,
                ExceedBudgetLimit,
                Rule::BudgetLimit,
                Level::Cannot,
            ));
        }
        if count == 0 || self.removed.checked_add(count as usize).is_none() {
            return;
        }
        let Ok(first) = self.first_held(count) else {
            return;
        };
        if let Some(first) = first {
            if first > 1 {
                out.lines.extend(self.range(1, first - 1));
            }
            out.lines.extend(self.range(first, count));
        } else {
            out.lines.extend(self.range(1, count));
        }
    }

    fn answer(&self, action: Action, arms: bool, removals: u32) -> Option<PermissionLine> {
        let held = self.held(arms, removals).ok()?;
        let level = Level::for_version(held, self.hold, self.mark)?;
        let rule = match level {
            Level::Cannot => Rule::MarkLimit,
            Level::NeedsApproval if arms => Rule::Arming,
            Level::NeedsApproval => Rule::RemovalLimit,
            Level::Can => Rule::AgentUnitKey,
        };
        Some(line(&self.delegation.unit, action, rule, level))
    }

    fn range(&self, minimum: u32, maximum: u32) -> Option<PermissionLine> {
        let answer = self.answer(Action::RemoveWithinReach, false, minimum)?;
        Some(PermissionLine {
            scope: Scope::Removals {
                unit: self.delegation.unit.clone(),
                minimum,
                maximum,
            },
            ..answer
        })
    }

    fn held(&self, arms: bool, count: u32) -> crate::error::Result<bool> {
        needs_owner_signature(self.delegation, arms, count as usize, || Ok(self.removed))
    }

    /// A larger removal count can only add a hold. Find the first held positive count
    /// with the writer's comparison over the same snapshot, never spending a mark.
    fn first_held(&self, mut high: u32) -> crate::error::Result<Option<u32>> {
        let mut low = 1;
        if !self.held(false, high)? {
            return Ok(None);
        }
        while low < high {
            let mid = low + (high - low) / 2;
            if self.held(false, mid)? {
                high = mid;
            } else {
                low = mid + 1;
            }
        }
        Ok(Some(low))
    }
}
