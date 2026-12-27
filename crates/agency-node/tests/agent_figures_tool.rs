//! `set_budgets_and_targets` of `agency mcp` (agency#4632), on the node the agent runs from: the budgets and targets the
//! agent states for the units below its delegated unit are signed with the delegation's key and sent to the root's node,
//! which marks them while the subtree's budgets stay within the delegation's ceiling and refuses a raise past it.
mod common;

use agency_core::kpis;
use agency_node::mcp::{Agent, HeldUnit, LoopbackNode, OpenNode, Server};
use agency_proto::outcome::{GoodWhen, Kpi, KpiKind, KpiUnit};
use common::agent_unit::{acme, agent_key, current, delegated_with_ceiling, take_from};
use common::{id, Running};
use serde_json::{json, Value};
use std::sync::Arc;

fn on(running: &Running) -> OpenNode {
    let node = running.node.clone();
    Box::new(move || Ok(node.clone()))
}

fn server(bob: &Running) -> Server<LoopbackNode> {
    let agent = Agent {
        org: acme(),
        team: id("dev"),
        name: "scout".into(),
    };
    let held = HeldUnit::new(on(bob), &agent, id("dev"), agent_key()).unwrap();
    let node = LoopbackNode::new(format!("http://127.0.0.1:{}", bob.port)).unwrap();
    Server::new(agent, node).holding_unit(Arc::new(held))
}

async fn call(server: &Server<LoopbackNode>, tool: &str, arguments: Value) -> (String, bool) {
    let call = json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": tool, "arguments": arguments }
    });
    let answer = server.handle(call).await.unwrap()["result"].clone();
    let text = answer["content"][0]["text"].as_str().unwrap().to_owned();
    (text, answer["isError"].as_bool().unwrap())
}

async fn figures(server: &Server<LoopbackNode>, arguments: Value) -> (String, bool) {
    call(server, "set_budgets_and_targets", arguments).await
}

fn activation() -> Kpi {
    Kpi {
        id: id("activation"),
        label: "Activation".into(),
        kind: KpiKind::Product,
        unit: KpiUnit::Percent,
        good_when: GoodWhen::Higher,
        shown_to_teams: false,
    }
}

/// The org delegated with a ceiling of `ceiling` dollars, a KPI the root states, and the unit `web` the agent added
/// below `dev`.
async fn with_web(ceiling: u32) -> (Running, Running, Server<LoopbackNode>) {
    let (alice, bob) = delegated_with_ceiling(ceiling).await;
    kpis::add(&alice.node, &acme(), activation()).unwrap();
    take_from(&alice, &bob).await;
    let server = server(&bob);
    let web = json!({ "units": [{ "id": "web", "label": "Web", "parent": "dev" }] });
    let (said, is_error) = call(&server, "change_org", web).await;
    assert!(!is_error, "{said}");
    (alice, bob, server)
}

#[tokio::test]
async fn budgets_and_targets_within_the_ceiling_are_marked_by_the_roots_node() {
    let (alice, bob, server) = with_web(500).await;
    let stated = json!({
        "budgets": [{ "unit": "web", "weeklyBudgetUsd": 300 }],
        "targets": [{ "unit": "web", "kpi": "activation", "value": "41.5", "by": "2027-03-31" }],
        "note": "alice asked"
    });
    let (said, is_error) = figures(&server, stated).await;
    assert!(!is_error, "{said}");
    let marked = current(&alice);
    assert!(
        said.contains(&format!("version {}", marked.body.version)),
        "{said}"
    );
    assert_eq!(marked.unit, Some(id("dev")));
    assert_eq!(marked.note.as_deref(), Some("alice asked"));
    let web = marked.body.units().find(|one| one.id == id("web")).unwrap();
    assert_eq!(web.weekly_budget_usd, Some(300));
    let target = &marked.body.targets_of(&id("web"))[0];
    assert_eq!(
        (target.value.as_str(), target.by.as_str()),
        ("41.5", "2027-03-31")
    );
    assert_eq!(current(&bob), marked, "kept on the agent's node");

    let taken = json!({
        "budgets": [{ "unit": "web", "weeklyBudgetUsd": null }],
        "clearTargets": [{ "unit": "web", "kpi": "activation" }]
    });
    let (said, is_error) = figures(&server, taken).await;
    assert!(!is_error, "{said}");
    let cleared = current(&alice);
    let web = cleared
        .body
        .units()
        .find(|one| one.id == id("web"))
        .unwrap();
    assert_eq!(web.weekly_budget_usd, None);
    assert!(cleared.body.targets_of(&id("web")).is_empty());
}

#[tokio::test]
async fn a_raise_past_the_ceiling_is_refused_and_nothing_is_signed() {
    let (alice, _bob, server) = with_web(500).await;
    let before = current(&alice);
    let (said, is_error) = figures(
        &server,
        json!({ "budgets": [{ "unit": "web", "weeklyBudgetUsd": 600 }] }),
    )
    .await;
    assert!(is_error, "{said}");
    assert!(
        said.starts_with("Refused") && said.contains("ceiling"),
        "{said}"
    );
    assert_eq!(current(&alice), before);
}

#[tokio::test]
async fn the_delegated_units_own_budget_and_targets_are_the_owners() {
    let (alice, _bob, server) = with_web(500).await;
    let before = current(&alice);
    let own_budget = json!({ "budgets": [{ "unit": "dev", "weeklyBudgetUsd": 100 }] });
    let (said, is_error) = figures(&server, own_budget).await;
    assert!(is_error, "{said}");
    let own_target = json!({
        "targets": [{ "unit": "dev", "kpi": "activation", "value": "10", "by": "2027-03-31" }]
    });
    let (said, is_error) = figures(&server, own_target).await;
    assert!(is_error, "{said}");
    assert_eq!(current(&alice), before);
}

#[tokio::test]
async fn a_figure_the_org_cannot_take_refuses_them_all_before_anything_is_signed() {
    let (alice, _bob, server) = with_web(500).await;
    let before = current(&alice);
    let unlisted = json!({
        "budgets": [{ "unit": "web", "weeklyBudgetUsd": 100 }],
        "targets": [{ "unit": "web", "kpi": "revenue", "value": "1", "by": "2027-03-31" }]
    });
    let (said, is_error) = figures(&server, unlisted).await;
    assert!(is_error && said.contains("no KPI revenue"), "{said}");
    let twice = json!({
        "budgets": [{ "unit": "web", "weeklyBudgetUsd": 100 }, { "unit": "web", "weeklyBudgetUsd": 200 }]
    });
    let (said, is_error) = figures(&server, twice).await;
    assert!(is_error && said.contains("named twice"), "{said}");
    assert_eq!(current(&alice), before);
}
