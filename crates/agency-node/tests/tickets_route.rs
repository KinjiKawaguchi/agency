//! `GET /api/orgs/<org>/tickets`: the owner reads the tickets of every team of the org that runs on the node, as
//! its runtime gave them; a team that has none here is named with the reason, and no one but the owner reads it.
mod common;

use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::orgs;
use agency_core::tickets::{NODE_SILENT, NOT_ANSWERED, NOT_REPORTED};
use agency_proto::org::TeamPlace;
use agency_proto::runtime::RuntimeError;
use agency_proto::tickets::{OrgTickets, Tickets};
use common::access::behind_access_with_runtime;
use common::guests::{call, with_guest_and_runtime, Runtime, CAROL};
use common::{id, Running};
use reqwest::Method;
use serde_json::{json, Value};

const OWNER: &str = "alice@example.com";
const ROUTE: &str = "/api/orgs/acme/tickets";
const SAMPLE: &str = include_str!("../../../testdata/tickets.sample.json");

fn sample() -> Tickets {
    serde_json::from_str(SAMPLE).unwrap()
}

async fn read(alice: &Running, email: &str) -> (u16, Value) {
    call(alice, Method::GET, ROUTE, email, None).await
}

fn answer_with(memory: &Runtime, answer: Option<Result<Tickets, RuntimeError>>) {
    memory.lock().unwrap().tickets = answer;
}

fn unavailable(answer: &Value) -> Vec<(String, String)> {
    let teams = answer["unavailable"].as_array().unwrap();
    teams
        .iter()
        .map(|team| {
            let text = |key: &str| team[key].as_str().unwrap().to_owned();
            (text("team"), text("reason"))
        })
        .collect()
}

#[tokio::test]
async fn the_owner_reads_the_teams_on_the_node_and_is_told_which_teams_node_did_not_answer() {
    let (alice, memory) = behind_access_with_runtime(None).await;
    answer_with(&memory, Some(Ok(sample())));
    let here = TeamPlace::new(id("app"), "app", alice.url());
    orgs::add_team(&alice.node, &id("acme"), here).unwrap();
    let runtime = RuntimeCommand::of(vec!["/nonexistent".into()]);
    let hosted = HostedTeam::new(id("acme"), id("app"), id("alice"), runtime);
    alice
        .node
        .update_config(|config| config.teams.push(hosted))
        .unwrap();
    let elsewhere = TeamPlace::new(id("site"), "site", "https://bob.example");
    orgs::add_team(&alice.node, &id("acme"), elsewhere).unwrap();

    let (status, answer) = read(&alice, OWNER).await;

    assert_eq!(status, 200, "{answer}");
    let tickets: OrgTickets = serde_json::from_value(answer.clone()).unwrap();
    assert_eq!(tickets.org, id("acme"));
    assert_eq!(
        tickets.teams,
        vec![sample()],
        "the runtime's answer as it gave it"
    );
    assert_eq!(
        unavailable(&answer),
        [("site".to_owned(), NODE_SILENT.to_owned())]
    );
    assert_eq!(answer["unavailable"][0]["code"], "couldNotReach");
}

#[tokio::test]
async fn a_runtime_that_does_not_report_tickets_or_fails_is_named_without_its_own_words() {
    let (alice, _, memory) = with_guest_and_runtime().await;

    answer_with(&memory, None);
    let (status, answer) = read(&alice, OWNER).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["teams"], json!([]));
    assert_eq!(
        unavailable(&answer),
        [("app".to_owned(), NOT_REPORTED.to_owned())]
    );
    assert!(
        answer["unavailable"][0].get("code").is_none(),
        "a team's own runtime is not another node: no code, {answer}"
    );

    let failure = RuntimeError {
        status: 503,
        message: "cannot start /opt/acme/bin/harness".into(),
    };
    answer_with(&memory, Some(Err(failure)));
    let (status, answer) = read(&alice, OWNER).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(
        unavailable(&answer),
        [("app".to_owned(), NOT_ANSWERED.to_owned())]
    );
    assert!(
        !answer.to_string().contains("/opt/acme"),
        "no path of the machine: {answer}"
    );
}

#[tokio::test]
async fn a_guest_and_another_sign_in_are_refused_and_told_nothing_of_the_tickets() {
    let (alice, _, memory) = with_guest_and_runtime().await;
    answer_with(&memory, Some(Ok(sample())));
    for email in [CAROL, "dave@example.com"] {
        let (status, answer) = read(&alice, email).await;
        assert_eq!(status, 403, "{email}: {answer}");
        assert!(!answer.to_string().contains("passkey"), "{email}: {answer}");
        for said in SAID {
            assert!(!answer.to_string().contains(said), "{email}: {answer}");
        }
    }
    let (_, answer) = read(&alice, OWNER).await;
    for said in SAID {
        assert!(answer.to_string().contains(said), "the owner: {answer}");
    }
}

/// What the sample says in each field that tells how the tickets are gathered, and in `blocked`.
const SAID: [&str; 7] = [
    "Version 1.0",
    "Iteration 12",
    "github",
    r#""parent":"app#13""#,
    "waitingOnPrevious",
    r#""milestone":"acme/app/2""#,
    r#""iteration":"acme/3/it-13""#,
];

#[tokio::test]
async fn an_org_this_node_does_not_have_is_not_found() {
    let (alice, _, _) = with_guest_and_runtime().await;
    let (status, _) = call(&alice, Method::GET, "/api/orgs/other/tickets", OWNER, None).await;
    assert_eq!(status, 404);
}
