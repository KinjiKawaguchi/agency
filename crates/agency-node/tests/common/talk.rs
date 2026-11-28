//! Alice's node ready to talk to an agent for the integration tests: her phone listed as a hardware key, an agent
//! `lead` her runtime offers, and messages her phone signs.
use super::{alice, body, id, post, Running, TOKEN};
use agency_proto::view::PersonStatus;
use agency_proto::{AccountKey, EnvelopeId, Kind, Message, Signed};
use reqwest::StatusCode;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

pub type Memory = Arc<Mutex<agency_adapters::memory::MemoryRuntimeState>>;

static NEXT: AtomicU8 = AtomicU8::new(1);
pub const MESSAGES: &str = "/api/orgs/acme/teams/app/messages";

pub fn agent(name: &str) -> PersonStatus {
    let mut person: PersonStatus = serde_json::from_value(json!({
        "id": name, "label": name, "kind": "agent", "role": "member", "state": "idle", "status": "", "holding": []
    }))
    .unwrap();
    person.talk_with = Some(name.into());
    person
}

/// Alice's node, which runs acme/app, with her phone listed as a hardware key (held for the root and signed) and an
/// agent `lead` her runtime offers.
pub async fn ready() -> (Running, Memory, AccountKey) {
    ready_with(agency_proto::Custody::Hardware).await
}

/// As `ready`, with her device's key kept as `custody` says.
pub async fn ready_with(custody: agency_proto::Custody) -> (Running, Memory, AccountKey) {
    let (alice, memory) = alice().await;
    let phone = AccountKey::generate();
    let now = agency_proto::Timestamp::parse(&alice.node.now_text()).unwrap();
    let device = agency_proto::Device::new(
        phone.public().device_id(),
        "iPhone".into(),
        phone.public(),
        now.clone(),
    )
    .with_custody(custody);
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

pub fn written(alice: &Running, key: &AccountKey, team: &str, text: &str) -> Signed<Message> {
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

pub async fn send(alice: &Running, path: &str, signed: &Signed<Message>) -> (StatusCode, Value) {
    body(
        post(alice, path, &json!({ "message": signed }))
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await
}

/// The org places `web` on `node`, which alice's node has read as one of this release (so the org's devices' custody
/// can be signed for it).
pub fn place_web_at(alice: &Running, node: &str) {
    let now = alice.node.now_text();
    let read = agency_core::peer_about::PeerAbout {
        about: Some(agency_proto::about::About::of_release("0.0.0")),
        read_at: Some(now.clone()),
        tried_at: now,
        ..Default::default()
    };
    let mut abouts = alice.node.store().peer_abouts(&id("acme"));
    abouts.insert(node.to_owned(), read);
    alice
        .node
        .store()
        .save_peer_abouts(&id("acme"), &abouts)
        .unwrap();
    let web = agency_proto::org::TeamPlace::new(id("web"), "Web", node);
    agency_core::orgs::add_team(&alice.node, &id("acme"), web).unwrap();
}
