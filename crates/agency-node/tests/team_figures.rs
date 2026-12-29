//! The figures a team's runtime is handed with `view`: for each KPI the team's plan aims at, the latest number the owner
//! entered when the signed definition marks the KPI as shown to teams, and otherwise only that it is not shown. The
//! numbers are the owner's: a team sees the one latest number of a marked KPI its own plan aims at, and nothing else.
//! All figures here are made up.
mod common;

use agency_core::config::HostedTeam;
use agency_core::departments::plan_team;
use agency_core::kpis::{self, Change};
use agency_core::ports::{PartialRuntime, TeamRuntime};
use agency_core::team_figures::figures_of;
use agency_proto::figures::KpiFigure;
use agency_proto::org::{Allocation, TeamPlan};
use agency_proto::outcome::{Currency, GoodWhen, Kpi, KpiKind, KpiUnit};
use agency_proto::runtime::RuntimeError;
use common::{alice, alice_on, body, get, id, memory_runtime, node, post, Running, TOKEN};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

const OBSERVATIONS: &str = "/api/orgs/acme/outcomes/observations";

fn kpi(name: &str, unit: KpiUnit, shown: bool) -> Kpi {
    Kpi {
        id: id(name),
        label: name.into(),
        kind: KpiKind::Product,
        unit,
        good_when: GoodWhen::Higher,
        shown_to_teams: shown,
    }
}

fn plan() -> TeamPlan {
    let allocation = Allocation {
        new_feature: 40,
        improvement: 20,
        maintenance: 20,
        debt: 15,
        incident: 5,
    };
    TeamPlan::new(allocation, 500)
}

/// Alice's node: a plan for the team `app` that aims at `activation` (shown, twice), `revenue` (not shown) and `latency`
/// (shown, no number); `retention` is shown and no plan aims at it.
async fn node_with_aims() -> Running {
    let (alice, _) = alice().await;
    plan_team(&alice.node, &id("acme"), &id("app"), Some(plan())).unwrap();
    let yen = KpiUnit::Money {
        currency: Currency::parse("JPY").unwrap(),
    };
    for one in [
        kpi("activation", KpiUnit::Percent, true),
        kpi("revenue", yen, false),
        kpi("latency", KpiUnit::Seconds, true),
        kpi("retention", KpiUnit::Percent, true),
    ] {
        kpis::add(&alice.node, &id("acme"), one).unwrap();
    }
    for (epic, name) in [
        ("app#1", "activation"),
        ("app#2", "revenue"),
        ("app#3", "latency"),
        ("app#4", "activation"),
    ] {
        kpis::aim(&alice.node, &id("acme"), &id("app"), epic.into(), &id(name)).unwrap();
    }
    alice
}

async fn enter_with(running: &Running, input: Value) {
    let (status, saved) = body(
        post(running, OBSERVATIONS, &input)
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, reqwest::StatusCode::OK, "{saved}");
}

async fn enter(running: &Running, kpi: &str, date: &str, value: f64) {
    enter_with(running, json!({ "kpi": kpi, "date": date, "value": value })).await;
}

fn hosted(alice: &Running) -> HostedTeam {
    alice.node.hosted(&id("acme"), &id("app")).unwrap()
}

fn figures(alice: &Running) -> Vec<KpiFigure> {
    let definition = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    figures_of(&alice.node, &definition.body, &hosted(alice)).unwrap()
}

fn as_json(figures: &[KpiFigure]) -> Value {
    serde_json::to_value(figures).unwrap()
}

#[tokio::test]
async fn a_team_is_handed_the_latest_number_of_a_marked_kpi_its_plan_aims_at_and_otherwise_only_that_it_is_not_shown(
) {
    let alice = node_with_aims().await;
    enter(&alice, "activation", "2026-11-20", 41.5).await;
    enter(&alice, "revenue", "2026-11-20", 1_350_000.0).await;
    enter(&alice, "retention", "2026-11-20", 77.0).await;
    assert_eq!(
        as_json(&figures(&alice)),
        json!([
            { "kpi": "activation", "value": "41.5", "at": "2026-11-20T00:00:00Z", "source": "manual" },
            { "kpi": "revenue", "withheld": true },
            { "kpi": "latency" },
        ]),
        "one entry for each KPI the plan aims at, in the plan's order, once each; no number of a KPI that is not marked; none of a KPI no aim names"
    );
}

#[tokio::test]
async fn the_number_is_the_one_of_the_latest_day_and_a_later_entry_of_a_day_replaces_an_earlier() {
    let alice = node_with_aims().await;
    enter(&alice, "activation", "2026-11-21", 50.0).await;
    enter(&alice, "activation", "2026-11-18", 60.0).await;
    enter(&alice, "activation", "2026-11-21", 52.25).await;
    assert_eq!(
        as_json(&figures(&alice))[0],
        json!({ "kpi": "activation", "value": "52.25", "at": "2026-11-21T00:00:00Z", "source": "manual" })
    );
}

#[tokio::test]
async fn a_connector_is_never_named_and_the_source_is_manual_or_connector() {
    let alice = node_with_aims().await;
    enter_with(&alice, json!({ "kpi": "activation", "date": "2026-11-20", "value": 40.0, "connector": "analytics-export" })).await;
    assert_eq!(as_json(&figures(&alice))[0]["source"], "connector");
    enter_with(
        &alice,
        json!({ "kpi": "activation", "date": "2026-11-22", "value": 41.0 }),
    )
    .await;
    assert_eq!(as_json(&figures(&alice))[0]["source"], "manual");
}

#[tokio::test]
async fn the_mark_is_a_change_of_the_definition_and_takes_the_number_away_when_it_is_taken_off() {
    let alice = node_with_aims().await;
    enter(&alice, "revenue", "2026-11-20", 1_350_000.0).await;
    assert_eq!(
        as_json(&figures(&alice))[1],
        json!({ "kpi": "revenue", "withheld": true })
    );
    let on = Change {
        shown_to_teams: Some(true),
        ..Change::default()
    };
    kpis::change(&alice.node, &id("acme"), &id("revenue"), on).unwrap();
    assert_eq!(
        as_json(&figures(&alice))[1],
        json!({ "kpi": "revenue", "value": "1350000", "at": "2026-11-20T00:00:00Z", "source": "manual" })
    );
    let off = Change {
        shown_to_teams: Some(false),
        ..Change::default()
    };
    kpis::change(&alice.node, &id("acme"), &id("revenue"), off).unwrap();
    assert_eq!(
        as_json(&figures(&alice))[1],
        json!({ "kpi": "revenue", "withheld": true })
    );
}

#[tokio::test]
async fn a_team_with_no_aim_is_handed_none() {
    let (alice, _) = alice().await;
    assert_eq!(figures(&alice), vec![]);
}

/// A runtime that records the figures it is offered, over the in-memory one.
struct Spy {
    inner: Arc<dyn TeamRuntime>,
    offered: Mutex<Vec<(String, String, Vec<KpiFigure>)>>,
}

#[async_trait::async_trait]
impl PartialRuntime for Spy {
    fn offer_figures(&self, team: &HostedTeam, as_of: String, figures: Vec<KpiFigure>) {
        self.offered
            .lock()
            .unwrap()
            .push((team.team.to_string(), as_of, figures));
    }

    async fn view(&self, team: &HostedTeam) -> Result<agency_proto::TeamView, RuntimeError> {
        self.inner.view(team).await
    }

    async fn talk_setup(
        &self,
        team: &HostedTeam,
    ) -> Result<agency_core::talk_check::TalkSetup, RuntimeError> {
        self.inner.talk_setup(team).await
    }

    async fn decide(
        &self,
        team: &HostedTeam,
        decision: agency_proto::RuntimeDecision,
    ) -> Result<(), RuntimeError> {
        self.inner.decide(team, decision).await
    }

    async fn token_usage(
        &self,
        team: &HostedTeam,
        days: u32,
    ) -> Result<agency_proto::TokenUsage, RuntimeError> {
        self.inner.token_usage(team, days).await
    }

    async fn activity(
        &self,
        team: &HostedTeam,
        since: &agency_proto::Timestamp,
        limit: u32,
    ) -> Result<agency_proto::activity::Activity, RuntimeError> {
        self.inner.activity(team, since, limit).await
    }
}

#[tokio::test]
async fn every_read_of_the_view_offers_the_runtime_the_figures_of_the_team_as_of_now() {
    let (inner, memory) = memory_runtime();
    let spy = Arc::new(Spy {
        inner,
        offered: Mutex::new(vec![]),
    });
    let alice = alice_on(node("alice", spy.clone()).await, &memory);
    plan_team(&alice.node, &id("acme"), &id("app"), Some(plan())).unwrap();
    kpis::add(
        &alice.node,
        &id("acme"),
        kpi("activation", KpiUnit::Percent, true),
    )
    .unwrap();
    kpis::aim(
        &alice.node,
        &id("acme"),
        &id("app"),
        "app#1".into(),
        &id("activation"),
    )
    .unwrap();
    enter(&alice, "activation", "2026-11-20", 41.5).await;
    assert!(
        spy.offered.lock().unwrap().is_empty(),
        "nothing before a read"
    );
    let (status, _) = body(
        get(&alice, "/api/orgs/acme/teams/app/view")
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, reqwest::StatusCode::OK);
    let offered = spy.offered.lock().unwrap();
    assert_eq!(offered.len(), 1);
    assert_eq!(offered[0].0, "app");
    assert_eq!(
        offered[0].1, "2026-11-24T12:00:00Z",
        "the node's time, to the second"
    );
    assert_eq!(
        as_json(&offered[0].2),
        json!([{ "kpi": "activation", "value": "41.5", "at": "2026-11-20T00:00:00Z", "source": "manual" }])
    );
}
