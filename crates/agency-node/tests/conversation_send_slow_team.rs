//! A message to a team waits on that team's runtime only: while another team's runtime holds a message it was handed,
//! the node's next pass of the outbox hands over the message to the first team.
mod common;

use agency_adapters::memory::AgentMessageGate;
use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::outbox::{deliver_due, pending, ParcelBody};
use agency_node::background::{self, Schedule};
use agency_proto::org::TeamPlace;
use common::talk::{ready, send, written, MESSAGES};
use common::{id, Running};
use reqwest::StatusCode;
use std::time::Duration;

/// Places a team of acme on alice's own node, run by the node's runtime.
fn team_here(alice: &Running, team: &str) {
    alice
        .node
        .update_config(|config| {
            let command = RuntimeCommand::of(vec!["/nonexistent".into()]);
            config
                .teams
                .push(HostedTeam::new(id("acme"), id(team), id("alice"), command))
        })
        .unwrap();
    let place = TeamPlace::new(id(team), team, alice.url());
    agency_core::orgs::add_team(&alice.node, &id("acme"), place).unwrap();
}

#[tokio::test]
async fn a_message_is_handed_over_while_another_teams_runtime_holds_its_own() {
    let (alice, memory, phone) = ready().await;
    team_here(&alice, "web");
    let gate = AgentMessageGate::default();
    memory.lock().unwrap().message_gate = Some((id("web"), gate.clone()));
    // The outbox's own timer is an hour: a pass starts only when a message rings the node's bell.
    let hour = Duration::from_secs(3600);
    background::start(
        alice.node.clone(),
        alice.logger(),
        Schedule {
            replicas: hour,
            push: hour,
            outbox: hour,
            agent_messages: hour,
            harness_settings: hour,
        },
    );
    let to_web = written(&alice, &phone, "web", "Is the page up?");
    let web = "/api/orgs/acme/teams/web/messages";
    assert_eq!(send(&alice, web, &to_web).await.0, StatusCode::ACCEPTED);
    tokio::time::timeout(Duration::from_secs(10), gate.entered.notified())
        .await
        .expect("web's runtime has the message in hand");
    let to_app = written(&alice, &phone, "app", "Where are we?");
    assert_eq!(
        send(&alice, MESSAGES, &to_app).await.0,
        StatusCode::ACCEPTED
    );
    let handed = |id| {
        memory
            .lock()
            .unwrap()
            .messages
            .iter()
            .any(|message| message.signed.body.id == id)
    };
    let app_handed = tokio::time::timeout(Duration::from_secs(5), async {
        while !handed(to_app.body.id.clone()) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await;
    assert!(
        app_handed.is_ok(),
        "app's message waits on app's runtime only, not on web's"
    );
    assert!(
        !handed(to_web.body.id.clone()),
        "web's runtime still holds its own"
    );
    let is_waiting = |id: &agency_proto::EnvelopeId| {
        pending(&alice.node).unwrap().iter().any(
            |parcel| matches!(&parcel.body, ParcelBody::Message(signed) if signed.body.id == *id),
        )
    };
    assert!(
        is_waiting(&to_web.body.id),
        "no other pass took web's lane and settled its message while web's runtime holds it"
    );
    let another_pass = tokio::time::timeout(Duration::from_secs(5), deliver_due(&alice.node))
        .await
        .expect("a pass does not wait for a lane another pass has")
        .unwrap();
    assert!(
        another_pass.is_empty(),
        "web's lane is the first pass's, and app's is delivered: {another_pass:?}"
    );
    gate.release.notify_one();
    tokio::time::timeout(Duration::from_secs(10), async {
        while !handed(to_web.body.id.clone()) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("web's message is handed over once its runtime lets it through");
}
