//! `set_budgets_and_targets` (agency#4632): the weekly budgets and the targets of the units below the unit the root
//! delegated to the agent, set through `agency mcp` as one version of the delegation's key. As for `change_org`, the
//! root's node decides: it marks a version whose subtree's budgets stay within the delegation's ceiling, and refuses a
//! raise past it, a unit outside the reach and the delegated unit's own record (docs/protocol.md, "An agent-held
//! delegation").
use super::org_changes::{answered, said, UnitHolder};
use super::Agent;
use agency_core::agent_unit_changes::UnitFigures;
use agency_core::targets::TargetChange;
use agency_proto::target::{Target, TargetValue};
use agency_proto::timestamp::Date;
use agency_proto::Id;
use serde::Deserialize;
use serde_json::{json, Value};

pub const SET_BUDGETS_AND_TARGETS: &str = "set_budgets_and_targets";

/// The tool, for an agent whose server holds a delegated unit's key.
pub fn tool(unit: &str) -> Value {
    json!({
        "name": SET_BUDGETS_AND_TARGETS,
        "description": format!(
            "Set or take away the weekly budgets and the targets of the units below unit {unit}, which the owner delegated to you, as one version signed with your delegation's key. The root's node decides: it marks the version when the weekly budgets of your subtree stay within your delegation's ceiling, or are lowered, and tells the owner; it refuses a raise past the ceiling, a unit outside your reach, and unit {unit}'s own budget and targets, which are the owner's. Every figure is set or none is. Put in note who asked for it: the owner reads it quoted beside the change, and it decides nothing."
        ),
        "inputSchema": {
            "type": "object",
            "properties": {
                "budgets": {
                    "type": "array",
                    "description": "Weekly budgets to set, in whole US dollars, or to take away with null",
                    "items": {
                        "type": "object",
                        "properties": {
                            "unit": { "type": "string" },
                            "weeklyBudgetUsd": { "type": ["integer", "null"], "minimum": 0 }
                        },
                        "required": ["unit", "weeklyBudgetUsd"],
                        "additionalProperties": false
                    }
                },
                "targets": {
                    "type": "array",
                    "description": "Targets to set: the value a KPI the org lists should reach by a date. One a unit has for the same KPI is replaced",
                    "items": {
                        "type": "object",
                        "properties": {
                            "unit": { "type": "string" },
                            "kpi": { "type": "string" },
                            "value": { "type": "string", "description": "In the KPI's own unit, as decimal text: 41.5, -3, 1200" },
                            "by": { "type": "string", "description": "YYYY-MM-DD" }
                        },
                        "required": ["unit", "kpi", "value", "by"],
                        "additionalProperties": false
                    }
                },
                "clearTargets": {
                    "type": "array",
                    "description": "Targets to take out, by unit and KPI",
                    "items": {
                        "type": "object",
                        "properties": {
                            "unit": { "type": "string" },
                            "kpi": { "type": "string" }
                        },
                        "required": ["unit", "kpi"],
                        "additionalProperties": false
                    }
                },
                "note": { "type": "string", "description": "Who asked for the change, up to 200 characters" }
            },
            "additionalProperties": false
        }
    })
}

/// A budget the agent states: `weeklyBudgetUsd` is required, and `null` takes the budget away.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Budget {
    unit: Id,
    #[serde(deserialize_with = "Option::deserialize")]
    weekly_budget_usd: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetTarget {
    unit: Id,
    kpi: Id,
    value: TargetValue,
    by: Date,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClearTarget {
    unit: Id,
    kpi: Id,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Arguments {
    #[serde(default)]
    budgets: Vec<Budget>,
    #[serde(default)]
    targets: Vec<SetTarget>,
    #[serde(default)]
    clear_targets: Vec<ClearTarget>,
    #[serde(default)]
    note: Option<String>,
}

/// The answer to a call of `set_budgets_and_targets` from `agent`.
pub async fn call(agent: &Agent, holder: &dyn UnitHolder, given: Value) -> Value {
    let (figures, note) = match arguments(given) {
        Ok(stated) => stated,
        Err(refused) => return refused,
    };
    let described = described(&figures);
    let unit = holder.unit();
    answered(
        agent,
        &unit,
        holder.set_figures(figures, note).await,
        &described,
    )
}

/// The arguments as figures and a note, or a tool error that says what is wrong with them. Figures with nothing in them
/// are refused here, since they would sign an empty version.
fn arguments(given: Value) -> Result<(UnitFigures, Option<String>), Value> {
    let stated: Arguments = serde_json::from_value(given).map_err(|error| {
        said(
            format!("The arguments are not budgets and targets: {error}"),
            true,
        )
    })?;
    let budgets = stated
        .budgets
        .into_iter()
        .map(|one| (one.unit, one.weekly_budget_usd))
        .collect();
    let set = stated.targets.into_iter().map(|one| TargetChange::Set {
        unit: one.unit,
        target: Target::new(one.kpi, one.value, one.by),
    });
    let cleared = stated
        .clear_targets
        .into_iter()
        .map(|one| TargetChange::Clear {
            unit: one.unit,
            kpi: one.kpi,
        });
    let figures = UnitFigures {
        budgets,
        targets: set.chain(cleared).collect(),
    };
    if figures.is_empty() {
        return Err(said(
            "Nothing to set: name a budget, a target or a target to take out.".into(),
            true,
        ));
    }
    Ok((figures, stated.note))
}

/// The figures in words, one line each. Every part is an id, a whole number, a decimal text or a date, so none needs
/// making printable.
fn described(figures: &UnitFigures) -> Vec<String> {
    let budgets = figures.budgets.iter().map(|(unit, budget)| match budget {
        Some(usd) => format!("set the weekly budget of unit {unit} to {usd} USD"),
        None => format!("take away the weekly budget of unit {unit}"),
    });
    let targets = figures.targets.iter().map(|change| match change {
        TargetChange::Set { unit, target } => format!(
            "set the target of unit {unit} for {} to {} by {}",
            target.kpi,
            target.value.as_str(),
            target.by.as_str()
        ),
        TargetChange::Clear { unit, kpi } => {
            format!("take out the target of unit {unit} for {kpi}")
        }
    });
    budgets.chain(targets).collect()
}

#[cfg(test)]
mod tests;
