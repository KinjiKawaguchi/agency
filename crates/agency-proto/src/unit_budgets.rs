//! How this week's spend stands against the weekly budget of every unit of an org written in units, and of the org
//! (docs/protocol.md, "Units' budgets"). The node works it all out; a screen draws what it says and works out no state
//! and no excess of its own.
use crate::budget::BudgetState;
use crate::ids::Id;
use crate::timestamp::{Date, Timestamp};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One row: a unit's budget and this week's spend of the teams in it, or the org's (the row with no `unit`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct UnitBudget {
    /// The unit this row is for. Left out for the org's row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<Id>,
    /// The unit's weekly budget in whole US dollars: its own `weeklyBudgetUsd`, or its plan's. Left out for a unit
    /// that has none. For the org's row it is the budget of the org's one top unit, and left out when the org has
    /// several top units or its top unit has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap_usd: Option<u32>,
    /// What the teams in the unit and under it spent this week, estimated at API prices. When `partial` is set it is
    /// a lower bound.
    pub spent_usd: f64,
    /// Where the spend stands against `capUsd`. Left out when there is no cap: a unit with no budget is neither
    /// within it nor over it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<BudgetState>,
    /// The usage of a team in the unit could not be read now, so `spentUsd` is a lower bound and `state` can only be
    /// too low. Left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, type = "boolean")]
    pub partial: bool,
    /// What the unit has given to the units directly below it: the sum of their `capUsd`, in 64 bits. Left out when
    /// none of them has a budget, and in the org's row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub given_usd: Option<u64>,
    /// `true` only when `givenUsd` is above `capUsd`: the units below were given more than the unit has. Told,
    /// never refused: nothing is stopped by it. Left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, type = "boolean")]
    pub exceeded: bool,
}

/// `GET /api/orgs/<org>/budget`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UnitBudgets {
    pub org: Id,
    /// The Monday of the week, in the time zone of the node that answers.
    pub week_start: Date,
    pub generated_at: Timestamp,
    /// The org's row: every team's spend, planned or not.
    pub total: UnitBudget,
    /// One row for each unit, in the order of the definition. Empty for an org not written in units.
    pub units: Vec<UnitBudget>,
}

impl UnitBudgets {
    /// Why this is not an answer a screen can draw, naming the row: a row with no unit but the org's, a unit twice, a
    /// state with no cap or none with one, a `givenUsd` that `exceeded` contradicts, and an org's row with a `unit`,
    /// a `givenUsd` or an `exceeded`. A node never answers one that fails.
    pub fn check(&self) -> Result<(), String> {
        if self.total.unit.is_some() || self.total.given_usd.is_some() || self.total.exceeded {
            return Err("the org's row names a unit, or a split that is the top unit's".into());
        }
        let mut seen = std::collections::HashSet::new();
        for row in std::iter::once(&self.total).chain(&self.units) {
            let name = row.unit.as_ref().map_or("the org", |unit| unit.as_str());
            if row.unit.is_none() && !std::ptr::eq(row, &self.total) {
                return Err("a unit's row names no unit".into());
            }
            if let Some(unit) = &row.unit {
                if !seen.insert(unit) {
                    return Err(format!("unit {unit} has two rows"));
                }
            }
            if row.cap_usd.is_some() != row.state.is_some() {
                return Err(format!("{name} has a state exactly when it has a cap"));
            }
            if !row.spent_usd.is_finite() || row.spent_usd < 0.0 {
                return Err(format!("{name} spent {}", row.spent_usd));
            }
            let over = matches!((row.cap_usd, row.given_usd), (Some(cap), Some(given)) if given > u64::from(cap));
            if row.exceeded != over {
                return Err(format!(
                    "{name} says exceeded {} for {:?} given against {:?}",
                    row.exceeded, row.given_usd, row.cap_usd
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = include_str!("../../../testdata/unitbudgets.sample.json");

    fn sample() -> UnitBudgets {
        serde_json::from_str(SAMPLE).unwrap()
    }

    #[test]
    fn the_sample_round_trips_leaves_out_what_has_no_value_and_is_an_answer_a_screen_can_draw() {
        let again = serde_json::to_value(sample()).unwrap();
        assert_eq!(
            again,
            serde_json::from_str::<serde_json::Value>(SAMPLE).unwrap()
        );
        assert!(
            !SAMPLE.contains("null"),
            "an optional field is left out, never null"
        );
        assert_eq!(sample().check(), Ok(()));
    }

    #[test]
    fn the_sample_shows_each_part_a_screen_draws() {
        let budgets = sample();
        let row = |name: &str| {
            budgets
                .units
                .iter()
                .find(|one| one.unit.as_ref().is_some_and(|unit| unit.as_str() == name))
                .unwrap()
        };
        assert!(
            budgets.total.unit.is_none() && budgets.total.cap_usd.is_some(),
            "the org's frame"
        );
        assert!(row("dev").exceeded, "a unit given more than it has");
        assert_eq!(row("studio").cap_usd, None, "a unit with no budget");
        assert_eq!(
            row("studio").state,
            None,
            "is neither within it nor over it"
        );
        assert!(row("labs").partial, "a team in it that could not be read");
        assert_eq!(row("app").state, Some(BudgetState::Warning));
        assert!(
            row("app").given_usd.is_none(),
            "nothing below it has a budget"
        );
    }

    #[test]
    fn an_answer_that_disagrees_with_itself_is_refused_naming_the_row() {
        let broke = |edit: &dyn Fn(&mut UnitBudgets)| {
            let mut budgets = sample();
            edit(&mut budgets);
            budgets.check().unwrap_err()
        };
        assert!(
            broke(&|b| b.units[0].state = None).contains("exactly when"),
            "a cap with no state"
        );
        assert!(
            broke(&|b| b.total.state = None).contains("exactly when"),
            "the org's frame with no state"
        );
        let at = |b: &UnitBudgets, name: &str| {
            b.units
                .iter()
                .position(|one| one.unit.as_ref().is_some_and(|unit| unit.as_str() == name))
                .unwrap()
        };
        assert!(
            broke(&|b| {
                let at = at(b, "studio");
                b.units[at].state = Some(BudgetState::Ok)
            })
            .contains("exactly when"),
            "a state with no cap"
        );
        assert!(broke(&|b| b.units.push(b.units[0].clone())).contains("two rows"));
        assert!(broke(&|b| b.units[0].unit = None).contains("names no unit"));
        assert!(broke(&|b| b.total.unit = b.units[0].unit.clone()).contains("org's row"));
        assert!(broke(&|b| b.total.given_usd = Some(1)).contains("org's row"));
        assert!(broke(&|b| {
            let at = at(b, "dev");
            b.units[at].exceeded = false
        })
        .contains("exceeded"));
        assert!(broke(&|b| {
            let at = at(b, "app");
            b.units[at].exceeded = true
        })
        .contains("exceeded"));
        assert!(broke(&|b| b.units[0].spent_usd = -1.0).contains("spent"));
        assert!(broke(&|b| b.units[0].spent_usd = f64::NAN).contains("spent"));
    }
}
