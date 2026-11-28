//! A member's message to an agent, from a client to the home node and on to the team: the Client API takes it at once
//! (202) after the checks that need no runtime and no peer, the outbox hands it to the team's runtime or the team's
//! node, a resend is answered as where it is, and for a team on another node the home node keeps its own copy of what
//! its member signed (RED-73), with what the outbox learns of it.
mod common;

use agency_core::conversations::{MessageState, RecordEntry};
use agency_core::outbox::deliver_due;
use agency_proto::view::PersonStatus;
use agency_proto::{AccountKey, EnvelopeId, Kind, Message, Signed};
use common::{alice, body, id, post, Running, TOKEN};
use reqwest::StatusCode;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

type Memory = Arc<Mutex<agency_adapters::memory::MemoryRuntimeState>>;

static NEXT: AtomicU8 = AtomicU8::new(1);
const MESSAGES: &str = "/api/orgs/acme/teams/app/messages";

fn agent(name: &str) -> PersonStatus {
    let mut person: PersonStatus = serde_json::from_value(json!({
        "id": name, "label": name, "kind": "agent", "role": "member", "state": "idle", "status": "", "holding": []
    }))
    .unwrap();
    person.talk_with = Some(name.into());
    person
}

/// Alice's node, which runs acme/app, with her phone listed as a hardware key (held for the root and signed) and an
/// agent `lead` her runtime offers.
async fn ready() -> (Running, Memory, AccountKey) {
    let (alice, memory) = alice().await;
    let phone = AccountKey::generate();
    let now = agency_proto::Timestamp::parse(&alice.node.now_text()).unwrap();
    let device = agency_proto::Device::new(
        phone.public().device_id(),
        "iPhone".into(),
        phone.public(),
        now.clone(),
    )
    .with_custody(agency_proto::Custody::Hardware);
    let change = agency_proto::DeviceChange {
        org: id("acme"),
        account: id("alice"),
        op: agency_proto::DeviceOp::Add {
            device: Box::new(device),
        },
        at: now,
    };
    let signed = Signed::sign(Kind::Device, change, id("alice"), alice.node.key()).unwrap();
    agency_core::devices::submit_device_change(&alice.node, signed)
        .await
        .unwrap();
    let held: Vec<String> = agency_core::pending_root::waiting(&alice.node)
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect();
    alice.root_keys.ask_presence(true);
    agency_core::pending_root::sign_held(&alice.node, &id("acme"), &held)
        .await
        .unwrap();
    alice.root_keys.ask_presence(false);
    memory.lock().unwrap().people = vec![agent("lead")];
    (alice, memory, phone)
}

fn written(alice: &Running, key: &AccountKey, team: &str, text: &str) -> Signed<Message> {
    let body = Message {
        id: EnvelopeId::from_bytes([NEXT.fetch_add(1, Ordering::Relaxed); 16]),
        org: id("acme"),
        team: id(team),
        to: "lead".into(),
        text: text.into(),
        in_reply_to: None,
        account: id("alice"),
        at: alice.node.now_text(),
    };
    Signed::sign(Kind::Message, body, key.public().device_id(), key).unwrap()
}

async fn send(alice: &Running, path: &str, signed: &Signed<Message>) -> (StatusCode, Value) {
    body(
        post(alice, path, &json!({ "message": signed }))
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await
}

#[tokio::test]
async fn a_message_is_taken_at_once_then_handed_to_the_teams_runtime() {
    let (alice, memory, phone) = ready().await;
    let signed = written(&alice, &phone, "app", "Where are we?");
    let (status, answer) = send(&alice, MESSAGES, &signed).await;
    assert_eq!(
        (status, answer["outcome"].as_str()),
        (StatusCode::ACCEPTED, Some("queued")),
        "{answer}"
    );
    assert!(
        memory.lock().unwrap().messages.is_empty(),
        "the answer waits for no runtime"
    );
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(memory.lock().unwrap().messages.len(), 1);
    let (status, answer) = send(&alice, MESSAGES, &signed).await;
    assert_eq!(
        (status, answer["outcome"].as_str()),
        (StatusCode::OK, Some("delivered")),
        "a resend is told where it is"
    );
    assert_eq!(
        memory.lock().unwrap().messages.len(),
        1,
        "and is never handed over twice"
    );
}

#[tokio::test]
async fn another_message_under_the_same_id_is_a_conflict() {
    let (alice, _, phone) = ready().await;
    let signed = written(&alice, &phone, "app", "Where are we?");
    assert_eq!(
        send(&alice, MESSAGES, &signed).await.0,
        StatusCode::ACCEPTED
    );
    let mut other = signed.body.clone();
    other.text = "Stop everything".into();
    let other = Signed::sign(Kind::Message, other, signed.signer.clone(), &phone).unwrap();
    assert_eq!(send(&alice, MESSAGES, &other).await.0, StatusCode::CONFLICT);
}

#[tokio::test]
async fn the_home_node_checks_the_account_the_signature_and_the_time_before_it_keeps_anything() {
    let (alice, _, phone) = ready().await;
    let mut someone_else = written(&alice, &phone, "app", "hi").body;
    someone_else.account = id("bob");
    let signed = Signed::sign(
        Kind::Message,
        someone_else,
        phone.public().device_id(),
        &phone,
    )
    .unwrap();
    assert_eq!(
        send(&alice, MESSAGES, &signed).await.0,
        StatusCode::FORBIDDEN,
        "only its own account's"
    );

    let stranger = AccountKey::generate();
    let forged = Signed::sign(
        Kind::Message,
        written(&alice, &phone, "app", "hi").body,
        phone.public().device_id(),
        &stranger,
    )
    .unwrap();
    assert_eq!(
        send(&alice, MESSAGES, &forged).await.0,
        StatusCode::UNAUTHORIZED
    );

    let mut stale = written(&alice, &phone, "app", "hi").body;
    let earlier = agency_proto::clock::parse(&alice.node.now_text()).unwrap()
        - agency_proto::clock::Duration::minutes(61);
    stale.at = agency_proto::clock::format(earlier);
    let stale = Signed::sign(Kind::Message, stale, phone.public().device_id(), &phone).unwrap();
    assert_eq!(
        send(&alice, MESSAGES, &stale).await.0,
        StatusCode::BAD_REQUEST
    );

    let misplaced = written(&alice, &phone, "web", "hi");
    assert_eq!(
        send(&alice, MESSAGES, &misplaced).await.0,
        StatusCode::BAD_REQUEST,
        "sent to app, written for web"
    );
    assert!(
        alice.node.store().pending_parcels().is_empty(),
        "nothing was kept"
    );
}

#[tokio::test]
async fn the_team_nodes_route_takes_a_checked_message_and_refuses_a_stranger_like_an_unknown_team()
{
    let (alice, memory, phone) = ready().await;
    let signed = written(&alice, &phone, "app", "hi");
    let (status, answer) = body(
        post(&alice, "/fed/v1/teams/acme/app/messages", &json!(signed))
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(
        (status, answer["taken"].as_bool()),
        (StatusCode::OK, Some(true)),
        "{answer}"
    );
    assert_eq!(memory.lock().unwrap().messages.len(), 1);
    let stranger = AccountKey::generate();
    let forged = Signed::sign(
        Kind::Message,
        written(&alice, &phone, "app", "x").body,
        phone.public().device_id(),
        &stranger,
    )
    .unwrap();
    let (status, _) = body(
        post(&alice, "/fed/v1/teams/acme/app/messages", &json!(forged))
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// A team the org places on another node: here, this node's own origin, which does not run it, so the team's node
/// refuses (404) what the home node sends.
fn place_web_elsewhere(alice: &Running) {
    let web = agency_proto::org::TeamPlace::new(id("web"), "Web", alice.url());
    agency_core::orgs::add_team(&alice.node, &id("acme"), web).unwrap();
}

fn own_copy(alice: &Running) -> Vec<agency_core::conversations::ConversationRecord> {
    alice.node.store().conversation(&id("acme"), &id("web"))
}

#[tokio::test]
async fn for_a_team_on_another_node_the_home_node_keeps_its_own_copy_and_what_became_of_it() {
    let (alice, _, phone) = ready().await;
    place_web_elsewhere(&alice);
    let signed = written(&alice, &phone, "web", "What I signed");
    assert_eq!(
        send(&alice, "/api/orgs/acme/teams/web/messages", &signed)
            .await
            .0,
        StatusCode::ACCEPTED
    );
    let kept = own_copy(&alice);
    assert!(
        matches!(&kept[..], [record] if matches!(&record.entry,
        RecordEntry::Message { text, state: MessageState::Queued, .. } if text == "What I signed")),
        "{kept:?}"
    );
    deliver_due(&alice.node).await.unwrap();
    let kept = own_copy(&alice);
    assert!(
        matches!(&kept[..], [record] if matches!(&record.entry,
        RecordEntry::Message { state: MessageState::Refused, reason: Some(_), .. })),
        "the team's node refused: {kept:?}"
    );
}

#[tokio::test]
async fn a_message_still_in_the_outbox_after_its_hour_expires_and_is_not_sent() {
    let (alice, _, phone) = ready().await;
    place_web_elsewhere(&alice);
    let signed = written(&alice, &phone, "web", "Stop the release");
    assert_eq!(
        send(&alice, "/api/orgs/acme/teams/web/messages", &signed)
            .await
            .0,
        StatusCode::ACCEPTED
    );
    let later = agency_proto::clock::parse(&alice.node.now_text()).unwrap()
        + agency_proto::clock::Duration::minutes(61);
    alice.clock.set(&agency_proto::clock::format(later));
    deliver_due(&alice.node).await.unwrap();
    let kept = own_copy(&alice);
    assert!(
        matches!(&kept[..], [record] if matches!(&record.entry,
        RecordEntry::Message { state: MessageState::Expired, reason: None, .. })),
        "{kept:?}"
    );
    let refused = alice.node.store().refused_parcels();
    assert_eq!(
        refused[0].last_error.as_deref(),
        Some(agency_core::outbox::EXPIRED_REASON)
    );
}
