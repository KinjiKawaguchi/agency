//! A team whose node no longer serves it (agency#4000): its replica keeps the last view, and no request of that view is
//! offered as the reader's to answer, since the team's node refuses every answer for it. Serving it again offers them again.
mod common;

use agency_adapters::memory::MemoryRuntimeState;
use agency_core::push::notify_waiting;
use agency_core::views::{refresh, refresh_now};
use agency_proto::view::{PersonKind, PersonRole, PersonState, PersonStatus, WaitingOn};
use agency_proto::AccountKey;
use common::{
    alice, body, device, for_bob, get, joined_bob, post, signed_answer, Running, ENVELOPES, TOKEN,
};
use reqwest::{Client, StatusCode};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

const VIEW: &str = "/api/orgs/acme/teams/app/view";

/// bob's node, which reads alice's team `app`, with `r-1` addressed to him there. alice's node can be made to stop
/// serving the team and to serve it again, through the teams it was configured with.
struct Reading {
    alice: Running,
    bob: Running,
    memory: Arc<Mutex<MemoryRuntimeState>>,
    teams: Vec<agency_core::config::HostedTeam>,
}

async fn bob_reading_his_request() -> Reading {
    let (alice, memory) = alice().await;
    for_bob(&alice, &memory, "r-1");
    // An agent that can only continue once `reviewer`, bob's name in the team, acts.
    memory.lock().unwrap().people.push(PersonStatus {
        id: "backend".into(),
        label: "Backend".into(),
        kind: PersonKind::Agent,
        role: PersonRole::Member,
        state: PersonState::Working,
        since: None,
        waiting_on: Some(WaitingOn::Person {
            person: "reviewer".into(),
        }),
        status: String::new(),
        holding: vec![],
        talk_with: None,
    });
    let teams = alice.node.config().teams;
    let bob = joined_bob(&alice).await;
    refresh(&bob.node).await.unwrap();
    Reading {
        alice,
        bob,
        memory,
        teams,
    }
}

impl Reading {
    async fn snapshot(&self) -> Value {
        let (status, snapshot) = body(get(&self.bob, VIEW).send().await.unwrap()).await;
        assert_eq!(status, StatusCode::OK, "{snapshot}");
        snapshot
    }

    async fn stop_serving(&self) {
        self.alice
            .node
            .update_config(|config| config.teams.clear())
            .unwrap();
        refresh(&self.bob.node).await.unwrap();
    }

    fn configure_the_team_again(&self) {
        let teams = self.teams.clone();
        self.alice
            .node
            .update_config(|config| config.teams = teams)
            .unwrap();
    }

    async fn serve_again(&self) {
        self.configure_the_team_again();
        // The failed read made the next one wait; reading now is what the node does once the wait is over.
        refresh_now(&self.bob.node).await.unwrap();
    }
}

fn answer_of(bob: &Running, key: &AccountKey) -> Value {
    json!({ "envelope": signed_answer(bob, key, "r-1", "a") })
}

#[tokio::test]
async fn a_served_team_offers_the_request_addressed_to_the_reader() {
    let reading = bob_reading_his_request().await;
    let snapshot = reading.snapshot().await;
    assert_eq!(snapshot["mine"], json!(["r-1"]));
    assert_eq!(snapshot["waitingOnViewer"], json!(["backend"]));
    assert_eq!(snapshot["source"]["kind"], "replica");
    assert!(snapshot["source"].get("errorCode").is_none(), "{snapshot}");
}

#[tokio::test]
async fn a_replica_that_turned_not_served_lists_nothing_answerable_and_keeps_its_view_and_says_why()
{
    let reading = bob_reading_his_request().await;
    reading.stop_serving().await;
    let snapshot = reading.snapshot().await;
    assert_eq!(
        snapshot["mine"],
        json!([]),
        "the team's node refuses every answer: {snapshot}"
    );
    assert_eq!(
        snapshot["waitingOnViewer"],
        json!([]),
        "no one waits on a reader who cannot act: {snapshot}"
    );
    assert!(snapshot.get("relayedFor").is_none(), "{snapshot}");
    assert_eq!(
        snapshot["view"]["requests"][0]["id"], "r-1",
        "the last view is still the copy's"
    );
    assert_eq!(snapshot["source"]["errorCode"], "notServed");
    assert_eq!(
        snapshot["viewer"], "reviewer",
        "the name the team's node gave stays"
    );
}

#[tokio::test]
async fn a_replica_served_again_with_a_view_that_did_not_change_offers_its_requests_again() {
    let reading = bob_reading_his_request().await;
    reading.stop_serving().await;
    assert_eq!(reading.snapshot().await["mine"], json!([]));
    reading.serve_again().await;
    let snapshot = reading.snapshot().await;
    assert_eq!(snapshot["mine"], json!(["r-1"]));
    assert_eq!(snapshot["waitingOnViewer"], json!(["backend"]));
    assert!(snapshot["source"].get("errorCode").is_none(), "{snapshot}");
}

#[tokio::test]
async fn a_replica_served_again_with_a_view_that_changed_offers_the_requests_of_the_new_view() {
    let reading = bob_reading_his_request().await;
    reading.stop_serving().await;
    reading
        .memory
        .lock()
        .unwrap()
        .requests
        .push(("r-9".into(), "A new request".into()));
    reading.configure_the_team_again();
    for_bob(&reading.alice, &reading.memory, "r-9");
    refresh_now(&reading.bob.node).await.unwrap();
    let snapshot = reading.snapshot().await;
    assert_eq!(snapshot["mine"], json!(["r-1", "r-9"]), "{snapshot}");
    assert!(snapshot["source"].get("errorCode").is_none(), "{snapshot}");
}

#[tokio::test]
async fn an_answer_the_team_node_refuses_is_kept_as_refused_and_a_resend_is_a_failure() {
    let reading = bob_reading_his_request().await;
    let key = device(&reading.bob).await;
    reading.stop_serving().await;
    let answer = answer_of(&reading.bob, &key);
    let send = || post(&reading.bob, ENVELOPES, &answer).header("x-agency-token", TOKEN);

    let (status, kept) = body(send().send().await.unwrap()).await;
    assert_eq!(status, StatusCode::ACCEPTED, "kept at once: {kept}");
    agency_core::outbox::deliver_due(&reading.bob.node)
        .await
        .unwrap();

    let (_, log) = body(get(&reading.bob, "/api/decisions").send().await.unwrap()).await;
    assert_eq!(log["entries"][0]["state"]["kind"], "refused", "{log}");
    assert!(
        log["entries"][0]["state"]["message"]
            .as_str()
            .is_some_and(|message| !message.is_empty()),
        "{log}"
    );
    let (status, again) = body(send().send().await.unwrap()).await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "the same envelope is told it was refused: {again}"
    );
}

async fn register_an_iphone(running: &Running) {
    let input = json!({ "token": "ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12", "environment": "sandbox", "label": "iPhone" });
    let (status, answer) = body(
        Client::new()
            .post(format!("{}/api/push/tokens", running.url()))
            .header("x-agency-token", TOKEN)
            .json(&input)
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
}

async fn waiting_keys(reading: &Reading) -> Vec<String> {
    register_an_iphone(&reading.bob).await;
    notify_waiting(&reading.bob.node).await.unwrap();
    reading
        .bob
        .node
        .store()
        .desk_refresh()
        .unwrap()
        .expect("the first pass records what waits")
        .waiting
}

#[tokio::test]
async fn the_owner_is_told_of_the_request_of_a_served_team_and_of_none_of_a_team_not_served() {
    let served = bob_reading_his_request().await;
    assert_eq!(waiting_keys(&served).await, vec!["acme/app/r-1".to_owned()]);

    let not_served = bob_reading_his_request().await;
    not_served.stop_serving().await;
    assert_eq!(
        waiting_keys(&not_served).await,
        Vec::<String>::new(),
        "an alert would send the owner to answer what the team's node refuses"
    );
}
