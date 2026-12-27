//! `move_ticket` of an agent's tools (agency#4632), over loopback: only the agent the root delegated the team's unit to,
//! or a unit above it, moves a ticket of the team's board, and only one the runtime gives a `moveWith`. Every refusal
//! comes before the runtime is asked to move anything.
mod common;

use agency_core::unit_delegations;
use agency_proto::agent_unit_keys::AgentDelegation;
use agency_proto::AccountKey;
use common::talk::{agent, Memory};
use common::{alice, body, id, post, put_org_in_units, Running, TOKEN};
use reqwest::StatusCode;
use serde_json::{json, Value};

/// alice's org in units, whose unit `dev` (above the team unit `app`) the root delegated to the agent `lead`, with the
/// agents `lead` and `helper` in the team and a board of two tickets: `app#12`, which the runtime can move, and
/// `app#13`, which it cannot.
async fn team() -> (Running, Memory) {
    team_reaching(|delegation| delegation.with_whole_subtree(vec![])).await
}

/// As `team`, with the reach `reaching` gives the delegation of `dev`.
async fn team_reaching(
    reaching: impl FnOnce(AgentDelegation) -> AgentDelegation,
) -> (Running, Memory) {
    let (alice, memory) = alice().await;
    let units = json!([
        { "id": "top", "label": "Acme" },
        { "id": "dev", "label": "Dev", "parent": "top" },
        { "id": "app", "label": "App", "parent": "dev", "team": { "node": alice.url() } },
    ]);
    let agents = json!([
        { "id": "lead", "label": "Lead", "unit": "dev" },
        { "id": "helper", "label": "Helper", "unit": "app" },
    ]);
    put_org_in_units(&alice, units, agents, &[("alice", "top")], "top");
    unit_delegations::set_sequencer_key(&alice.node, &id("acme")).unwrap();
    let key = AccountKey::from_seed([0x71; 32]).public();
    let delegation = reaching(AgentDelegation::new(id("dev"), id("lead"), key));
    unit_delegations::set_agent_delegation(&alice.node, &id("acme"), delegation).unwrap();
    let tickets = json!({
        "org": "acme", "team": "app", "generatedAt": "2026-12-19T00:00:00Z",
        "epics": [],
        "withoutEpic": [
            { "ref": "app#12", "title": "Ship", "status": "next", "moveWith": "app#12", "pullRequests": [] },
            { "ref": "app#13", "title": "Fix", "status": "next", "pullRequests": [] },
        ],
    });
    {
        let mut state = memory.lock().unwrap();
        state.people = vec![agent("lead"), agent("helper")];
        state.tickets = Some(Ok(serde_json::from_value(tickets).unwrap()));
    }
    (alice, memory)
}

async fn move_ticket(alice: &Running, name: &str, moved: Value) -> (StatusCode, Value) {
    let path = format!("/api/orgs/acme/teams/app/agents/{name}/move-ticket");
    body(
        post(alice, &path, &moved)
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await
}

fn moved(memory: &Memory) -> Vec<(String, String, String)> {
    memory
        .lock()
        .unwrap()
        .moved
        .iter()
        .map(|(target, status, from)| {
            let status = serde_json::to_value(status).unwrap();
            (
                target.clone(),
                status.as_str().unwrap().to_owned(),
                from.clone(),
            )
        })
        .collect()
}

#[tokio::test]
async fn the_agent_delegated_a_unit_above_the_team_moves_a_ticket_through_its_move_target() {
    let (alice, memory) = team().await;
    let (status, said) = move_ticket(
        &alice,
        "lead",
        json!({ "ticket": "app#12", "status": "inProgress" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(
        moved(&memory),
        [("app#12".into(), "inProgress".into(), "lead".into())]
    );
}

#[tokio::test]
async fn an_agent_the_root_delegated_nothing_to_moves_nothing() {
    let (alice, memory) = team().await;
    let (status, said) = move_ticket(
        &alice,
        "helper",
        json!({ "ticket": "app#12", "status": "done" }),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{said}");
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .contains("delegated neither"),
        "{said}"
    );
    assert!(moved(&memory).is_empty());
}

#[tokio::test]
async fn a_ticket_the_runtime_cannot_move_or_does_not_have_is_refused_before_it_is_asked() {
    let (alice, memory) = team().await;
    let (status, said) = move_ticket(
        &alice,
        "lead",
        json!({ "ticket": "app#13", "status": "done" }),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    let (status, said) = move_ticket(
        &alice,
        "lead",
        json!({ "ticket": "app#99", "status": "done" }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{said}");
    let (status, said) = move_ticket(
        &alice,
        "lead",
        json!({ "ticket": "app#12", "status": "closed" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(moved(&memory).is_empty());
}

#[tokio::test]
async fn a_runtime_without_tickets_moves_none() {
    let (alice, memory) = team().await;
    memory.lock().unwrap().tickets = None;
    let (status, said) = move_ticket(
        &alice,
        "lead",
        json!({ "ticket": "app#12", "status": "done" }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{said}");
    assert!(moved(&memory).is_empty());
}

#[tokio::test]
async fn a_delegation_whose_named_reach_leaves_the_team_out_moves_none_of_its_tickets() {
    let (alice, memory) =
        team_reaching(|delegation| delegation.with_reach(vec![], vec![id("lead")], vec![])).await;
    let (status, said) = move_ticket(
        &alice,
        "lead",
        json!({ "ticket": "app#12", "status": "done" }),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{said}");
    assert!(moved(&memory).is_empty());
    let (alice, memory) = team_reaching(|delegation| {
        delegation.with_reach(vec![id("app")], vec![id("lead")], vec![])
    })
    .await;
    let (status, said) = move_ticket(
        &alice,
        "lead",
        json!({ "ticket": "app#12", "status": "done" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(moved(&memory).len(), 1);
}
