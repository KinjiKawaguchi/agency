//! Alice's node ready to talk to an agent for the integration tests: her phone listed as a hardware key, an agent
//! `lead` her runtime offers, and messages her phone signs.
use super::{
    alice, body, id, joined, memory_runtime, node, post, put_org_in_units, Running, TOKEN,
};
use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::outbox::deliver_due;
use agency_proto::conversation::{ConversationEntry, ConversationEntryKind};
use agency_proto::view::PersonStatus;
use agency_proto::{AccountKey, EnvelopeId, Kind, Message, Signed, Timestamp};
use reqwest::StatusCode;
use serde_json::{json, Value};
use std::collections::BTreeMap;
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
    knows_as_of_this_release(alice, node);
    let web = agency_proto::org::TeamPlace::new(id("web"), "Web", node);
    agency_core::orgs::add_team(&alice.node, &id("acme"), web).unwrap();
}

/// Alice's node has read `node` as one of this release.
pub fn knows_as_of_this_release(alice: &Running, node: &str) {
    let now = alice.node.now_text();
    let read = agency_core::peer_about::PeerAbout {
        about: Some(agency_proto::about::About::of_release("0.0.0")),
        read_at: Some(now.clone()),
        tried_at: now,
        ..Default::default()
    };
    let mut abouts = alice.node.store().peer_abouts(&id("acme")).unwrap();
    abouts.insert(node.to_owned(), read);
    alice
        .node
        .store()
        .save_peer_abouts(&id("acme"), &abouts)
        .unwrap();
}

/// Alice's node, and bob's, which runs `web` for her (she owns it), with the agent `lead`; the org's latest version is
/// on bob's node.
pub async fn remote() -> (Running, Running, Memory, AccountKey) {
    let (alice, _, phone) = ready().await;
    let (runtime, memory) = memory_runtime();
    let bob = joined(&alice, node("bob", runtime).await).await;
    bob.node
        .update_config(|config| {
            let command = RuntimeCommand::of(vec!["/nonexistent".into()]);
            config
                .teams
                .push(HostedTeam::new(id("acme"), id("web"), id("alice"), command))
        })
        .unwrap();
    place_web_at(&alice, &bob.url());
    deliver_due(&alice.node).await.unwrap();
    memory.lock().unwrap().people = vec![agent("lead")];
    (alice, bob, memory, phone)
}

pub fn entry(alice: &Running, kind: ConversationEntryKind, name: &str) -> ConversationEntry {
    ConversationEntry {
        id: name.into(),
        at: Timestamp::parse(&alice.node.now_text()).unwrap(),
        kind,
        member: id("alice"),
        participant: "lead".into(),
        message: None,
        in_reply_to: vec![],
        text: None,
        refused_because: None,
    }
}

pub fn delivered(alice: &Running, message: &EnvelopeId) -> ConversationEntry {
    ConversationEntry {
        message: Some(message.clone()),
        ..entry(alice, ConversationEntryKind::Delivered, "e-1")
    }
}

/// The runtime's refusal of a message it took, with its reason word.
pub fn refused(alice: &Running, message: &EnvelopeId, because: &str) -> ConversationEntry {
    ConversationEntry {
        message: Some(message.clone()),
        refused_because: Some(because.into()),
        ..entry(alice, ConversationEntryKind::Refused, "r-1")
    }
}

pub fn reply(alice: &Running, name: &str, answers: &EnvelopeId) -> ConversationEntry {
    ConversationEntry {
        in_reply_to: vec![answers.clone()],
        text: Some("On it".into()),
        ..entry(alice, ConversationEntryKind::Reply, name)
    }
}

/// A reply of the agent that was held back, the `n`th for `answers`: no text, since the node never keeps it.
pub fn held(alice: &Running, n: usize, answers: &EnvelopeId) -> ConversationEntry {
    ConversationEntry {
        in_reply_to: vec![answers.clone()],
        ..entry(alice, ConversationEntryKind::Held, &format!("h-{n}"))
    }
}

/// The org in units: `app` on alice's node and, when given, `web` on `web_node`; `app-lead` an agent in app and
/// `web-lead` one in web.
pub fn in_units(alice: &Running, web_node: Option<&str>) {
    let mut units = vec![
        json!({ "id": "product", "label": "Product", "head": "alice" }),
        json!({ "id": "app", "label": "App", "parent": "product", "team": { "node": alice.url() } }),
    ];
    let mut agents = vec![json!({ "id": "app-lead", "label": "App lead", "unit": "app" })];
    if let Some(node) = web_node {
        units.push(
            json!({ "id": "web", "label": "Web", "parent": "product", "team": { "node": node } }),
        );
        agents.push(json!({ "id": "web-lead", "label": "Web lead", "unit": "web" }));
    }
    put_org_in_units(
        alice,
        json!(units),
        json!(agents),
        &[("alice", "product")],
        "product",
    );
}

/// The team `team` on `running` with these runtime names mapped to org ids.
pub fn with_people(running: &Running, team: &str, people: &[(&str, &str)]) {
    let people: BTreeMap<String, agency_proto::Id> = people
        .iter()
        .map(|(name, who)| ((*name).to_owned(), id(who)))
        .collect();
    running
        .node
        .update_config(|config| {
            config.teams = config
                .teams
                .iter()
                .map(|one| {
                    if one.team.as_str() == team {
                        one.clone().with_people(people.clone())
                    } else {
                        one.clone()
                    }
                })
                .collect();
        })
        .unwrap();
}

/// Alice's node runs `app`, whose runtime offers `author`; bob's runs `web`, whose runtime offers `reviewer`.
pub async fn two_teams() -> (Running, Memory, Running, Memory) {
    let (alice, app, _) = ready().await;
    let (runtime, web) = memory_runtime();
    let bob = joined(&alice, node("bob", runtime).await).await;
    bob.node
        .update_config(|config| {
            let command = RuntimeCommand::of(vec!["/nonexistent".into()]);
            config
                .teams
                .push(HostedTeam::new(id("acme"), id("web"), id("alice"), command));
        })
        .unwrap();
    place_web_at(&alice, &bob.url());
    deliver_due(&alice.node).await.unwrap();
    app.lock().unwrap().people = vec![agent("author")];
    web.lock().unwrap().people = vec![agent("reviewer")];
    (alice, app, bob, web)
}

/// The org places `team` on `node`, which alice's node has read as one of this release.
pub fn place_team_at(alice: &Running, team: &str, node: &str) {
    let now = alice.node.now_text();
    let read = agency_core::peer_about::PeerAbout {
        about: Some(agency_proto::about::About::of_release("0.0.0")),
        read_at: Some(now.clone()),
        tried_at: now,
        ..Default::default()
    };
    let mut abouts = alice.node.store().peer_abouts(&id("acme")).unwrap();
    abouts.insert(node.to_owned(), read);
    alice
        .node
        .store()
        .save_peer_abouts(&id("acme"), &abouts)
        .unwrap();
    let place = agency_proto::org::TeamPlace::new(id(team), team, node);
    agency_core::orgs::add_team(&alice.node, &id("acme"), place).unwrap();
}
