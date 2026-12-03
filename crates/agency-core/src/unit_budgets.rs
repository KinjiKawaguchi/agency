//! How this week's spend stands against the weekly budget of every unit and of the org (docs/protocol.md, "Units'
//! budgets"). Independent of how a team's usage is read: the caller gives each team's spend, `None` for a team whose
//! usage could not be read, which is never counted as zero.
use crate::budget::state;
use crate::client::membership;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use agency_proto::org::OrgDefinition;
use agency_proto::unit_budgets::{UnitBudget, UnitBudgets};
use agency_proto::{Date, Id, Role, Timestamp};
use std::collections::{BTreeMap, HashMap};

/// The org's definition, for a read of its units' budgets by the node's account: not found when the account is not a
/// member, and forbidden for an answerer, who reads no usage.
pub fn definition_for_unit_budgets(node: &Node, org: &Id) -> Result<OrgDefinition> {
    let (doc, person) = membership(node, org)?;
    if person.role == Role::Answerer {
        return Err(Error::new(
            ErrorKind::Forbidden,
            "an answerer does not read the org's budget",
        ));
    }
    Ok(doc.body)
}

/// What the teams below a point of the tree spent: the sum of those read, and whether any could not be.
#[derive(Clone, Copy, Default)]
struct Spent {
    usd: f64,
    partial: bool,
}

/// The rows of the answer. An org not written in units has none to tell: its `total` has no cap and the spend of
/// every team.
pub fn unit_budgets(
    definition: &OrgDefinition,
    week_start: Date,
    generated_at: Timestamp,
    spends: &BTreeMap<Id, Option<f64>>,
) -> UnitBudgets {
    let teams: Vec<Id> = definition.teams().map(|team| team.id).collect();
    let all = teams
        .iter()
        .fold(Spent::default(), |sum, team| add(sum, spends.get(team)));
    let units: Vec<agency_proto::org_model::Unit> = if definition.is_in_units() {
        definition.units().collect()
    } else {
        vec![]
    };
    let spent_in = spent_in_units(&units, spends);
    let tops: Vec<&agency_proto::org_model::Unit> =
        units.iter().filter(|unit| unit.parent.is_none()).collect();
    // The org's frame is the budget of its one top unit; with several there is no one frame to tell.
    let frame = match tops.as_slice() {
        [top] => definition.unit_budget(&top.id),
        _ => None,
    };
    UnitBudgets {
        org: definition.org.clone(),
        week_start,
        generated_at,
        total: row(None, frame, all, None),
        units: units
            .iter()
            .map(|unit| {
                let given = given_below(definition, &units, &unit.id);
                row(
                    Some(unit.id.clone()),
                    definition.unit_budget(&unit.id),
                    spent_in[&unit.id],
                    given,
                )
            })
            .collect(),
    }
}

/// The spend of `sum` and one more team: unknown when that team's usage is not known.
fn add(sum: Spent, spend: Option<&Option<f64>>) -> Spent {
    match spend {
        Some(Some(usd)) => Spent {
            usd: sum.usd + usd,
            ..sum
        },
        _ => Spent {
            partial: true,
            ..sum
        },
    }
}

/// What the teams in each unit and under it spent: a team counts for its own unit and for every unit above it. The
/// definition bounds the tree, and a parent that is none of the units is the top as far as this goes.
fn spent_in_units(
    units: &[agency_proto::org_model::Unit],
    spends: &BTreeMap<Id, Option<f64>>,
) -> HashMap<Id, Spent> {
    let parent_of: HashMap<&Id, Option<&Id>> = units
        .iter()
        .map(|unit| (&unit.id, unit.parent.as_ref()))
        .collect();
    let mut spent: HashMap<Id, Spent> = units
        .iter()
        .map(|unit| (unit.id.clone(), Spent::default()))
        .collect();
    for team in units.iter().filter(|unit| unit.team.is_some()) {
        let mut at = Some(&team.id);
        for _ in 0..=units.len() {
            let Some(unit) = at else { break };
            if let Some(sum) = spent.get_mut(unit) {
                *sum = add(*sum, spends.get(&team.id));
            }
            at = parent_of.get(unit).copied().flatten();
        }
    }
    spent
}

/// Whether the units directly below `unit` are given more than `unit`'s own weekly budget, in `definition`.
pub(crate) fn is_exceeded(definition: &OrgDefinition, unit: &Id) -> bool {
    let units: Vec<_> = definition.units().collect();
    exceeds(
        definition.unit_budget(unit),
        given_below(definition, &units, unit),
    )
}

fn exceeds(cap: Option<u32>, given: Option<u64>) -> bool {
    matches!((cap, given), (Some(cap), Some(given)) if given > u64::from(cap))
}

/// The sum of the budgets of the units directly below `unit` that have one, in 64 bits; none when none has.
fn given_below(
    definition: &OrgDefinition,
    units: &[agency_proto::org_model::Unit],
    unit: &Id,
) -> Option<u64> {
    let budgets: Vec<u64> = units
        .iter()
        .filter(|child| child.parent.as_ref() == Some(unit))
        .filter_map(|child| definition.unit_budget(&child.id))
        .map(u64::from)
        .collect();
    (!budgets.is_empty()).then(|| budgets.iter().sum())
}

fn row(unit: Option<Id>, cap: Option<u32>, spent: Spent, given: Option<u64>) -> UnitBudget {
    UnitBudget {
        unit,
        cap_usd: cap,
        spent_usd: spent.usd,
        state: cap.map(|cap| state(Some(u64::from(cap)), spent.usd)),
        partial: spent.partial,
        given_usd: given,
        exceeded: exceeds(cap, given),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::budget::BudgetState;
    use agency_proto::org::{Allocation, Root, TeamPlace, TeamPlan};
    use agency_proto::org_units::OrgUnit;
    use agency_proto::AccountKey;

    fn id(raw: &str) -> Id {
        Id::parse(raw).unwrap()
    }

    fn plan(cap: u32) -> TeamPlan {
        let split = Allocation {
            new_feature: 100,
            improvement: 0,
            maintenance: 0,
            debt: 0,
            incident: 0,
        };
        TeamPlan::new(split, cap)
    }

    /// product (500) > dev (300) > app (a team, 200) > ios (a team with a plan of 50), and product > ops (no budget).
    fn org() -> OrgDefinition {
        let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
        let departments = OrgDefinition::new(
            id("acme"),
            "Acme".into(),
            root,
            "2026-12-01T00:00:00Z".into(),
        );
        let lifted = agency_proto::org_units::lift(&departments).unwrap();
        lifted.with_units(vec![
            OrgUnit::new(id("product"), "Product").with_weekly_budget_usd(Some(500)),
            OrgUnit::new(id("dev"), "Dev")
                .with_parent(Some(id("product")))
                .with_weekly_budget_usd(Some(300)),
            OrgUnit::new(id("app"), "App")
                .with_parent(Some(id("dev")))
                .with_team("https://one.example.com")
                .with_weekly_budget_usd(Some(200)),
            OrgUnit::new(id("ios"), "iOS")
                .with_parent(Some(id("app")))
                .with_team("https://two.example.com")
                .with_plan(Some(plan(50))),
            OrgUnit::new(id("ops"), "Ops").with_parent(Some(id("product"))),
            OrgUnit::new(id("ops-a"), "Ops A").with_parent(Some(id("ops"))),
        ])
    }

    fn week() -> Date {
        Date::parse("2026-11-30").unwrap()
    }

    fn at() -> Timestamp {
        Timestamp::parse("2026-12-02T10:00:00Z").unwrap()
    }

    fn spends(entries: &[(&str, Option<f64>)]) -> BTreeMap<Id, Option<f64>> {
        entries
            .iter()
            .map(|(team, spent)| (id(team), *spent))
            .collect()
    }

    fn row<'a>(answer: &'a UnitBudgets, unit: &str) -> &'a UnitBudget {
        answer
            .units
            .iter()
            .find(|one| one.unit == Some(id(unit)))
            .unwrap()
    }

    #[test]
    fn a_unit_counts_the_teams_in_it_and_under_it_and_the_org_counts_every_team() {
        let answer = unit_budgets(
            &org(),
            week(),
            at(),
            &spends(&[("app", Some(120.0)), ("ios", Some(30.0))]),
        );
        assert_eq!(answer.check(), Ok(()));
        assert_eq!(row(&answer, "ios").spent_usd, 30.0, "a team's own");
        assert_eq!(
            row(&answer, "app").spent_usd,
            150.0,
            "a team and the team under it"
        );
        assert_eq!(row(&answer, "dev").spent_usd, 150.0);
        assert_eq!(row(&answer, "product").spent_usd, 150.0);
        assert_eq!(
            row(&answer, "ops").spent_usd,
            0.0,
            "nothing runs in a unit with no team"
        );
        assert_eq!(answer.total.spent_usd, 150.0);
    }

    #[test]
    fn a_unit_s_budget_is_its_own_or_its_plan_s_and_the_split_is_what_the_units_below_were_given() {
        let answer = unit_budgets(
            &org(),
            week(),
            at(),
            &spends(&[("app", Some(0.0)), ("ios", Some(0.0))]),
        );
        assert_eq!(
            row(&answer, "ios").cap_usd,
            Some(50),
            "a team with a plan has its plan's"
        );
        assert_eq!(row(&answer, "app").cap_usd, Some(200));
        assert_eq!(row(&answer, "ops").cap_usd, None);
        assert_eq!(
            row(&answer, "ops").state,
            None,
            "a unit with no budget is neither within it nor over it"
        );
        assert_eq!(
            row(&answer, "product").given_usd,
            Some(300),
            "dev's; ops has none"
        );
        assert_eq!(row(&answer, "dev").given_usd, Some(200));
        assert_eq!(row(&answer, "app").given_usd, Some(50));
        assert_eq!(
            row(&answer, "ios").given_usd,
            None,
            "nothing below it has a budget"
        );
        assert_eq!(
            row(&answer, "ops").given_usd,
            None,
            "a unit below it with no budget gives nothing"
        );
        assert!(answer.units.iter().all(|one| !one.exceeded), "{answer:?}");
    }

    #[test]
    fn units_given_more_than_the_unit_has_are_told_and_nothing_else_changes() {
        // app has 200 and gives its team below it 250.
        let mut org = org();
        let mut units: Vec<OrgUnit> = org.units().map(|_| OrgUnit::new(id("x"), "x")).collect();
        units.clear();
        org = org.with_units(vec![
            OrgUnit::new(id("product"), "Product").with_weekly_budget_usd(Some(500)),
            OrgUnit::new(id("dev"), "Dev")
                .with_parent(Some(id("product")))
                .with_weekly_budget_usd(Some(300)),
            OrgUnit::new(id("web"), "Web")
                .with_parent(Some(id("dev")))
                .with_weekly_budget_usd(Some(200)),
            OrgUnit::new(id("api"), "Api")
                .with_parent(Some(id("dev")))
                .with_weekly_budget_usd(Some(200)),
        ]);
        let answer = unit_budgets(&org, week(), at(), &spends(&[]));
        assert_eq!(answer.check(), Ok(()));
        assert_eq!(row(&answer, "dev").given_usd, Some(400));
        assert!(row(&answer, "dev").exceeded, "400 given of 300");
        assert!(!row(&answer, "product").exceeded, "300 given of 500");
        assert_ne!(
            row(&answer, "dev").state,
            Some(BudgetState::Over),
            "the excess stops nothing"
        );
    }

    #[test]
    fn the_state_is_ok_below_eighty_percent_warning_from_it_and_over_at_the_budget() {
        let state_at = |spent: f64| {
            let answer = unit_budgets(
                &org(),
                week(),
                at(),
                &spends(&[("app", Some(spent)), ("ios", Some(0.0))]),
            );
            row(&answer, "app").state
        };
        assert_eq!(state_at(159.0), Some(BudgetState::Ok));
        assert_eq!(state_at(160.0), Some(BudgetState::Warning));
        assert_eq!(state_at(200.0), Some(BudgetState::Over));
        // A unit is not over because the unit above it is.
        let answer = unit_budgets(
            &org(),
            week(),
            at(),
            &spends(&[("app", Some(600.0)), ("ios", Some(0.0))]),
        );
        assert_eq!(row(&answer, "product").state, Some(BudgetState::Over));
        assert_eq!(row(&answer, "ops").state, None);
    }

    #[test]
    fn a_team_whose_usage_is_not_known_makes_every_unit_above_it_partial_and_never_counts_as_zero()
    {
        let answer = unit_budgets(
            &org(),
            week(),
            at(),
            &spends(&[("app", Some(120.0)), ("ios", None)]),
        );
        for unit in ["ios", "app", "dev", "product"] {
            assert!(row(&answer, unit).partial, "{unit}");
        }
        assert!(
            !row(&answer, "ops").partial,
            "a unit that holds no team has a true 0"
        );
        assert!(answer.total.partial);
        assert_eq!(row(&answer, "app").spent_usd, 120.0, "a lower bound");
        // A team missing from the reads is not known either.
        let answer = unit_budgets(&org(), week(), at(), &spends(&[("app", Some(1.0))]));
        assert!(row(&answer, "ios").partial);
    }

    #[test]
    fn the_org_s_frame_is_its_one_top_unit_s_budget_and_none_with_several_or_when_it_has_none() {
        let answer = unit_budgets(
            &org(),
            week(),
            at(),
            &spends(&[("app", Some(450.0)), ("ios", Some(0.0))]),
        );
        assert_eq!(answer.total.cap_usd, Some(500));
        assert_eq!(answer.total.state, Some(BudgetState::Warning));
        assert!(
            answer.total.given_usd.is_none() && !answer.total.exceeded,
            "that is the top unit's row"
        );
        let two_tops = org().with_units(vec![
            OrgUnit::new(id("product"), "Product").with_weekly_budget_usd(Some(500)),
            OrgUnit::new(id("labs"), "Labs").with_weekly_budget_usd(Some(100)),
        ]);
        let answer = unit_budgets(&two_tops, week(), at(), &spends(&[]));
        assert_eq!(
            (answer.total.cap_usd, answer.total.state),
            (None, None),
            "no one frame"
        );
        let no_budget = org().with_units(vec![OrgUnit::new(id("product"), "Product")]);
        assert_eq!(
            unit_budgets(&no_budget, week(), at(), &spends(&[]))
                .total
                .cap_usd,
            None
        );
    }

    #[test]
    fn an_org_written_with_departments_has_no_unit_rows_and_the_spend_of_every_team() {
        let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
        let old = OrgDefinition::new(
            id("acme"),
            "Acme".into(),
            root,
            "2026-12-01T00:00:00Z".into(),
        )
        .with_teams(vec![
            TeamPlace::new(id("app"), "App", "https://one.example.com"),
            TeamPlace::new(id("web"), "Web", "https://two.example.com"),
        ]);
        let answer = unit_budgets(
            &old,
            week(),
            at(),
            &spends(&[("app", Some(10.0)), ("web", Some(5.0))]),
        );
        assert!(answer.units.is_empty());
        assert_eq!((answer.total.spent_usd, answer.total.cap_usd), (15.0, None));
        assert_eq!(answer.check(), Ok(()));
    }

    #[test]
    fn a_given_sum_is_in_sixty_four_bits() {
        let big = u32::MAX;
        let org = org().with_units(vec![
            OrgUnit::new(id("product"), "Product").with_weekly_budget_usd(Some(big)),
            OrgUnit::new(id("a"), "A")
                .with_parent(Some(id("product")))
                .with_weekly_budget_usd(Some(big)),
            OrgUnit::new(id("b"), "B")
                .with_parent(Some(id("product")))
                .with_weekly_budget_usd(Some(big)),
        ]);
        let answer = unit_budgets(&org, week(), at(), &spends(&[]));
        assert_eq!(row(&answer, "product").given_usd, Some(2 * u64::from(big)));
        assert!(row(&answer, "product").exceeded);
    }

    #[test]
    fn a_split_equal_to_the_budget_is_not_an_excess() {
        let org = org().with_units(vec![
            OrgUnit::new(id("product"), "Product").with_weekly_budget_usd(Some(300)),
            OrgUnit::new(id("a"), "A")
                .with_parent(Some(id("product")))
                .with_weekly_budget_usd(Some(100)),
            OrgUnit::new(id("b"), "B")
                .with_parent(Some(id("product")))
                .with_weekly_budget_usd(Some(200)),
        ]);
        let answer = unit_budgets(&org, week(), at(), &spends(&[]));
        assert_eq!(row(&answer, "product").given_usd, Some(300));
        assert!(!row(&answer, "product").exceeded, "300 given of 300");
    }
}
