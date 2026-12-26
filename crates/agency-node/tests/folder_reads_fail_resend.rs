//! A message or a decision sent again is answered from where it is, which takes the outbox and the refused parcels
//! whole (agency#2905): a node that cannot read them fails the resend, and does not answer from a shorter list. The
//! removal of a hosted member reads the guests before it signs anything.
mod common;

use agency_core::members::remove_member;
use agency_core::outbox::deliver_due;
use agency_proto::{AccountKey, Envelope, EnvelopeId, EnvelopeKind, Payload, Signed};
use common::guests::{call, with_guest, CAROL};
use common::talk::{ready, send, written, MESSAGES};
use common::{id, Running};
use reqwest::Method;
use serde_json::json;

fn break_folder(running: &Running, folder: &str) {
    let path = running.data_dir().join(folder);
    std::fs::create_dir_all(&path).unwrap();
    std::fs::write(path.join("broken.json"), "{ not a record").unwrap();
}

fn says_it_could_not_be_read(words: &str, folder: &str) {
    assert!(words.contains("could not be read"), "{folder}: {words}");
    assert!(words.contains(folder), "{folder} is named: {words}");
}

/// A node that cannot read what it keeps asks for the message or decision again, as it does when it cannot write it.
fn says_to_send_it_again(answer: &serde_json::Value) {
    let words = answer["error"].as_str().unwrap_or_default();
    assert!(words.contains("send it again"), "{answer}");
}

#[tokio::test]
async fn a_message_sent_again_is_not_answered_from_a_shorter_outbox() {
    for folder in ["outbox", "refused"] {
        let (alice, _memory, phone) = ready().await;
        let signed = written(&alice, &phone, "app", "Where are we?");
        assert_eq!(send(&alice, MESSAGES, &signed).await.0, 202);
        deliver_due(&alice.node).await.unwrap();
        break_folder(&alice, folder);
        let (status, answer) = send(&alice, MESSAGES, &signed).await;
        assert_eq!(status, 503, "{folder}: {answer}");
        says_to_send_it_again(&answer);
    }
}

fn carols_decision(alice: &Running, laptop: &AccountKey) -> Signed<Envelope> {
    let body = Envelope {
        id: EnvelopeId::from_bytes([0x82; 16]),
        org: id("acme"),
        team: id("app"),
        kind: EnvelopeKind::Answer,
        target: "r-2".into(),
        payload: Payload {
            text: "ok".into(),
            choice: None,
            seen: None,
        },
        account: id("carol"),
        at: alice.node.now_text(),
    };
    Signed::sign(
        agency_proto::Kind::Envelope,
        body,
        laptop.public().device_id(),
        laptop,
    )
    .unwrap()
}

async fn decide(alice: &Running, envelope: &Signed<Envelope>) -> (u16, serde_json::Value) {
    let (status, answer) = call(
        alice,
        Method::POST,
        "/api/orgs/acme/teams/app/envelopes",
        CAROL,
        Some(json!({ "envelope": envelope })),
    )
    .await;
    (status, answer)
}

#[tokio::test]
async fn a_decision_sent_again_is_not_answered_from_a_shorter_outbox() {
    for folder in ["outbox", "refused"] {
        let (alice, laptop) = with_guest().await;
        let envelope = carols_decision(&alice, &laptop);
        assert_eq!(decide(&alice, &envelope).await.0, 202);
        deliver_due(&alice.node).await.unwrap();
        break_folder(&alice, folder);
        let (status, answer) = decide(&alice, &envelope).await;
        assert_eq!(status, 503, "{folder}: {answer}");
        says_to_send_it_again(&answer);
    }
}

#[tokio::test]
async fn a_hosted_member_is_not_removed_when_the_guests_cannot_be_read() {
    let (alice, _laptop) = with_guest().await;
    alice
        .node
        .update_config(|config| config.teams.iter_mut().for_each(|team| team.people.clear()))
        .unwrap();
    let version = || {
        alice
            .node
            .store()
            .load_org(&id("acme"))
            .unwrap()
            .unwrap()
            .body
            .version
    };
    let before = version();
    break_folder(&alice, "guests");
    let error = remove_member(&alice.node, &id("acme"), &id("carol")).unwrap_err();
    says_it_could_not_be_read(&error.message, "guests");
    assert_eq!(version(), before, "no version was signed");
}
