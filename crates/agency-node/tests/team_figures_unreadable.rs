//! A KPI that is not marked as shown to teams, or that the team's plan does not aim at, has no number in what the team's
//! runtime is handed, also when the owner's numbers cannot be read: what is handed then holds no number, and never what
//! was handed before the mark or the aim was taken away. The runtime adapter hands with `view` the figures last offered, so
//! the last offer is what the team gets. All figures here are made up.
mod common;

use agency_core::config::HostedTeam;
use agency_core::departments::plan_team;
use agency_core::kpis::{self, Change};
use agency_core::ports::{PartialRuntime, TeamRuntime};
use agency_proto::figures::KpiFigure;
use agency_proto::org::{Allocation, TeamPlan};
use agency_proto::outcome::{GoodWhen, Kpi, KpiKind, KpiUnit};
use agency_proto::runtime::RuntimeError;
use common::{alice_on, body, get, id, memory_runtime, node, post, Running, TOKEN};
use serde_json::{json, Value};
use std::io::Write;
use std::sync::{Arc, Mutex};

const OBSERVATIONS: &str = "/api/orgs/acme/outcomes/observations";
const SPOILED: &str = r#"{"kpi":"activation","value":"1"#;

fn kpi(name: &str, shown: bool) -> Kpi {
    Kpi {
        id: id(name),
        label: name.into(),
        kind: KpiKind::Product,
        unit: KpiUnit::Percent,
        good_when: GoodWhen::Higher,
        shown_to_teams: shown,
    }
}

fn plan() -> TeamPlan {
    TeamPlan::new(
        Allocation {
            new_feature: 40,
            improvement: 20,
            maintenance: 20,
            debt: 15,
            incident: 5,
        },
        500,
    )
}

struct Spy {
    inner: Arc<dyn TeamRuntime>,
    offered: Mutex<Vec<Vec<KpiFigure>>>,
}

#[async_trait::async_trait]
impl PartialRuntime for Spy {
    fn offer_figures(&self, _team: &HostedTeam, _as_of: String, figures: Vec<KpiFigure>) {
        self.offered.lock().unwrap().push(figures);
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

async fn enter(running: &Running, kpi: &str, value: f64) {
    let input = json!({ "kpi": kpi, "date": "2026-11-20", "value": value });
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

async fn read_view(running: &Running) {
    let _ = body(
        get(running, "/api/orgs/acme/teams/app/view")
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await;
}

fn spoil_the_numbers(running: &Running) {
    let path = running.data_dir().join("outcomes/acme.jsonl");
    let mut file = std::fs::OpenOptions::new().append(true).open(path).unwrap();
    writeln!(file, "{SPOILED}").unwrap();
}

fn last_offer(spy: &Spy) -> Value {
    serde_json::to_value(
        spy.offered
            .lock()
            .unwrap()
            .last()
            .cloned()
            .unwrap_or_default(),
    )
    .unwrap()
}

async fn setup() -> (Arc<Spy>, Running) {
    let (inner, memory) = memory_runtime();
    let spy = Arc::new(Spy {
        inner,
        offered: Mutex::new(vec![]),
    });
    let alice = alice_on(node("alice", spy.clone()).await, &memory);
    plan_team(&alice.node, &id("acme"), &id("app"), Some(plan())).unwrap();
    for one in [kpi("activation", true), kpi("revenue", true)] {
        kpis::add(&alice.node, &id("acme"), one).unwrap();
    }
    for (epic, name) in [("app#1", "activation"), ("app#2", "revenue")] {
        kpis::aim(&alice.node, &id("acme"), &id("app"), epic.into(), &id(name)).unwrap();
    }
    enter(&alice, "activation", 41.5).await;
    enter(&alice, "revenue", 1_350_000.0).await;
    read_view(&alice).await;
    (spy, alice)
}

#[tokio::test]
async fn a_mark_taken_off_while_the_numbers_cannot_be_read_leaves_no_number() {
    let (spy, alice) = setup().await;
    assert_eq!(
        last_offer(&spy)[1]["value"],
        "1350000",
        "the number was handed while it was marked"
    );
    kpis::change(
        &alice.node,
        &id("acme"),
        &id("revenue"),
        Change {
            shown_to_teams: Some(false),
            ..Change::default()
        },
    )
    .unwrap();
    spoil_the_numbers(&alice);
    read_view(&alice).await;
    assert_eq!(
        last_offer(&spy),
        json!([{ "kpi": "activation" }, { "kpi": "revenue", "withheld": true }]),
        "a KPI still marked is said to have no number, and the one that is not marked is withheld"
    );
}

#[tokio::test]
async fn an_aim_taken_out_while_the_numbers_cannot_be_read_leaves_the_kpi_out() {
    let (spy, alice) = setup().await;
    kpis::unaim(
        &alice.node,
        &id("acme"),
        &id("app"),
        "app#2",
        &id("revenue"),
    )
    .unwrap();
    spoil_the_numbers(&alice);
    read_view(&alice).await;
    assert_eq!(last_offer(&spy), json!([{ "kpi": "activation" }]));
}
