use super::*;
use crate::mcp::org_changes::Applied;
use agency_core::reorganize::Reorganization;
use async_trait::async_trait;
use std::sync::Mutex;

/// A holder that keeps the figures it was given and answers `answer`.
struct Holder {
    given: Mutex<Vec<(UnitFigures, Option<String>)>>,
    answer: Result<Applied, String>,
}

impl Holder {
    fn answering(answer: Result<Applied, String>) -> Self {
        Self {
            given: Mutex::default(),
            answer,
        }
    }

    fn given(&self) -> Vec<(UnitFigures, Option<String>)> {
        self.given.lock().unwrap().clone()
    }
}

#[async_trait]
impl UnitHolder for Holder {
    fn unit(&self) -> String {
        "dev".into()
    }

    fn described(&self, _: &Reorganization) -> Vec<String> {
        unreachable!("figures are described by the tool")
    }

    async fn apply(&self, _: Reorganization, _: Option<String>) -> Result<Applied, String> {
        unreachable!("set_budgets_and_targets changes no shape")
    }

    async fn set_figures(
        &self,
        figures: UnitFigures,
        note: Option<String>,
    ) -> Result<Applied, String> {
        self.given.lock().unwrap().push((figures, note));
        self.answer.clone()
    }
}

fn agent() -> Agent {
    Agent {
        org: Id::parse("acme").unwrap(),
        team: Id::parse("dev").unwrap(),
        name: "scout".into(),
    }
}

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn text(answer: &Value) -> &str {
    answer["content"][0]["text"].as_str().unwrap()
}

#[tokio::test]
async fn the_figures_and_the_note_reach_the_holder_as_the_agent_stated_them() {
    let holder = Holder::answering(Ok(Applied::Marked { version: 9 }));
    let given = json!({
        "budgets": [{ "unit": "web", "weeklyBudgetUsd": 300 }, { "unit": "qa", "weeklyBudgetUsd": null }],
        "targets": [{ "unit": "web", "kpi": "activation", "value": "41.5", "by": "2027-03-31" }],
        "clearTargets": [{ "unit": "qa", "kpi": "churn" }],
        "note": "alice asked"
    });
    let answer = call(&agent(), &holder, given).await;
    assert_eq!(answer["isError"], false, "{answer}");
    let target = Target::new(
        id("activation"),
        TargetValue::parse("41.5").unwrap(),
        Date::parse("2027-03-31").unwrap(),
    );
    let expected = UnitFigures {
        budgets: vec![(id("web"), Some(300)), (id("qa"), None)],
        targets: vec![
            TargetChange::Set {
                unit: id("web"),
                target,
            },
            TargetChange::Clear {
                unit: id("qa"),
                kpi: id("churn"),
            },
        ],
    };
    assert_eq!(holder.given(), [(expected, Some("alice asked".into()))]);
    let said = text(&answer);
    assert!(said.contains("as version 9"), "{said}");
    for line in [
        "set the weekly budget of unit web to 300 USD",
        "take away the weekly budget of unit qa",
        "set the target of unit web for activation to 41.5 by 2027-03-31",
        "take out the target of unit qa for churn",
    ] {
        assert!(said.contains(line), "{line} in {said}");
    }
}

#[tokio::test]
async fn what_the_roots_node_refuses_is_a_tool_error() {
    let holder = Holder::answering(Err("past its ceiling of 100".into()));
    let given = json!({ "budgets": [{ "unit": "web", "weeklyBudgetUsd": 300 }] });
    let answer = call(&agent(), &holder, given).await;
    assert_eq!(answer["isError"], true);
    assert_eq!(
        text(&answer).lines().next(),
        Some("Refused: past its ceiling of 100")
    );
}

#[tokio::test]
async fn what_is_not_budgets_and_targets_never_reaches_the_holder() {
    let holder = Holder::answering(Ok(Applied::Marked { version: 1 }));
    for given in [
        json!({}),
        json!({ "budgets": [], "targets": [], "clearTargets": [] }),
        json!({ "budgets": [{ "unit": "web" }] }),
        json!({ "budgets": [{ "unit": "web", "weeklyBudgetUsd": -1 }] }),
        json!({ "budgets": [{ "unit": "web", "weeklyBudgetUsd": 1.5 }] }),
        json!({ "targets": [{ "unit": "web", "kpi": "a", "value": "41.50", "by": "2027-03-31" }] }),
        json!({ "targets": [{ "unit": "web", "kpi": "a", "value": 41.5, "by": "2027-03-31" }] }),
        json!({ "targets": [{ "unit": "web", "kpi": "a", "value": "1", "by": "31/03/2027" }] }),
        json!({ "clearTargets": [{ "unit": "web" }] }),
        json!({ "budgets": [{ "unit": "Not An Id", "weeklyBudgetUsd": 1 }] }),
        json!({ "units": [{ "id": "web" }] }),
        json!({ "budgets": [{ "unit": "web", "weeklyBudgetUsd": 1 }], "note": 3 }),
        json!("web=300"),
    ] {
        let answer = call(&agent(), &holder, given.clone()).await;
        assert_eq!(answer["isError"], true, "{given}: {answer}");
    }
    assert!(holder.given().is_empty());
}
