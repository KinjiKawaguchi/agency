//! How this week's spend stands against the weekly budget of every unit and of the org (`GET /api/orgs/<org>/budget`):
//! each unit owns one budget, the org's frame is its one top unit's, what a unit gave to the units below is told and never
//! refused, and a team whose usage cannot be read makes the units above it `partial`, never zero.
mod common;

use agency_adapters::budget::unit_budget_status;
use agency_core::error::ErrorKind;
use agency_core::invites::{invite, join};
use agency_proto::budget::BudgetState;
use agency_proto::unit_budgets::{UnitBudget, UnitBudgets};
use agency_proto::Role;
use common::{alice, body, get, id, node, put_org_in_units, Running};
use serde_json::{json, Value};

/// The usage of the memory runtime: 170 dollars from this week's Monday through Tuesday (2026-11-24T12:00Z), and the
/// days before and after that do not count.
fn usage(memory: &std::sync::Mutex<agency_adapters::memory::MemoryRuntimeState>) {
    memory.lock().unwrap().usage = Some(
        serde_json::from_value(json!({
            "org": "acme", "team": "app", "days": 7, "generatedAt": "2026-11-24T12:00:00Z",
            "byDay": [
                { "date": "2026-11-22", "costUsd": { "agent": 90.0 } },
                { "date": "2026-11-23", "costUsd": { "agent": 100.0, "person": 20.0 } },
                { "date": "2026-11-24", "costUsd": { "agent": 50.0 } },
                { "date": "2026-11-25", "costUsd": { "agent": 1000.0 } }
            ],
            "byPerson": []
        }))
        .unwrap(),
    );
}

type Memory = std::sync::Arc<std::sync::Mutex<agency_adapters::memory::MemoryRuntimeState>>;

/// product (1000) holds the team `app` (200) and `studio` (900, no team): 1100 given of 1000.
async fn in_units() -> (Running, Memory, Running) {
    let (alice, memory) = alice().await;
    // Carol answers for the org, joining before its version is written in units.
    let carol = node("carol", common::memory_runtime().0).await;
    let link = invite(&alice.node, &id("acme"), None, Role::Answerer).unwrap();
    join(&carol.node, &link, |_| true).await.unwrap();
    let node = alice.url();
    put_org_in_units(
        &alice,
        json!([
            { "id": "product", "label": "Product", "head": "alice", "weeklyBudgetUsd": 1000 },
            { "id": "app", "label": "App", "parent": "product", "team": { "node": node }, "weeklyBudgetUsd": 200 },
            { "id": "studio", "label": "Studio", "parent": "product", "weeklyBudgetUsd": 900 },
        ]),
        json!([]),
        &[("alice", "product")],
        "product",
    );
    usage(&memory);
    (alice, memory, carol)
}

fn row<'a>(answer: &'a UnitBudgets, unit: &str) -> &'a UnitBudget {
    let found = answer.units.iter().find(|one| one.unit == Some(id(unit)));
    found.unwrap_or_else(|| panic!("no row for {unit}: {answer:?}"))
}

#[tokio::test]
async fn each_unit_has_its_row_the_week_through_today_and_the_org_s_frame_is_the_top_unit_s() {
    let (alice, _, _) = in_units().await;
    let answer = unit_budget_status(&alice.node, &id("acme")).await.unwrap();
    assert_eq!(answer.check(), Ok(()));
    assert_eq!(answer.week_start.as_str(), "2026-11-23");
    let order: Vec<&str> = answer
        .units
        .iter()
        .map(|one| one.unit.as_ref().unwrap().as_str())
        .collect();
    assert_eq!(
        order,
        ["product", "app", "studio"],
        "in the definition's order"
    );
    let app = row(&answer, "app");
    assert_eq!(
        (app.spent_usd, app.cap_usd),
        (170.0, Some(200)),
        "not the Sunday, not the day after today"
    );
    assert_eq!(app.state, Some(BudgetState::Warning), "170 of 200");
    assert_eq!(row(&answer, "product").spent_usd, 170.0, "the team in it");
    assert_eq!(row(&answer, "studio").spent_usd, 0.0, "no team runs in it");
    assert_eq!(answer.total.spent_usd, 170.0);
    assert_eq!(
        answer.total.cap_usd,
        Some(1000),
        "the org's frame is the top unit's own budget"
    );
    assert_eq!(answer.total.state, Some(BudgetState::Ok));
}

#[tokio::test]
async fn units_given_more_than_the_unit_has_are_told_and_nothing_is_stopped() {
    let (alice, _, _) = in_units().await;
    let answer = unit_budget_status(&alice.node, &id("acme")).await.unwrap();
    let product = row(&answer, "product");
    assert_eq!(product.given_usd, Some(1100), "200 and 900");
    assert!(product.exceeded, "1100 given of 1000");
    assert_eq!(
        product.state,
        Some(BudgetState::Ok),
        "the excess stops nothing: the spend is 170 of 1000"
    );
    assert!(!row(&answer, "app").exceeded && row(&answer, "app").given_usd.is_none());
}

#[tokio::test]
async fn a_team_whose_usage_cannot_be_read_makes_the_units_above_it_partial_and_never_zero() {
    let (alice, memory, _) = in_units().await;
    memory.lock().unwrap().usage = None;
    let answer = unit_budget_status(&alice.node, &id("acme")).await.unwrap();
    for unit in ["app", "product"] {
        assert!(row(&answer, unit).partial, "{unit}");
    }
    assert!(answer.total.partial);
    assert!(
        !row(&answer, "studio").partial,
        "no team runs in it: a true 0"
    );
    assert_eq!(answer.check(), Ok(()));
}

#[tokio::test]
async fn an_org_written_with_departments_has_no_unit_rows_and_the_spend_of_every_team() {
    let (alice, memory) = alice().await;
    usage(&memory);
    let answer = unit_budget_status(&alice.node, &id("acme")).await.unwrap();
    assert!(answer.units.is_empty());
    assert_eq!(
        (answer.total.spent_usd, answer.total.cap_usd),
        (170.0, None)
    );
}

#[tokio::test]
async fn an_answerer_reads_nothing_and_an_org_the_account_is_not_in_is_not_found() {
    let (alice, _, carol) = in_units().await;
    let refused = unit_budget_status(&alice.node, &id("other"))
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::NotFound);
    let refused = unit_budget_status(&carol.node, &id("acme"))
        .await
        .unwrap_err();
    assert_eq!(
        refused.kind,
        ErrorKind::Forbidden,
        "an answerer reads no usage"
    );
}

async fn client_budgets(running: &Running, org: &str) -> (reqwest::StatusCode, Value) {
    body(
        get(running, &format!("/api/orgs/{org}/budget"))
            .send()
            .await
            .unwrap(),
    )
    .await
}

#[tokio::test]
async fn the_route_answers_the_function_leaves_out_what_has_no_value_and_refuses_as_the_team_route_does(
) {
    let (alice, _, carol) = in_units().await;
    let (status, answer) = client_budgets(&alice, "acme").await;
    assert_eq!(status, 200, "{answer}");
    let read: UnitBudgets = serde_json::from_value(answer.clone()).unwrap();
    assert_eq!(read.check(), Ok(()), "an answer a screen can draw");
    assert!(
        !answer.to_string().contains("null"),
        "left out, never null: {answer}"
    );
    assert!(
        answer["units"][2].get("capUsd").is_some() && answer["units"][1].get("givenUsd").is_none()
    );
    assert_eq!(client_budgets(&alice, "other").await.0, 404);
    assert_eq!(client_budgets(&carol, "acme").await.0, 403);
}
