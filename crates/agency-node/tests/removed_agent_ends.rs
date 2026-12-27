//! What the org's taking an agent out ends on a node that runs its team (agency#2024, "removing the agent ends its
//! delegation"). A participant of a team is the org's agent through the team's `people` (a runtime name mapped to an
//! org id), never by comparing a name with an id: `RelayTechLead` is the org agent `relaytechlead`. Once the org has
//! taken that id out, the node does not take a message for the participant and does not tell a queued message from it
//! or for it again. A participant no `people` entry names is left alone. A key is not in this list: a name in `people`
//! is a member's, and a call with a key granted to one is refused as it is (`agent_key_calls`).
mod common;

use agency_core::agent_keys::{mapping_here, Mapping};
use agency_core::agent_messages::{retell_due, SentRecord, SentState};
use agency_core::outbox::deliver_due;
use agency_core::reorganize;
use agency_proto::agent_message::MessageFromAgent;
use agency_proto::EnvelopeId;
use common::talk::{agent, in_units, ready, send, with_people, written, MESSAGES};
use common::{body, get, id, Running, TOKEN};
use reqwest::StatusCode;
use serde_json::json;

/// Alice's node, whose team acme/app has the participants `RelayTechLead` and `backend`, and the org agents
/// `relaytechlead` and `backend`: `people` map the first participant to its agent and `Reviewer` to the person alice,
/// and no entry names `backend`.
async fn team() -> (Running, common::talk::Memory, agency_proto::AccountKey) {
    let (alice, memory, phone) = ready().await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("RelayTechLead"), agent("backend")];
    in_units(&alice, None);
    reorganize::reorganize(
        &alice.node,
        &id("acme"),
        &serde_json::from_value(json!({
            "agents": [
                { "id": "relaytechlead", "label": "Relay tech lead", "unit": "app" },
                { "id": "backend", "label": "Backend", "unit": "app" }
            ]
        }))
        .unwrap(),
    )
    .unwrap();
    with_people(
        &alice,
        "app",
        &[("RelayTechLead", "relaytechlead"), ("Reviewer", "alice")],
    );
    (alice, memory, phone)
}

fn take_out(alice: &Running, agents: &[&str]) {
    reorganize::reorganize(
        &alice.node,
        &id("acme"),
        &serde_json::from_value(json!({ "remove": { "agents": agents } })).unwrap(),
    )
    .unwrap();
}

fn mapping(alice: &Running, name: &str) -> Mapping {
    mapping_here(&alice.node, &id("acme"), &id("app"), name).unwrap()
}

#[tokio::test]
async fn a_participant_is_the_orgs_agent_through_the_teams_people_and_removed_when_the_org_lacks_the_id(
) {
    let (alice, _, _) = team().await;
    assert_eq!(
        mapping(&alice, "RelayTechLead"),
        Mapping::Present(id("relaytechlead"))
    );
    assert_eq!(
        mapping(&alice, "backend"),
        Mapping::Unmapped,
        "the org has an agent backend, but no entry of people names it: a name is never compared with an id"
    );
    assert_eq!(
        mapping(&alice, "Reviewer"),
        Mapping::Present(id("alice")),
        "an id the org has as a person is present too"
    );
    take_out(&alice, &["relaytechlead", "backend"]);
    assert_eq!(
        mapping(&alice, "RelayTechLead"),
        Mapping::Removed(id("relaytechlead"))
    );
    assert_eq!(
        mapping(&alice, "Reviewer"),
        Mapping::Present(id("alice")),
        "taking agents out does not reach a person"
    );
    assert_eq!(
        mapping(&alice, "backend"),
        Mapping::Unmapped,
        "left alone, whether or not the org still has an agent of that name"
    );
    assert_eq!(
        mapping_here(&alice.node, &id("acme"), &id("gone"), "RelayTechLead").unwrap(),
        Mapping::Unmapped,
        "a team this node does not run"
    );
}

/// What the team's conversation with `name` shows after the outbox has delivered: the state and the reason of its
/// first entry.
async fn first_entry(alice: &Running, name: &str) -> (Option<String>, Option<String>) {
    let path = format!("/api/orgs/acme/teams/app/conversations/{name}");
    let (status, conversation) = body(
        get(alice, &path)
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{conversation}");
    let entry = &conversation["entries"][0];
    let text = |key: &str| entry[key].as_str().map(str::to_owned);
    (text("state"), text("reason"))
}

#[tokio::test]
async fn a_message_to_a_removed_agent_is_refused_with_the_words_for_no_agent_and_one_to_another_is_taken(
) {
    let (alice, memory, phone) = team().await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("RelayTechLead")];
    take_out(&alice, &["relaytechlead"]);
    let mut to_removed = written(&alice, &phone, "app", "Are you there?");
    to_removed.body.to = "RelayTechLead".into();
    let to_removed = resigned(&alice, &phone, to_removed);
    assert_eq!(
        send(&alice, MESSAGES, &to_removed).await.0,
        StatusCode::ACCEPTED
    );
    let lead = written(&alice, &phone, "app", "Where are we?");
    assert_eq!(send(&alice, MESSAGES, &lead).await.0, StatusCode::ACCEPTED);
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(
        first_entry(&alice, "RelayTechLead").await,
        (
            Some("refused".into()),
            Some("no agent of this team takes messages at that target".into())
        )
    );
    assert_ne!(
        first_entry(&alice, "lead").await.0.as_deref(),
        Some("refused")
    );
}

fn resigned(
    alice: &Running,
    key: &agency_proto::AccountKey,
    mut message: agency_proto::Signed<agency_proto::Message>,
) -> agency_proto::Signed<agency_proto::Message> {
    message.body.at = alice.node.now_text();
    agency_proto::Signed::sign(
        agency_proto::Kind::Message,
        message.body,
        key.public().device_id(),
        key,
    )
    .unwrap()
}

fn queued(number: u8, from_team: &str, from: &str, team: &str, to: &str) -> SentRecord {
    SentRecord {
        agent_key: None,
        message: MessageFromAgent {
            id: EnvelopeId::from_bytes([number; 16]),
            org: id("acme"),
            team: id(team),
            to: to.into(),
            from_team: id(from_team),
            from: from.into(),
            text: "hi".into(),
            in_reply_to: None,
            at: "2026-12-01T12:00:00Z".into(),
        },
        state: SentState::Queued,
        reason: None,
        told_at: None,
        tries: 0,
    }
}

fn state_of(alice: &Running, number: u8) -> (SentState, Option<String>) {
    let records = alice.node.store().agent_messages_sent(&id("acme")).unwrap();
    let one = records
        .iter()
        .find(|record| record.message.id == EnvelopeId::from_bytes([number; 16]))
        .expect("the record is kept");
    (one.state, one.reason.clone())
}

#[tokio::test]
async fn a_queued_message_from_or_for_a_removed_agent_is_refused_and_the_others_are_left_queued() {
    let (alice, _, _) = team().await;
    let records = [
        queued(1, "app", "RelayTechLead", "web", "reviewer"),
        queued(2, "web", "reviewer", "app", "RelayTechLead"),
        queued(3, "app", "backend", "web", "reviewer"),
        queued(4, "web", "reviewer", "app", "backend"),
    ];
    alice
        .node
        .store()
        .save_agent_messages_sent(&id("acme"), &records)
        .unwrap();
    retell_due(&alice.node).await.unwrap();
    for number in [1, 2] {
        let reason = state_of(&alice, number).1.unwrap_or_default();
        assert!(
            !reason.contains("no longer in the org"),
            "{number}: the agent is in the org: {reason}"
        );
    }
    alice
        .node
        .store()
        .save_agent_messages_sent(&id("acme"), &records)
        .unwrap();
    take_out(&alice, &["relaytechlead", "backend"]);
    let retold = retell_due(&alice.node).await.unwrap();
    // The two of the removed agents are refused without being told; the other two are told, and their delivery
    // refuses them here.
    assert_eq!(
        (retold.told, retold.refused),
        (2, 4),
        "the pass counts each message it refused: {retold:?}"
    );
    assert_eq!(
        state_of(&alice, 1),
        (
            SentState::Refused,
            Some("the agent that wrote it is no longer in the org".into())
        )
    );
    assert_eq!(
        state_of(&alice, 2),
        (
            SentState::Refused,
            Some("the agent it is for is no longer in the org".into())
        )
    );
    for number in [3, 4] {
        let reason = state_of(&alice, number).1.unwrap_or_default();
        assert!(
            !reason.contains("no longer in the org"),
            "{number}: an unmapped participant is left alone: {reason}"
        );
    }
}

/// The org's definition cannot be read: whether an agent was taken out is not known, so the pass fails and every
/// queued message stays queued, neither refused nor told.
#[tokio::test]
async fn a_queued_message_stays_queued_while_the_definition_cannot_be_read() {
    let (alice, _, _) = team().await;
    let records = [
        queued(1, "web", "reviewer", "app", "RelayTechLead"),
        queued(2, "app", "RelayTechLead", "web", "reviewer"),
    ];
    alice
        .node
        .store()
        .save_agent_messages_sent(&id("acme"), &records)
        .unwrap();
    std::fs::write(
        alice.data_dir().join("orgs/acme.json"),
        "{ not a definition",
    )
    .unwrap();
    let error = retell_due(&alice.node).await.unwrap_err();
    assert!(
        error
            .message
            .contains("orgs/acme.json of this node could not be read"),
        "{}",
        error.message
    );
    for number in [1, 2] {
        assert_eq!(
            state_of(&alice, number),
            (SentState::Queued, None),
            "{number}"
        );
    }
}
