//! A P-256 device key end to end: a phone asks to be added with a key it holds in hardware, the terminal
//! adds it, and its decisions are applied through the Client API like an Ed25519 device's.
mod common;

use agency_core::devices::add_device;
use agency_core::pending_root::{PendingRootChange, RootChange};
use agency_proto::canonical::canonical_of;
use agency_proto::{Device, DeviceChange, DeviceOp, Timestamp};
use agency_proto::{Envelope, EnvelopeId, EnvelopeKind, Kind, Payload, PublicKey, Signed};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use common::{alice, body, id, post, Running, ENVELOPES, T0, TOKEN};
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use reqwest::StatusCode;
use serde_json::{json, Value};

fn phone_key() -> (SigningKey, PublicKey) {
    let key = SigningKey::from_slice(&[0x0b; 32]).unwrap();
    let point = key.verifying_key().to_sec1_point(false);
    let public =
        PublicKey::try_from(format!("p256:{}", STANDARD.encode(point.as_bytes()))).unwrap();
    (key, public)
}

async fn send(running: &Running, path: &str, payload: &Value) -> (StatusCode, Value) {
    let request = post(running, path, payload).header("x-agency-token", TOKEN);
    body(request.send().await.unwrap()).await
}

/// A comment on `target` signed by the phone, as the iOS app signs it.
fn signed_comment(key: &SigningKey, device: &PublicKey, target: &str) -> Signed<Envelope> {
    let body = Envelope {
        id: EnvelopeId::from_bytes([0x0b; 16]),
        kind: EnvelopeKind::Answer,
        org: id("acme"),
        team: id("app"),
        target: target.into(),
        payload: Payload {
            text: "来週にしてください".into(),
            choice: None,
            seen: None,
        },
        account: id("alice"),
        at: T0.into(),
    };
    let message = Kind::Envelope.message(&canonical_of(&body).unwrap());
    let signature: Signature = Signer::<Signature>::sign(key, &message).normalize_s();
    Signed {
        body,
        signer: device.device_id(),
        signature: STANDARD.encode(signature.to_bytes()),
        unit: None,
        sequence: None,
        note: None,
    }
}

#[tokio::test]
async fn a_phone_with_a_p256_key_is_added_and_decides() {
    let (alice, memory) = alice().await;
    let (key, phone) = phone_key();
    let request = json!({ "label": "iPhone", "publicKey": phone.encoded(), "custody": "hardware" });
    let (status, asked) = send(&alice, "/api/devices/requests", &request).await;
    assert_eq!(status, 200, "{asked}");
    assert_eq!(asked["pairingCode"], phone.pairing_code());

    // An iPhone keeps its key in the hardware, so the team takes its answer in words (agency#3526).
    common::hardware_device_with(&alice, "iPhone", &phone).await;

    let mut forged = signed_comment(&key, &phone, "r-1");
    forged.body.payload.text = "Ship it".into();
    let (status, _) = send(&alice, ENVELOPES, &json!({ "envelope": forged })).await;
    assert_eq!(status, 401, "a changed body does not match the signature");

    let envelope = signed_comment(&key, &phone, "r-1");
    let (status, result) = send(&alice, ENVELOPES, &json!({ "envelope": envelope })).await;
    assert_eq!(
        (status, &result["outcome"]),
        (StatusCode::ACCEPTED, &json!("queued")),
        "{result}"
    );
    agency_core::outbox::deliver_due(&alice.node).await.unwrap();
    let applied = memory.lock().unwrap().applied.clone();
    assert_eq!(applied.len(), 1);
    assert_eq!(applied[0].by, id("alice"));
}

/// A device change that adds a tablet to alice's devices, signed by the phone with the low `s` or the high `s`
/// (`n - s`) of the same signature.
fn tablet_added_by_phone(
    alice: &Running,
    key: &SigningKey,
    phone: &PublicKey,
    is_high_s: bool,
) -> Signed<DeviceChange> {
    let tablet = agency_proto::AccountKey::from_seed([0x0c; 32]).public();
    let at = Timestamp::parse(&alice.node.now_text()).unwrap();
    let change = DeviceChange {
        org: id("acme"),
        account: id("alice"),
        op: DeviceOp::Add {
            device: Box::new(Device::new(
                tablet.device_id(),
                "Tablet".into(),
                tablet,
                at.clone(),
            )),
        },
        at,
    };
    let message = Kind::Device.message(&canonical_of(&change).unwrap());
    let low = Signer::<Signature>::sign(key, &message).normalize_s();
    let signature = if is_high_s {
        Signature::from_scalars(low.r(), -*low.s()).unwrap()
    } else {
        low
    };
    Signed {
        body: change,
        signer: phone.device_id(),
        signature: STANDARD.encode(signature.to_bytes()),
        unit: None,
        sequence: None,
        note: None,
    }
}

fn hold(alice: &Running, handle: &str, change: Signed<DeviceChange>) {
    let held = PendingRootChange {
        id: handle.into(),
        org: id("acme"),
        received_at: alice.node.now_text(),
        order: 0,
        change: RootChange::Device {
            change: Box::new(change),
        },
        signed_version: None,
        signing: None,
        approvals: vec![],
    };
    alice.node.store().put_pending_root(&held).unwrap();
}

/// A device change held before the node took only the low `s` (docs/protocol.md, "What a node kept from before"):
/// signed with the high `s`, the root's signature drops it and says why; the same change with the low `s` is signed.
#[tokio::test]
async fn a_held_device_change_signed_with_the_high_s_is_dropped_at_the_roots_signature() {
    let (alice, _) = alice().await;
    let (key, phone) = phone_key();
    add_device(&alice.node, "iPhone", &phone, None)
        .await
        .unwrap();
    let devices = |alice: &Running| {
        alice
            .node
            .store()
            .load_org(&id("acme"))
            .unwrap()
            .unwrap()
            .body
            .member(&id("alice"))
            .unwrap()
            .devices
            .len()
    };
    let before = devices(&alice);

    hold(
        &alice,
        "high",
        tablet_added_by_phone(&alice, &key, &phone, true),
    );
    let run = agency_core::pending_root::sign_held(&alice.node, &id("acme"), &["high".into()])
        .await
        .unwrap();
    assert!(run.signed.is_empty(), "{:?}", run.signed.len());
    assert_eq!(run.dropped.len(), 1);
    assert!(
        run.dropped[0].1.contains("signature"),
        "{}",
        run.dropped[0].1
    );
    assert_eq!(devices(&alice), before, "no tablet");

    hold(
        &alice,
        "low",
        tablet_added_by_phone(&alice, &key, &phone, false),
    );
    let run = agency_core::pending_root::sign_held(&alice.node, &id("acme"), &["low".into()])
        .await
        .unwrap();
    assert_eq!(
        (run.signed.len(), run.dropped.len()),
        (1, 0),
        "{:?}",
        run.dropped
    );
    assert_eq!(devices(&alice), before + 1);
}
