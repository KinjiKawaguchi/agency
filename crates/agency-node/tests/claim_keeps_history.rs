//! What a full claim (the link, the browser's redeem, the owner's confirmation) leaves behind: an answer a member
//! recorded for the seat stays that member's, signed by that member's device; the hosted member decides only with
//! the device key its browser made, never with a key of the node; and the person's address is kept only in the
//! node's record of who signs in as whom. Alice's node is the root and runs the team `app`.
mod common;

use agency_adapters::memory::MemoryRuntimeState;
use agency_core::client::decision_log;
use agency_core::decisions::accept_envelope;
use agency_core::outbox::deliver_due;
use agency_core::{claims, seats, ErrorKind};
use agency_proto::claim::ClaimInput;
use agency_proto::seat::Seat;
use agency_proto::{AccountKey, Envelope, EnvelopeId, EnvelopeKind, Kind, Signed};
use common::{alice, answer, decide_as, device, id, Running};
use std::path::Path;
use std::sync::{Arc, Mutex};

type Memory = Arc<Mutex<MemoryRuntimeState>>;

const CAROL: &str = "carol@example.com";

fn phone() -> AccountKey {
    AccountKey::from_seed([0x71; 32])
}

/// Alice's org with the seat carol, which alice answers for. Alice's team `app` names the seat `finance` and holds
/// two requests for it, r-8 and r-9.
async fn org_with_a_seat() -> (Running, Memory) {
    let (alice, memory) = alice().await;
    let carol = Seat::new(id("carol"), "Carol (finance)").with_relays(vec![id("alice")]);
    seats::add_seat(&alice.node, &id("acme"), carol).unwrap();
    alice
        .node
        .update_config(|config| {
            config.teams[0].people.insert("finance".into(), id("carol"));
        })
        .unwrap();
    let mut state = memory.lock().unwrap();
    for request in ["r-8", "r-9"] {
        state
            .requests
            .push((request.into(), format!("Pay invoice {request}?")));
        state.to.insert(request.into(), "finance".into());
    }
    drop(state);
    (alice, memory)
}

/// The link for carol's address, its redeem by her browser with `phone()`, and the owner's confirmation.
async fn claim_carols_seat(alice: &Running) {
    let link = claims::seat_invite(&alice.node, &id("acme"), id("carol"), CAROL).unwrap();
    let code = link.link.split("code=").nth(1).unwrap().to_owned();
    claims::redeem(
        &alice.node,
        &ClaimInput::signed(&code, &phone(), "Firefox on Windows"),
        CAROL,
    )
    .await
    .unwrap();
    let pairing = phone().public().pairing_code();
    claims::confirm(&alice.node, &id("acme"), &id("carol"), &pairing)
        .await
        .unwrap();
}

/// An answer to `target` in acme/app as carol, signed by `key` under its own device id.
fn as_carol(alice: &Running, key: &AccountKey, target: &str, byte: u8) -> Signed<Envelope> {
    let body = Envelope {
        id: EnvelopeId::from_bytes([byte; 16]),
        kind: EnvelopeKind::Answer,
        org: id("acme"),
        team: id("app"),
        target: target.into(),
        payload: answer("yes"),
        account: id("carol"),
        at: alice.node.now_text(),
    };
    Signed::sign(Kind::Envelope, body, key.public().device_id(), key).unwrap()
}

#[tokio::test]
async fn an_answer_a_member_recorded_for_the_seat_stays_theirs_after_the_claim() {
    let (alice, memory) = org_with_a_seat().await;
    let laptop = device(&alice).await;
    decide_as(&alice, &laptop, "r-9", answer("a"))
        .await
        .unwrap();
    deliver_due(&alice.node).await.unwrap();

    claim_carols_seat(&alice).await;

    let log = decision_log(&alice.node, None).unwrap();
    let entry = log
        .entries
        .iter()
        .find(|one| one.target == "r-9")
        .expect("the answer is still in the owner's log");
    assert_eq!(
        entry.signer.as_ref().map(|one| one.as_str()),
        Some(laptop.public().device_id().as_str()),
        "the device that signed it is alice's, not the new member's"
    );
    assert_eq!(
        entry.relayed_for.as_ref().map(|one| one.id.as_str()),
        Some("carol"),
        "and it was made for the seat"
    );
    let state = memory.lock().unwrap();
    let applied = state
        .applied
        .iter()
        .find(|one| one.target == "r-9")
        .unwrap();
    assert_eq!(
        (applied.by.as_str(), applied.on_behalf_of.as_deref()),
        ("alice", Some("carol")),
        "the team keeps alice as the one who answered, for carol"
    );
}

#[tokio::test]
async fn the_team_node_takes_a_decision_of_the_hosted_member_only_from_the_key_its_browser_made() {
    let (alice, _) = org_with_a_seat().await;
    let laptop = device(&alice).await;
    claim_carols_seat(&alice).await;

    let node_key: &AccountKey = alice.node.key();
    for (key, byte, whose) in [
        (node_key, 0x91, "the node's account key"),
        (&laptop, 0x92, "the owner's device"),
    ] {
        let refused = accept_envelope(
            &alice.node,
            &id("acme"),
            &id("app"),
            as_carol(&alice, key, "r-8", byte),
        )
        .await
        .unwrap_err();
        assert_eq!(
            refused.kind,
            ErrorKind::NotFound,
            "a decision as carol signed by {whose} is refused like an unknown team: {refused:?}"
        );
    }

    accept_envelope(
        &alice.node,
        &id("acme"),
        &id("app"),
        as_carol(&alice, &phone(), "r-8", 0x93),
    )
    .await
    .expect("the key carol's browser made decides as carol");
}

/// The files under `dir` whose bytes hold any of `needles` in any case, as paths relative to `root`. Each needle is
/// lowercase.
fn files_holding(root: &Path, dir: &Path, needles: &[Vec<u8>]) -> Vec<String> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files_holding(root, &path, needles));
            continue;
        }
        let bytes = std::fs::read(&path).unwrap().to_ascii_lowercase();
        let holds = |needle: &Vec<u8>| bytes.windows(needle.len()).any(|window| window == needle);
        if needles.iter().any(holds) {
            found.push(path.strip_prefix(root).unwrap().display().to_string());
        }
    }
    found
}

#[tokio::test]
async fn after_a_full_claim_the_address_is_only_in_the_record_of_who_signs_in_as_whom() {
    let (alice, _) = org_with_a_seat().await;
    let phone_key = phone();
    claim_carols_seat(&alice).await;
    deliver_due(&alice.node).await.unwrap();
    accept_envelope(
        &alice.node,
        &id("acme"),
        &id("app"),
        as_carol(&alice, &phone_key, "r-8", 0x94),
    )
    .await
    .unwrap();

    let root = alice.data_dir();
    // The address, the address with its `@` escaped in JSON, and its local part with the `@` alone.
    let needles = [
        CAROL.as_bytes().to_vec(),
        b"carol\\u0040example.com".to_vec(),
        b"carol@".to_vec(),
    ];
    let holding = files_holding(&root, &root, &needles);
    assert!(
        !holding.is_empty() && holding.iter().all(|one| one.starts_with("guests/")),
        "the address is in guests/ and nowhere else (the org's versions, the logs, the claims): {holding:?}"
    );
    let definition = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let written = serde_json::to_string(&definition).unwrap();
    assert!(!written.contains("carol@"), "{written}");
}
