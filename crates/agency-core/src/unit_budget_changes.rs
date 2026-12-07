//! A unit's weekly budget, from the owner's app (docs/protocol.md, "A unit's budget, from the owner's client"): the same
//! change `agency unit-budget` makes for one unit, asked of the root's node, which holds it for the owner's
//! `agency root-sign` when its root key asks for presence and signs at once when it does not (`owner_changes`). The
//! budgets the units below are given may pass the unit's own: that is told in the answer, never refused.
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::owner_changes::{self, quoted, OwnerChange};
use crate::units::put_budget;
use agency_proto::org::MAX_WEEKLY_BUDGET_USD;
use agency_proto::refusal::RefusalCode;
use agency_proto::root_change::RootAnswer;
use agency_proto::{Id, OrgDefinition};

/// What the owner asks for: `Some` sets the unit's weekly budget, in whole US dollars, and `None` takes it away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitBudgetChange {
    pub unit: Id,
    pub weekly_budget_usd: Option<u32>,
}

impl UnitBudgetChange {
    fn held(self, by: Id) -> OwnerChange {
        match self.weekly_budget_usd {
            Some(usd) => OwnerChange::SetUnitBudget {
                by,
                unit: self.unit,
                weekly_budget_usd: usd,
            },
            None => OwnerChange::ClearUnitBudget {
                by,
                unit: self.unit,
            },
        }
    }
}

/// What the request answers: the held change or the signed version, and the units among the one changed and the one
/// above it whose units directly below are given more than they have once the change is made.
#[derive(Debug)]
pub struct UnitBudgetAnswer {
    pub answer: RootAnswer,
    pub exceeded: Vec<Id>,
}

/// Gives `unit` its weekly budget, or takes it away, in `body`. A budget it has already, and a unit with a plan (whose
/// budget is its plan's), are states the change cannot take.
pub(crate) fn apply(body: &mut OrgDefinition, unit: &Id, budget: Option<u32>) -> Result<()> {
    crate::units::require_units(body)?;
    let changed = put_budget(body, unit, budget).map_err(|error| match error.kind {
        ErrorKind::BadRequest => Error::new(ErrorKind::Conflict, error.message),
        _ => error,
    })?;
    if changed {
        return Ok(());
    }
    let (why, code) = match budget {
        Some(usd) => (
            format!("unit {unit} already has a weekly budget of {usd} USD"),
            RefusalCode::BudgetAlreadySet,
        ),
        None => (
            format!("unit {unit} has no weekly budget"),
            RefusalCode::BudgetNotSet,
        ),
    };
    Err(Error::new(ErrorKind::Conflict, why).with_code(code))
}

/// Checks the owner's request, then holds it for `agency root-sign` or, when the root key signs without asking, signs the
/// version at once. A unit the definition does not name, in an org written in units, is not found, and a budget above
/// `MAX_WEEKLY_BUDGET_USD` is not one.
pub fn request(node: &Node, org: &Id, change: UnitBudgetChange) -> Result<UnitBudgetAnswer> {
    if change
        .weekly_budget_usd
        .is_some_and(|usd| usd > MAX_WEEKLY_BUDGET_USD)
    {
        return Err(Error::bad_request(format!(
            "a weekly budget is at most {MAX_WEEKLY_BUDGET_USD} USD"
        ))
        .with_code(RefusalCode::BudgetAboveLimit));
    }
    let unit = change.unit.clone();
    let mut after = None;
    let checks = |current: &OrgDefinition| {
        let is_named = current.is_in_units() && current.units().any(|one| one.id == unit);
        if !is_named {
            return Err(Error::not_found(format!("no unit {unit} in org {org}")));
        }
        let mut trial = current.clone();
        apply(&mut trial, &unit, change.weekly_budget_usd)?;
        after = Some(trial);
        Ok(())
    };
    let answer = owner_changes::request(node, org, change.clone().held(node.account()), checks)?;
    let exceeded = after.map_or_else(Vec::new, |body| exceeded_around(&body, &unit));
    Ok(UnitBudgetAnswer { answer, exceeded })
}

/// The units among `unit` and the one above it whose units directly below are given more than they have, in `body`.
fn exceeded_around(body: &OrgDefinition, unit: &Id) -> Vec<Id> {
    let parent = body
        .units()
        .find(|one| &one.id == unit)
        .and_then(|one| one.parent);
    std::iter::once(unit.clone())
        .chain(parent)
        .filter(|one| crate::unit_budgets::is_exceeded(body, one))
        .collect()
}

/// The words of a budget change, for the desk and the presence prompt. `current` is the org's definition now, when there
/// is one to read: it gives the unit's label and the budget being changed. A label is text someone wrote, so it is
/// quoted; a budget is a whole number.
pub(crate) fn words(unit: &Id, budget: Option<u32>, current: Option<&OrgDefinition>) -> String {
    let named = current.and_then(|body| body.units().find(|one| &one.id == unit));
    let label = quoted(&named.map_or_else(|| unit.to_string(), |one| one.label));
    let before =
        current.and_then(|body| body.units().find(|one| &one.id == unit)?.weekly_budget_usd);
    match (before, budget) {
        (Some(old), Some(new)) => {
            format!("change the weekly budget of unit {label} from {old} USD to {new} USD")
        }
        (None, Some(new)) => format!("set the weekly budget of unit {label} to {new} USD"),
        (Some(old), None) => format!("take the weekly budget of {old} USD off unit {label}"),
        (None, None) => format!("take the weekly budget off unit {label}"),
    }
}

#[cfg(test)]
mod tests {
    use crate::pending_root::RootChange;

    /// A held budget change is kept under the `kind` of every held change, with its fields in camelCase, and reads back
    /// to the bytes it was written in.
    #[test]
    fn a_held_budget_change_is_kept_in_one_form() {
        let kept = [
            r#"{"kind":"setUnitBudget","by":"alice","unit":"web","weeklyBudgetUsd":500}"#,
            r#"{"kind":"clearUnitBudget","by":"alice","unit":"web"}"#,
        ];
        for text in kept {
            let change: RootChange = serde_json::from_str(text).unwrap();
            assert!(matches!(change, RootChange::Owner(_)), "{text}");
            assert_eq!(serde_json::to_string(&change).unwrap(), text);
        }
        let snake = r#"{"kind":"setUnitBudget","by":"alice","unit":"web","weekly_budget_usd":500}"#;
        assert!(serde_json::from_str::<RootChange>(snake).is_err());
    }

    #[test]
    fn with_no_definition_to_read_the_words_name_the_unit_by_its_id() {
        let unit = agency_proto::Id::parse("web").unwrap();
        assert_eq!(
            super::words(&unit, Some(5), None),
            r#"set the weekly budget of unit "web" to 5 USD"#
        );
        assert_eq!(
            super::words(&unit, None, None),
            r#"take the weekly budget off unit "web""#
        );
    }
}
