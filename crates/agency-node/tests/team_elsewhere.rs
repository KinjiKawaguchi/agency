//! The tickets the live sessions of the org's other teams work on, handed to a team's runtime with `view` (docs/protocol.md,
//! "Tickets worked on elsewhere"): what the live agents of every other team of the org hold, with the team and the time the node
//! had its view; never the team's own, nothing of an agent that is away, and nothing of a team whose view cannot be read.
mod common;

use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::ports::{PartialRuntime, TeamRuntime};
use agency_core::units::{self, UnitChange};
use agency_core::views::Replica;
use agency_proto::elsewhere::{HandedElsewhere, TicketElsewhere};
use agency_proto::org_units::OrgUnit;
use agency_proto::runtime::RuntimeError;
use agency_proto::view::PersonStatus;
use agency_proto::{TeamView, Timestamp};
use common::{alice_on, body, get, id, joined_bob, memory_runtime, node, Running, TOKEN};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

fn person(id: &str, state: &str, holding: &[&str]) -> PersonStatus {
    serde_json::from_value(json!({
        "id": id, "label": id, "kind": "agent", "role": "member", "state": state,
        "status": "", "holding": holding
    }))
    .unwrap()
}

/// What each team's agents hold: a live worker and an agent that is away.
fn people_of(team: &str) -> Vec<PersonStatus> {
    vec![
        person("worker", "working", &[&format!("{team}#1"), "notes"]),
        person("idle", "away", &[&format!("{team}#2")]),
    ]
}

/// A runtime over the in-memory one whose views list `people_of` each team, that cannot read the teams in `down`, and that
/// records what it is offered for the team `app`.
struct Spy {
    inner: Arc<dyn TeamRuntime>,
    down: Vec<&'static str>,
    takes: bool,
    offered: Mutex<Vec<HandedElsewhere>>,
    read: Mutex<Vec<String>>,
}

#[async_trait::async_trait]
impl PartialRuntime for Spy {
    fn offer_tickets_elsewhere(&self, team: &HostedTeam, elsewhere: HandedElsewhere) {
        if team.team.as_str() == "app" {
            self.offered.lock().unwrap().push(elsewhere);
        }
    }

    async fn takes_tickets_elsewhere(&self, _team: &HostedTeam) -> bool {
        self.takes
    }

    async fn takes_needs_below(&self, _team: &HostedTeam) -> bool {
        false
    }

    async fn view(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        self.read
            .lock()
            .unwrap()
            .push(team.team.as_str().to_owned());
        if self.down.contains(&team.team.as_str()) {
            return Err(RuntimeError {
                status: 503,
                message: "down".into(),
            });
        }
        let mut view = self.inner.view(team).await?;
        view.people = people_of(team.team.as_str());
        Ok(view)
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
        since: &Timestamp,
        limit: u32,
    ) -> Result<agency_proto::activity::Activity, RuntimeError> {
        self.inner.activity(team, since, limit).await
    }
}

fn placed_on(url: &str) -> UnitChange {
    UnitChange {
        team: Some(Some(url.to_owned())),
        ..UnitChange::default()
    }
}

fn unit_in(name: &str, parent: &str) -> OrgUnit {
    let mut unit = OrgUnit::new(id(name), name);
    unit.parent = Some(id(parent));
    unit
}

/// Alice's org in units: `app`, with `web` and `down` (cannot be read) below it and `side` beside it, all on alice's node, and
/// `lab` and `far` on bob's node, read as replicas.
async fn org(down: Vec<&'static str>, takes: bool) -> (Running, Arc<Spy>, Running) {
    let (inner, memory) = memory_runtime();
    let spy = Arc::new(Spy {
        inner,
        down,
        takes,
        offered: Mutex::new(vec![]),
        read: Mutex::new(vec![]),
    });
    let alice = alice_on(node("alice", spy.clone()).await, &memory);
    let bob = joined_bob(&alice).await;
    let acme = id("acme");
    units::org_shape(&alice.node, &acme).unwrap();
    units::add(
        &alice.node,
        &acme,
        OrgUnit::new(id("app-sibling"), "Sibling"),
    )
    .unwrap();
    for (name, parent) in [
        ("web", "app"),
        ("down", "app"),
        ("lab", "app"),
        ("far", "app"),
        ("side", "app-sibling"),
    ] {
        units::add(&alice.node, &acme, unit_in(name, parent)).unwrap();
    }
    agency_core::peer_about::read_origin(&alice.node, &acme, &bob.url())
        .await
        .unwrap();
    for name in ["web", "down", "side"] {
        alice
            .node
            .update_config(|config| {
                let runtime = RuntimeCommand::of(vec!["/nonexistent".into()]);
                config.teams.push(HostedTeam::new(
                    acme.clone(),
                    id(name),
                    id("alice"),
                    runtime,
                ));
            })
            .unwrap();
        units::change(&alice.node, &acme, &id(name), placed_on(&alice.url())).unwrap();
    }
    for name in ["lab", "far"] {
        units::change(&alice.node, &acme, &id(name), placed_on(&bob.url())).unwrap();
    }
    (alice, spy, bob)
}

async fn read_app(alice: &Running) {
    let (status, said) = body(
        get(alice, "/api/orgs/acme/teams/app/view")
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, reqwest::StatusCode::OK, "{said}");
}

/// Keeps for `team` a copy of a view that names `named` and lists `people_of(named)`.
fn replica_of(alice: &Running, team: &str, named: &str, view_of: &TeamView, fetched_at: &str) {
    let mut view = view_of.clone();
    view.team = id(named);
    view.people = people_of(named);
    let replica = Replica {
        fetched_at: Some(fetched_at.to_owned()),
        tried_at: fetched_at.to_owned(),
        view: Some(view),
        ..Replica::default()
    };
    alice
        .node
        .store()
        .save_replica(&id("acme"), &id(team), &replica)
        .unwrap();
}

async fn app_view(alice: &Running, spy: &Spy) -> TeamView {
    let hosted = alice.node.hosted(&id("acme"), &id("app")).unwrap();
    spy.inner.view(&hosted).await.unwrap()
}

fn as_json(elsewhere: &[TicketElsewhere]) -> Value {
    serde_json::to_value(elsewhere).unwrap()
}

#[tokio::test]
async fn a_team_is_handed_what_the_live_agents_of_every_other_team_hold() {
    let (alice, spy, _bob) = org(vec!["down"], true).await;
    let view = app_view(&alice, &spy).await;
    replica_of(&alice, "lab", "lab", &view, "2026-11-22T10:00:00Z");
    replica_of(&alice, "far", "web", &view, "2026-11-22T10:00:00Z");
    read_app(&alice).await;
    let offered = spy.offered.lock().unwrap();
    let elsewhere = offered.last().expect("offered before the read");
    assert_eq!(
        as_json(&elsewhere.tickets),
        json!([
            { "team": "web", "ticket": "web#1", "asOf": "2026-11-24T12:00:00Z" },
            { "team": "lab", "ticket": "lab#1", "asOf": "2026-11-22T10:00:00Z" },
            { "team": "side", "ticket": "side#1", "asOf": "2026-11-24T12:00:00Z" },
        ]),
        "a team here as of the node's read, one on another node as of its copy, one beside the unit too; not app (the team \
         itself), not down (unreadable), not far (its copy names another team), not what an away agent holds, not `notes`"
    );
}

#[tokio::test]
async fn a_team_never_read_is_left_out() {
    let (alice, spy, _bob) = org(vec![], true).await;
    read_app(&alice).await;
    let offered = spy.offered.lock().unwrap();
    let teams: Vec<&str> = offered
        .last()
        .unwrap()
        .tickets
        .iter()
        .map(|one| one.team.as_str())
        .collect();
    assert_eq!(
        teams,
        vec!["web", "down", "side"],
        "lab and far have no copy yet"
    );
}

#[tokio::test]
async fn a_runtime_that_takes_none_makes_no_read_of_the_other_teams() {
    let (alice, spy, _bob) = org(vec![], false).await;
    read_app(&alice).await;
    assert!(spy.offered.lock().unwrap().is_empty(), "nothing is offered");
    assert_eq!(
        *spy.read.lock().unwrap(),
        vec!["app".to_owned()],
        "only the team itself is read"
    );
}
