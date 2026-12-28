//! The teams below a team that need members, handed to its runtime with `view` (docs/protocol.md, "Teams that need members"):
//! the teams under the team's own unit that say so, with how many issues wait, since when and as of when the node had their
//! view; no issue is named, a team whose view cannot be read is left out, and teams that are not below are never handed.
mod common;

use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::ports::{PartialRuntime, TeamRuntime};
use agency_core::units::{self, UnitChange};
use agency_core::views::Replica;
use agency_proto::needs::{NeedingIssue, NeedsBelow, NeedsMembers};
use agency_proto::org_units::OrgUnit;
use agency_proto::runtime::RuntimeError;
use agency_proto::{TeamView, Timestamp};
use common::{alice_on, body, get, id, joined_bob, memory_runtime, node, Running, TOKEN};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

fn needs(waited: &[u32]) -> NeedsMembers {
    NeedsMembers {
        since: Timestamp::parse("2026-11-23T08:00:00Z").unwrap(),
        issues: waited
            .iter()
            .map(|hours| NeedingIssue {
                reference: "app#9".to_owned(),
                priority: Some("high".to_owned()),
                waited_hours: *hours,
            })
            .collect(),
    }
}

/// A runtime over the in-memory one that says which teams need members and which cannot be read, and records what it is
/// offered for the team `app`.
struct Spy {
    inner: Arc<dyn TeamRuntime>,
    needing: Vec<(&'static str, NeedsMembers)>,
    down: Vec<&'static str>,
    takes_below: bool,
    offered: Mutex<Vec<Vec<NeedsBelow>>>,
    read: Mutex<Vec<String>>,
}

#[async_trait::async_trait]
impl PartialRuntime for Spy {
    fn offer_needs_below(&self, team: &HostedTeam, below: Vec<NeedsBelow>) {
        if team.team.as_str() == "app" {
            self.offered.lock().unwrap().push(below);
        }
    }

    async fn takes_needs_below(&self, _team: &HostedTeam) -> bool {
        self.takes_below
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
        view.needs_members = self
            .needing
            .iter()
            .find(|(name, _)| *name == team.team.as_str())
            .map(|(_, needs)| needs.clone());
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

/// Alice's org in units: `app` has the teams `web` (needs members), `calm` (says nothing), `down` (cannot be read) and `lab`
/// (on bob's node, read as a replica) below it, and `side`, which needs members too, beside it.
async fn org(down: Vec<&'static str>) -> (Running, Arc<Spy>, Running) {
    org_taking(down, true).await
}

async fn org_taking(down: Vec<&'static str>, takes_below: bool) -> (Running, Arc<Spy>, Running) {
    let (inner, memory) = memory_runtime();
    let spy = Arc::new(Spy {
        inner,
        needing: vec![("web", needs(&[26, 40])), ("side", needs(&[50]))],
        down,
        takes_below,
        offered: Mutex::new(vec![]),
        read: Mutex::new(vec![]),
    });
    let alice = alice_on(node("alice", spy.clone()).await, &memory);
    let bob = joined_bob(&alice).await;
    let acme = id("acme");
    units::org_shape(&alice.node, &acme).unwrap();
    for (name, parent) in [
        ("web", "app"),
        ("calm", "app"),
        ("down", "app"),
        ("lab", "app"),
        ("side", "app-sibling"),
    ] {
        if name == "side" {
            units::add(
                &alice.node,
                &acme,
                OrgUnit::new(id("app-sibling"), "Sibling"),
            )
            .unwrap();
        }
        units::add(&alice.node, &acme, unit_in(name, parent)).unwrap();
    }
    agency_core::peer_about::read_origin(&alice.node, &acme, &bob.url())
        .await
        .unwrap();
    for name in ["web", "calm", "down", "side"] {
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
    units::change(&alice.node, &acme, &id("lab"), placed_on(&bob.url())).unwrap();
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

fn replica_of(alice: &Running, team: &str, view_of: &TeamView, waited: &[u32], fetched_at: &str) {
    let mut view = view_of.clone();
    view.team = id(team);
    view.needs_members = Some(needs(waited));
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

fn as_json(below: &[NeedsBelow]) -> Value {
    serde_json::to_value(below).unwrap()
}

#[tokio::test]
async fn the_team_above_is_handed_the_teams_below_that_need_members_and_none_that_are_not_below() {
    let (alice, spy, _bob) = org(vec!["down"]).await;
    let view = app_view(&alice, &spy).await;
    replica_of(&alice, "lab", &view, &[30], "2026-11-22T10:00:00Z");
    read_app(&alice).await;
    let offered = spy.offered.lock().unwrap();
    let below = offered.last().expect("offered before the read");
    assert_eq!(
        as_json(below),
        json!([
            { "team": "lab", "label": "lab", "since": "2026-11-23T08:00:00Z", "count": 1,
              "longestWaitedHours": 30, "asOf": "2026-11-22T10:00:00Z" },
            { "team": "web", "label": "web", "since": "2026-11-23T08:00:00Z", "count": 2,
              "longestWaitedHours": 40, "asOf": "2026-11-24T12:00:00Z" },
        ]),
        "the one on another node as of its replica, the one here as of the node's read; not calm, not down (unreadable), not side (not below)"
    );
    let text = serde_json::to_string(below).unwrap();
    assert!(
        !text.contains("app#9") && !text.contains("high"),
        "no issue is named: {text}"
    );
}

#[tokio::test]
async fn a_team_never_read_or_unreadable_or_silent_is_left_out() {
    let (alice, spy, _bob) = org(vec![]).await;
    read_app(&alice).await;
    let offered = spy.offered.lock().unwrap();
    let teams: Vec<&str> = offered
        .last()
        .unwrap()
        .iter()
        .map(|one| one.team.as_str())
        .collect();
    assert_eq!(
        teams,
        vec!["web"],
        "lab has no replica yet, down answers, calm says nothing"
    );
}

#[tokio::test]
async fn a_runtime_that_takes_none_makes_no_read_of_the_teams_below() {
    let (alice, spy, _bob) = org_taking(vec![], false).await;
    read_app(&alice).await;
    assert!(spy.offered.lock().unwrap().is_empty(), "nothing is offered");
    let read = spy.read.lock().unwrap();
    assert_eq!(
        *read,
        vec!["app".to_owned()],
        "only the team itself is read, none of the teams below"
    );
}
