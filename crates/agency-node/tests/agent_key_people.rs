//! Calls with an agent key for a name the team's `people` map (agency#4215; docs/protocol.md, "Agent keys"): the owner
//! writes to an agent through `people`, and the agent still uses its own tools with a key, since the key acts as an agent
//! of the org. It never acts as a member, or as a name mapped to an id the org no longer has.
mod common;

use agency_adapters::files::DataDir;
use agency_core::agent_keys::{self, NewGrant};
use agency_core::agent_tools::{self, By};
use agency_proto::clock::Duration;
use agency_proto::org_units::Agent;
use common::agent_keys::{call, grant_in, key};
use common::talk::{agent, Memory};
use common::{alice, id, Running};
use reqwest::StatusCode;
use serde_json::Value;

const PLANNER: &str = "/fed/v1/teams/acme/app/agents/planner/requests";

/// alice's node, whose team acme/app has the participants `planner` (mapped to the org's agent `planner-agent`),
/// `reviewer` (mapped to the member bob), `ghost` (mapped to an id the org lacks) and `solo` (not mapped).
async fn team() -> (Running, Memory) {
    let (alice, memory) = alice().await;
    memory.lock().unwrap().people = ["planner", "reviewer", "ghost", "solo"].map(agent).into();
    let mut signed = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let mut agents = signed.body.agents().to_vec();
    agents.push(Agent::new(id("planner-agent"), "Planner", None));
    signed.body = signed.body.with_agents(agents);
    alice.replace_kept_version(&signed);
    alice
        .node
        .update_config(|config| {
            let people = &mut config.teams[0].people;
            people.insert("planner".into(), id("planner-agent"));
            people.insert("reviewer".into(), id("bob"));
            people.insert("ghost".into(), id("ghost-agent"));
        })
        .unwrap();
    (alice, memory)
}

fn grant_refused(alice: &Running, seed: u8, name: &str) -> String {
    let new = NewGrant {
        org: id("acme"),
        team: id("app"),
        participant: name.into(),
        public_key: key(seed).public(),
        days: 30,
        callers: Vec::new(),
    };
    agent_keys::add_grant(&DataDir::new(alice.data_dir()), new, alice.node.now())
        .unwrap_err()
        .message
}

#[tokio::test]
async fn a_key_acts_as_the_agent_the_people_map_names_and_never_as_a_member_or_an_id_the_org_lacks()
{
    let (alice, _) = team().await;
    for (seed, name) in [(2, "reviewer"), (3, "ghost")] {
        let said = grant_refused(&alice, seed, name);
        assert!(
            said.contains("a key never acts as a member"),
            "{name}: {said}"
        );
    }
    grant_in(&alice, "app", 1, "planner");
    grant_in(&alice, "app", 4, "solo");
    let (status, said) = call(&alice, 1, "GET", PLANNER, &Value::Null).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "an agent of the org the owner writes to: {said}"
    );
    let (status, _) = call(
        &alice,
        4,
        "GET",
        "/fed/v1/teams/acme/app/agents/solo/requests",
        &Value::Null,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "a name the map does not name, as before"
    );
}

#[tokio::test]
async fn a_key_for_a_name_that_becomes_a_member_or_loses_its_id_calls_no_more() {
    let (alice, _) = team().await;
    grant_in(&alice, "app", 1, "planner");
    let (status, _) = call(&alice, 1, "GET", PLANNER, &Value::Null).await;
    assert_eq!(status, StatusCode::OK);

    alice
        .node
        .update_config(|config| {
            config.teams[0].people.insert("planner".into(), id("bob"));
        })
        .unwrap();
    let (status, _) = call(&alice, 1, "GET", PLANNER, &Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "now mapped to a member");

    alice
        .node
        .update_config(|config| {
            config.teams[0]
                .people
                .insert("planner".into(), id("planner-gone"));
        })
        .unwrap();
    let (status, _) = call(&alice, 1, "GET", PLANNER, &Value::Null).await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "now mapped to an id the org lacks"
    );
}

#[tokio::test]
async fn a_key_calls_only_as_the_name_of_its_grant_among_the_agents_the_people_map_names() {
    let (alice, _) = team().await;
    alice
        .node
        .update_config(|config| {
            config.teams[0]
                .people
                .insert("solo".into(), id("planner-agent"));
        })
        .unwrap();
    grant_in(&alice, "app", 1, "planner");
    alice.clock.advance(Duration::seconds(1));
    let (status, _) = call(
        &alice,
        1,
        "GET",
        "/fed/v1/teams/acme/app/agents/solo/requests",
        &Value::Null,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "another name of the same agent is another name"
    );
}

#[tokio::test]
async fn the_owners_machine_calls_as_any_name_the_people_map_names_since_only_a_key_is_held_to_agents(
) {
    let (alice, _) = team().await;
    for name in ["reviewer", "ghost", "planner", "solo"] {
        let read = agent_tools::inbox(
            &alice.node,
            &id("acme"),
            &id("app"),
            name,
            &By::OwnersMachine,
        )
        .await;
        assert!(read.is_ok(), "{name}: {read:?}");
    }
}
