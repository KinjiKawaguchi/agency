//! An answer or a judgement in words reaches the team's agents as a message does, so the team's node takes it only from a
//! device whose custody the team takes messages from, and refuses it with a message's words (agency#3526). One that only
//! picks an option is taken from any device of the addressee. Each test fails when the deciding line of `answer_custody`
//! goes.
mod common;

use agency_core::conversations::refusal;
use agency_core::decisions::{accept_envelope, Accepted};
use agency_core::devices::add_device;
use agency_core::ErrorKind;
use agency_proto::{AccountKey, Custody, EnvelopeKind, Payload, Signed};
use common::{alice, id, sign_answer, signed_answer, Running};
use std::sync::{Arc, Mutex};

type Memory = Arc<Mutex<agency_adapters::memory::MemoryRuntimeState>>;

fn words(text: &str, choice: Option<&str>) -> Payload {
    Payload {
        text: text.into(),
        choice: choice.map(str::to_owned),
    }
}

/// Alice's node and her team acme/app, with a device of hers whose key is a file (the CLI device says nothing, which
/// counts as a file).
async fn with_file_device() -> (Running, Memory, AccountKey) {
    let (alice, memory) = alice().await;
    let cli = AccountKey::generate();
    add_device(&alice.node, "CLI", &cli.public(), None)
        .await
        .unwrap();
    (alice, memory, cli)
}

/// Adds a device of alice's that states `custody`, signed by her account key, and signs what the root holds for it.
async fn add_kept(alice: &Running, key: &AccountKey, custody: Custody) {
    let now = agency_proto::Timestamp::parse(&alice.node.now_text()).unwrap();
    let device = agency_proto::Device::new(key.public().device_id(), "Phone".into(), key.public(), now.clone())
        .with_custody(custody);
    let change = agency_proto::DeviceChange {
        org: id("acme"),
        account: id("alice"),
        op: agency_proto::DeviceOp::Add {
            device: Box::new(device),
        },
        at: now,
    };
    let signed = Signed::sign(agency_proto::Kind::Device, change, id("alice"), alice.node.key()).unwrap();
    agency_core::devices::submit_device_change(&alice.node, signed)
        .await
        .unwrap();
    let held = agency_core::pending_root::waiting(&alice.node).unwrap();
    let ids: Vec<String> = held.into_iter().map(|one| one.id).collect();
    if ids.is_empty() {
        return;
    }
    // A custody hold is signed only where signing asks for presence (RED-55).
    alice.root_keys.ask_presence(true);
    agency_core::pending_root::sign_held(&alice.node, &id("acme"), &ids)
        .await
        .unwrap();
    alice.root_keys.ask_presence(false);
}

async fn sent(alice: &Running, signed: Signed<agency_proto::Envelope>) -> agency_core::Result<Accepted> {
    accept_envelope(&alice.node, &id("acme"), &id("app"), signed).await
}

#[tokio::test]
async fn an_answer_in_words_from_a_file_key_is_refused_with_a_messages_words() {
    for payload in [
        words("Yes, and ship it on Friday", None),
        words("Yes, and ship it on Friday", Some("a")),
        words(" ", Some("a")),
    ] {
        let (alice, memory, cli) = with_file_device().await;
        let refused = sent(&alice, sign_answer(&alice, &cli, "r-1", payload.clone()))
            .await
            .unwrap_err();
        assert_eq!(refused.kind, ErrorKind::Forbidden, "{payload:?}");
        assert_eq!(refused.message, refusal::CUSTODY, "{payload:?}");
        assert!(
            memory.lock().unwrap().applied.is_empty(),
            "the runtime is not handed it: {payload:?}"
        );
    }
}

#[tokio::test]
async fn an_answer_that_only_picks_an_option_is_taken_from_a_file_key() {
    let (alice, memory, cli) = with_file_device().await;
    let accepted = sent(&alice, signed_answer(&alice, &cli, "r-1", "a")).await;
    assert_eq!(accepted.unwrap(), Accepted::Applied);
    assert_eq!(memory.lock().unwrap().applied.len(), 1);
}

#[tokio::test]
async fn an_answer_in_words_from_a_hardware_key_is_taken() {
    let (alice, memory) = alice().await;
    let phone = AccountKey::generate();
    add_kept(&alice, &phone, Custody::Hardware).await;
    let signed = sign_answer(&alice, &phone, "r-1", words("Yes, and ship it on Friday", None));
    assert_eq!(sent(&alice, signed).await.unwrap(), Accepted::Applied);
    let applied = memory.lock().unwrap().applied.clone();
    assert_eq!(applied[0].payload.text, "Yes, and ship it on Friday");
}

#[tokio::test]
async fn a_browser_answers_in_words_only_where_the_team_takes_browsers() {
    let (alice, memory) = alice().await;
    let browser = AccountKey::generate();
    add_kept(&alice, &browser, Custody::Browser).await;
    let refused = sent(&alice, sign_answer(&alice, &browser, "r-1", words("Not yet", None)))
        .await
        .unwrap_err();
    assert_eq!(refused.message, refusal::CUSTODY, "hardware only by default");
    alice
        .node
        .update_config(|config| {
            let team = config.teams[0].clone();
            config.teams[0] = team.with_talk_custody(vec![Custody::Hardware, Custody::Browser]);
        })
        .unwrap();
    let signed = sign_answer(&alice, &browser, "r-1", words("Not yet", None));
    assert_eq!(sent(&alice, signed).await.unwrap(), Accepted::Applied);
    assert_eq!(memory.lock().unwrap().applied.len(), 1);
}

#[tokio::test]
async fn a_wrong_talk_setting_refuses_every_answer_in_words_and_no_pick() {
    let (alice, memory) = alice().await;
    let phone = AccountKey::generate();
    add_kept(&alice, &phone, Custody::Hardware).await;
    alice
        .node
        .update_config(|config| {
            let team = config.teams[0].clone();
            config.teams[0] = team.with_talk_custody(vec![]);
        })
        .unwrap();
    let refused = sent(&alice, sign_answer(&alice, &phone, "r-1", words("Yes", None)))
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Forbidden);
    assert!(
        refused.message.starts_with(&format!("{}:", refusal::TAKES_NONE)),
        "{}",
        refused.message
    );
    let picked = sent(&alice, signed_answer(&alice, &phone, "r-1", "a")).await;
    assert_eq!(picked.unwrap(), Accepted::Applied);
    assert_eq!(memory.lock().unwrap().applied.len(), 1);
}

/// A judgement of the pending decision `app#7` that alice's device `key` signs.
fn sign_judgement(alice: &Running, key: &AccountKey, payload: Payload) -> Signed<agency_proto::Envelope> {
    let envelope = agency_proto::Envelope {
        id: agency_proto::EnvelopeId::from_bytes([0x7d; 16]),
        kind: EnvelopeKind::Judge,
        org: id("acme"),
        team: id("app"),
        target: "app#7".into(),
        payload,
        account: alice.node.account(),
        at: alice.node.now_text(),
    };
    Signed::sign(agency_proto::Kind::Envelope, envelope, key.public().device_id(), key).unwrap()
}

fn wait_for_judgement(memory: &Memory) {
    memory.lock().unwrap().pending.push(("app#7".into(), "Merge it?".into()));
}

#[tokio::test]
async fn a_judgement_in_words_from_a_file_key_is_refused_with_a_messages_words() {
    for payload in [words("Approve it, and do this next", None), words("Approve it", Some("a")), words(" ", Some("a"))] {
        let (alice, memory, cli) = with_file_device().await;
        wait_for_judgement(&memory);
        let refused = sent(&alice, sign_judgement(&alice, &cli, payload.clone())).await.unwrap_err();
        assert_eq!(refused.kind, ErrorKind::Forbidden, "{payload:?}");
        assert_eq!(refused.message, refusal::CUSTODY, "{payload:?}");
        assert!(memory.lock().unwrap().applied.is_empty(), "the runtime is not handed it: {payload:?}");
    }
}

#[tokio::test]
async fn a_judgement_that_only_picks_an_option_is_taken_from_a_file_key() {
    for payload in [words("", Some("a"))] {
        let (alice, memory, cli) = with_file_device().await;
        wait_for_judgement(&memory);
        let accepted = sent(&alice, sign_judgement(&alice, &cli, payload.clone())).await;
        assert_eq!(accepted.unwrap(), Accepted::Applied, "{payload:?}");
        assert_eq!(memory.lock().unwrap().applied.len(), 1, "{payload:?}");
    }
}

#[tokio::test]
async fn a_judgement_in_words_from_a_hardware_key_is_taken() {
    let (alice, memory) = alice().await;
    wait_for_judgement(&memory);
    let phone = AccountKey::generate();
    add_kept(&alice, &phone, Custody::Hardware).await;
    let signed = sign_judgement(&alice, &phone, words("Approve it, and do this next", None));
    assert_eq!(sent(&alice, signed).await.unwrap(), Accepted::Applied);
    assert_eq!(memory.lock().unwrap().applied[0].payload.text, "Approve it, and do this next");
}
