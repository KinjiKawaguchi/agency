//! The node's proof on a call that changes a team's work (agency#5114): `prioritize`, `moveTicket`, `createTicket`,
//! `setStatus` and `assign` carry `proof: { at, id, sig }` when the runtime lists `nodeProof` in `describe`'s `features` and the node has a key
//! to make it with, and no other call, and no other runtime's call, carries one.
mod common;

use agency_adapters::memory::{CountingRandom, ManualClock};
use agency_adapters::runtime::{CommandRuntime, NodeProver};
use agency_core::ports::TeamRuntime;
use agency_proto::create_ticket::NewTicket;
use agency_proto::figures::KpiFigure;
use agency_proto::org::{Root, SignedOrg};
use agency_proto::prioritize::PriorityChoice;
use agency_proto::runtime_proof::{is_proof_id, is_proof_time, is_proved_by};
use agency_proto::ticket_change::{AssigneeChange, Seen, StatusChange, TaskChange};
use agency_proto::view::WorkStatus;
use agency_proto::{AccountKey, EnvelopeId, Kind, OrgDefinition, PublicKey, Signed};
use common::*;
use serde_json::Value;
use std::sync::Arc;

const NOW: &str = "2026-12-19T18:00:00.987Z";

fn key() -> AccountKey {
    AccountKey::from_seed([5; 32])
}

fn public() -> PublicKey {
    key().public()
}

fn proving() -> CommandRuntime {
    CommandRuntime::default().proving(NodeProver::new(
        key(),
        Arc::new(ManualClock::at(NOW)),
        Arc::new(CountingRandom::default()),
    ))
}

fn runtime_listing(features: &str) -> Fake {
    let fake = Fake::new();
    fake.answer(
        "describe",
        &format!(
            r#"{{"result":{{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide","tickets","prioritize","moveTicket","createTicket","setStatus","assign"],"label":"App","features":{features}}}}}"#
        ),
        0,
    );
    fake.answer("tickets", &format!(r#"{{"result":{TICKETS}}}"#), 0);
    fake.answer("view", &format!(r#"{{"result":{SAMPLE}}}"#), 0);
    fake.answer("prioritize", r#"{"result":{}}"#, 0);
    fake.answer("moveTicket", r#"{"result":{}}"#, 0);
    fake.answer("createTicket", r#"{"result":{"ref":"app#31"}}"#, 0);
    fake.answer("setStatus", r#"{"result":{}}"#, 0);
    fake.answer("assign", r#"{"result":{}}"#, 0);
    fake
}

async fn change_tasks(runtime: &CommandRuntime, fake: &Fake) {
    let seen = Seen {
        status: WorkStatus::Next,
        assignee: None,
    };
    let status = TaskChange::Status(StatusChange {
        id: EnvelopeId::from_bytes([8; 16]),
        target: "app#12".into(),
        status: WorkStatus::Done,
        seen: seen.clone(),
        by: id("alice"),
        by_participant: None,
    });
    let assignee = TaskChange::Assignee(AssigneeChange {
        id: EnvelopeId::from_bytes([9; 16]),
        target: "app#12".into(),
        assignee: None,
        seen,
        by: id("alice"),
        by_participant: None,
    });
    for change in [status, assignee] {
        runtime
            .change_task(&fake.team("app"), change)
            .await
            .unwrap();
    }
}

fn new_ticket() -> NewTicket {
    NewTicket {
        id: EnvelopeId::from_bytes([7; 16]),
        target: "app#10".into(),
        title: "Fix the sign-in link".into(),
        priority: None,
        by: id("alice"),
        by_participant: Some("owner".into()),
    }
}

async fn prioritize(runtime: &CommandRuntime, fake: &Fake) {
    runtime
        .prioritize(
            &fake.team("app"),
            "app#12",
            PriorityChoice::High,
            &id("alice"),
            Some("owner"),
        )
        .await
        .unwrap();
}

async fn move_ticket(runtime: &CommandRuntime, fake: &Fake) {
    runtime
        .move_ticket(&fake.team("app"), "app#12", "app#14", WorkStatus::Done)
        .await
        .unwrap();
}

async fn create_ticket(runtime: &CommandRuntime, fake: &Fake) {
    runtime
        .create_ticket(&fake.team("app"), new_ticket())
        .await
        .unwrap();
}

fn only_input(fake: &Fake, op: &str) -> Value {
    let mut inputs = fake.inputs(op);
    assert_eq!(inputs.len(), 1, "{op}");
    inputs.remove(0)
}

#[tokio::test]
async fn each_op_that_changes_work_carries_the_proof_a_runtime_asks_for() {
    let fake = runtime_listing(r#"["nodeProof"]"#);
    let runtime = proving();
    prioritize(&runtime, &fake).await;
    move_ticket(&runtime, &fake).await;
    create_ticket(&runtime, &fake).await;
    change_tasks(&runtime, &fake).await;
    for op in [
        "prioritize",
        "moveTicket",
        "createTicket",
        "setStatus",
        "assign",
    ] {
        let call = only_input(&fake, op);
        assert!(is_proved_by(&call, &public()), "{op}: {call}");
        assert_eq!(call["op"], op);
        assert_eq!(call["proof"]["at"], "2026-12-19T18:00:00Z", "{op}");
        assert!(is_proof_time(call["proof"]["at"].as_str().unwrap()));
        assert!(is_proof_id(call["proof"]["id"].as_str().unwrap()));
    }
}

#[tokio::test]
async fn the_proof_names_the_org_and_the_team_of_the_call() {
    let fake = runtime_listing(r#"["nodeProof"]"#);
    prioritize(&proving(), &fake).await;
    let mut call = only_input(&fake, "prioritize");
    assert_eq!(call["org"], "acme");
    assert_eq!(call["team"], "app");
    for (member, other) in [("org", "other"), ("team", "other"), ("target", "app#13")] {
        call[member] = Value::from(other);
        assert!(!is_proved_by(&call, &public()), "{member}");
    }
}

#[tokio::test]
async fn no_other_key_makes_a_proof_the_check_takes() {
    let fake = runtime_listing(r#"["nodeProof"]"#);
    prioritize(&proving(), &fake).await;
    let call = only_input(&fake, "prioritize");
    assert!(!is_proved_by(
        &call,
        &AccountKey::from_seed([6; 32]).public()
    ));
}

#[tokio::test]
async fn each_call_has_an_id_of_its_own() {
    let fake = runtime_listing(r#"["nodeProof"]"#);
    let runtime = proving();
    prioritize(&runtime, &fake).await;
    prioritize(&runtime, &fake).await;
    let ids: Vec<String> = fake
        .inputs("prioritize")
        .iter()
        .map(|call| call["proof"]["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
}

#[tokio::test]
async fn a_runtime_that_does_not_list_nodeproof_is_sent_no_proof() {
    for features in ["[]", r#"["writeId"]"#, r#"["nodeproof"]"#] {
        let fake = runtime_listing(features);
        let runtime = proving();
        prioritize(&runtime, &fake).await;
        move_ticket(&runtime, &fake).await;
        create_ticket(&runtime, &fake).await;
        change_tasks(&runtime, &fake).await;
        for op in [
            "prioritize",
            "moveTicket",
            "createTicket",
            "setStatus",
            "assign",
        ] {
            assert!(
                only_input(&fake, op).get("proof").is_none(),
                "{features} {op}"
            );
        }
    }
}

#[tokio::test]
async fn a_node_with_no_key_to_prove_with_sends_no_proof() {
    let fake = runtime_listing(r#"["nodeProof"]"#);
    prioritize(&CommandRuntime::default(), &fake).await;
    assert!(only_input(&fake, "prioritize").get("proof").is_none());
}

#[tokio::test]
async fn a_read_and_a_describe_carry_no_proof_whatever_the_runtime_lists() {
    let fake = runtime_listing(r#"["nodeProof"]"#);
    let runtime = proving();
    prioritize(&runtime, &fake).await;
    for op in ["describe", "tickets"] {
        for call in fake.inputs(op) {
            assert!(call.get("proof").is_none(), "{op}");
        }
    }
}

fn offer_figures(runtime: &CommandRuntime, fake: &Fake) {
    runtime.offer_figures(
        &fake.team("app"),
        "2026-12-19T12:00:00Z".into(),
        vec![
            KpiFigure::withheld(id("revenue")),
            KpiFigure::unmeasured(id("latency")),
        ],
    );
}

#[tokio::test]
async fn a_view_that_carries_figures_carries_the_proof_a_runtime_asks_for() {
    let fake = runtime_listing(r#"["nodeProof","figures"]"#);
    let runtime = proving();
    offer_figures(&runtime, &fake);
    runtime.view(&fake.team("app")).await.unwrap();
    let call = only_input(&fake, "view");
    assert_eq!(call["asOf"], "2026-12-19T12:00:00Z");
    assert!(call["figures"].is_array());
    assert!(is_proved_by(&call, &public()), "{call}");
    assert_eq!(call["proof"]["at"], "2026-12-19T18:00:00Z");
}

#[tokio::test]
async fn the_proof_of_a_view_names_its_figures_and_its_time() {
    let fake = runtime_listing(r#"["nodeProof","figures"]"#);
    let runtime = proving();
    offer_figures(&runtime, &fake);
    runtime.view(&fake.team("app")).await.unwrap();
    let call = only_input(&fake, "view");
    for (member, other) in [
        ("figures", serde_json::json!([{ "kpi": "revenue" }])),
        ("asOf", Value::from("2026-12-19T12:00:01Z")),
        ("team", Value::from("other")),
    ] {
        let mut changed = call.clone();
        changed[member] = other;
        assert!(!is_proved_by(&changed, &public()), "{member}");
    }
}

#[tokio::test]
async fn a_view_with_nothing_of_the_nodes_word_carries_the_proof_too() {
    let fake = runtime_listing(r#"["nodeProof","figures","needsMembersBelow","ticketsElsewhere"]"#);
    let runtime = proving();
    // Lists that have emptied: the call leaves them out, and its proof is what lets the runtime take that as the node's word.
    runtime.offer_needs_below(&fake.team("app"), vec![]);
    runtime.offer_tickets_elsewhere(&fake.team("app"), Default::default());
    runtime.view(&fake.team("app")).await.unwrap();
    let call = only_input(&fake, "view");
    for member in ["figures", "needsMembersBelow", "ticketsElsewhere"] {
        assert!(call.get(member).is_none(), "{member}: {call}");
    }
    assert!(is_proved_by(&call, &public()), "{call}");
    let mut changed = call.clone();
    changed["team"] = Value::from("other");
    assert!(!is_proved_by(&changed, &public()), "the team");
}

#[tokio::test]
async fn a_view_to_a_runtime_that_does_not_ask_carries_no_proof() {
    for features in [r#"["figures"]"#, r#"["figures","nodeproof"]"#] {
        let fake = runtime_listing(features);
        let runtime = proving();
        offer_figures(&runtime, &fake);
        runtime.view(&fake.team("app")).await.unwrap();
        let call = only_input(&fake, "view");
        assert!(call["figures"].is_array(), "{features}");
        assert!(call.get("proof").is_none(), "{features}");
    }
}

#[tokio::test]
async fn a_node_with_no_key_to_prove_with_sends_the_figures_without_a_proof() {
    let fake = runtime_listing(r#"["nodeProof","figures"]"#);
    let runtime = CommandRuntime::default();
    offer_figures(&runtime, &fake);
    runtime.view(&fake.team("app")).await.unwrap();
    let call = only_input(&fake, "view");
    assert!(call["figures"].is_array());
    assert!(call.get("proof").is_none());
}

/// A definition whose `version` is beyond the largest whole number every reader holds exactly (2^53 - 1), so that the
/// view that carries it has no canonical text to prove.
fn definition_beyond_exact_numbers() -> Arc<SignedOrg> {
    let root = AccountKey::from_seed([7u8; 32]);
    let mut body = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), root.public()),
        "2026-11-24T12:00:00Z".into(),
    );
    body.version = 9_007_199_254_740_992;
    Arc::new(Signed::sign(Kind::Org, body, id("alice"), &root).unwrap())
}

#[tokio::test]
async fn a_view_that_cannot_be_proved_goes_without_figures_and_without_proof_and_still_answers() {
    let fake = runtime_listing(r#"["nodeProof","figures"]"#);
    let runtime = proving();
    runtime.offer_definition(definition_beyond_exact_numbers());
    offer_figures(&runtime, &fake);
    runtime.view(&fake.team("app")).await.unwrap();
    let call = only_input(&fake, "view");
    for member in ["figures", "asOf", "proof"] {
        assert!(call.get(member).is_none(), "{member}: {call}");
    }
    assert_eq!(call["definition"]["body"]["org"], "acme");
}

fn offer_needs_below(runtime: &CommandRuntime, fake: &Fake) {
    let below: Vec<agency_proto::needs::NeedsBelow> = serde_json::from_value(serde_json::json!([{
        "team": "web", "label": "Web", "since": "2026-12-19T08:00:00Z",
        "count": 2, "longestWaitedHours": 30, "asOf": "2026-12-20T09:00:00Z"
    }]))
    .unwrap();
    runtime.offer_needs_below(&fake.team("app"), below);
}

#[tokio::test]
async fn a_view_that_carries_the_teams_below_that_need_members_carries_the_proof_and_it_names_them()
{
    let fake = runtime_listing(r#"["nodeProof","needsMembersBelow"]"#);
    let runtime = proving();
    offer_needs_below(&runtime, &fake);
    runtime.view(&fake.team("app")).await.unwrap();
    let call = only_input(&fake, "view");
    assert_eq!(call["needsMembersBelow"][0]["team"], "web");
    assert!(is_proved_by(&call, &public()), "{call}");
    let mut changed = call.clone();
    changed["needsMembersBelow"][0]["count"] = Value::from(9);
    assert!(!is_proved_by(&changed, &public()), "the count");
}

#[tokio::test]
async fn a_view_that_cannot_be_proved_goes_without_the_teams_below_and_still_answers() {
    let fake = runtime_listing(r#"["nodeProof","needsMembersBelow"]"#);
    let runtime = proving();
    runtime.offer_definition(definition_beyond_exact_numbers());
    offer_needs_below(&runtime, &fake);
    runtime.view(&fake.team("app")).await.unwrap();
    let call = only_input(&fake, "view");
    for member in ["needsMembersBelow", "proof"] {
        assert!(call.get(member).is_none(), "{member}: {call}");
    }
}

fn offer_tickets_elsewhere(runtime: &CommandRuntime, fake: &Fake) {
    let tickets = serde_json::from_value(serde_json::json!([
        { "team": "web", "ticket": "app#7", "asOf": "2026-12-22T09:00:00Z" }
    ]))
    .unwrap();
    let elsewhere = agency_proto::elsewhere::HandedElsewhere {
        tickets,
        left_out: 0,
    };
    runtime.offer_tickets_elsewhere(&fake.team("app"), elsewhere);
}

#[tokio::test]
async fn a_view_that_carries_the_tickets_worked_on_elsewhere_carries_the_proof_and_it_names_them() {
    let fake = runtime_listing(r#"["nodeProof","ticketsElsewhere"]"#);
    let runtime = proving();
    offer_tickets_elsewhere(&runtime, &fake);
    runtime.view(&fake.team("app")).await.unwrap();
    let call = only_input(&fake, "view");
    assert_eq!(call["ticketsElsewhere"][0]["ticket"], "app#7");
    assert!(is_proved_by(&call, &public()), "{call}");
    let mut changed = call.clone();
    changed["ticketsElsewhere"][0]["ticket"] = Value::from("app#8");
    assert!(!is_proved_by(&changed, &public()), "the ticket");
}

#[tokio::test]
async fn a_view_that_cannot_be_proved_goes_without_the_tickets_worked_on_elsewhere_and_still_answers(
) {
    let fake = runtime_listing(r#"["nodeProof","ticketsElsewhere"]"#);
    let runtime = proving();
    runtime.offer_definition(definition_beyond_exact_numbers());
    offer_tickets_elsewhere(&runtime, &fake);
    runtime.view(&fake.team("app")).await.unwrap();
    let call = only_input(&fake, "view");
    for member in ["ticketsElsewhere", "proof"] {
        assert!(call.get(member).is_none(), "{member}: {call}");
    }
}
