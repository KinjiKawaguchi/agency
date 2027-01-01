//! The vectors of an owner device's approval of a held change (`held_approval`): the newest version, the held change as
//! the root's node gives it, its canonical text and digest (what a device computes from the fields it shows), the
//! approval's canonical text and signed text, and its signature by a browser's Ed25519 key and by a phone's P-256 key.
//! Kotlin, Swift and the web compute the same text and digest from the same fields, and sign the same bytes.
use super::device_vectors::p256_key;
use super::{genesis, successor};
use agency_proto::canonical::canonical_of;
use agency_proto::held_approval::{
    check_held_approval, held_approval_signing_text, held_change_digest, held_change_text,
    HeldApproval,
};
use agency_proto::org::SignedOrg;
use agency_proto::root_change::{RootChangeKind, RootChangeRef};
use agency_proto::{AccountKey, Custody, Device, Id, Kind, Signed, Timestamp};
use base64::Engine;

const MADE: &str = "2026-12-17T12:00:00Z";
const ENDS: &str = "2026-12-17T12:10:00Z";

/// The org's owner, alice, with a browser (Ed25519, seed 9) and a phone (P-256, byte 0x0b).
fn newest(root: &AccountKey) -> (SignedOrg, Device, Device) {
    let browser_key = AccountKey::from_seed([9u8; 32]).public();
    let (_, phone_key) = p256_key(0x0b);
    let added = Timestamp::parse(MADE).unwrap();
    let browser = Device::new(
        browser_key.device_id(),
        "Browser".into(),
        browser_key,
        added.clone(),
    )
    .with_custody(Custody::Browser);
    let phone = Device::new(phone_key.device_id(), "Phone".into(), phone_key, added)
        .with_custody(Custody::Hardware);
    let devices = vec![browser.clone(), phone.clone()];
    let newest = successor(&genesis(root), root, |body| {
        body.people[0].devices = devices;
    });
    (newest, browser, phone)
}

/// A held change as `/api/me` gives it: a target taken off a unit, which a browser may approve.
fn held(newest: &SignedOrg) -> RootChangeRef {
    let id = |raw: &str| Id::parse(raw).unwrap();
    RootChangeRef {
        id: "q3K9vW2mXa7bC4dE6fG8hJ0kL1nP5rS7tU9wY2zA4bC".into(),
        org: newest.body.org.clone(),
        kind: RootChangeKind::ClearTarget,
        member: newest.body.root.account.clone(),
        label: None,
        device: None,
        key: None,
        key_custody: None,
        team: None,
        epic: None,
        kpi: Some(id("activation")),
        replaces: None,
        unit: Some(id("app")),
        value: None,
        by: None,
        weekly_budget_usd: None,
        after: None,
        changes: vec![],
        change_details: None,
        custody: None,
        new_kpi: None,
        what: "take the target for \"Activation\" off unit \"App\"".into(),
        received_at: MADE.into(),
    }
}

fn approval(newest: &SignedOrg, held: &RootChangeRef, device: &Device) -> HeldApproval {
    HeldApproval {
        org: newest.body.org.clone(),
        root: newest.body.root.public_key.clone(),
        account: newest.body.root.account.clone(),
        device: device.id.clone(),
        handle: held.id.clone(),
        change: held_change_digest(held).unwrap(),
        after: newest.body.version,
        after_digest: newest.digest(),
        once: "00112233445566778899aabbccddeeff".into(),
        at: Timestamp::parse(MADE).unwrap(),
        ends: Timestamp::parse(ENDS).unwrap(),
    }
}

/// One approval: its canonical text, the exact bytes signed (as UTF-8), the signer and the signature, checked by the
/// production function against the newest and the held change before it is written.
fn entry(
    newest: &SignedOrg,
    held: &RootChangeRef,
    signed: &Signed<HeldApproval>,
    key: &agency_proto::PublicKey,
) -> serde_json::Value {
    let now = agency_proto::clock::parse("2026-12-17T12:01:00Z").unwrap();
    let approver = check_held_approval(newest, held, signed, now).unwrap();
    assert_eq!(&approver.public_key, key);
    for other in [Kind::RootApproval, Kind::Envelope, Kind::Device] {
        assert!(
            !signed.verify(other, key),
            "a held approval is no {other:?}"
        );
    }
    serde_json::json!({
        "canonical": canonical_of(&signed.body).unwrap(),
        "signingText": String::from_utf8(held_approval_signing_text(&signed.body).unwrap()).unwrap(),
        "signer": signed.signer,
        "publicKey": key.encoded(),
        "signature": signed.signature,
    })
}

pub fn held_approval_vectors(root: &AccountKey) -> serde_json::Value {
    let (newest, browser, phone) = newest(root);
    let held = held(&newest);
    let browser_key = AccountKey::from_seed([9u8; 32]);
    let by_browser = Signed::sign(
        Kind::HeldApproval,
        approval(&newest, &held, &browser),
        browser.id.clone(),
        &browser_key,
    )
    .unwrap();
    let by_phone = approval(&newest, &held, &phone);
    let (phone_key, _) = p256_key(0x0b);
    let text = held_approval_signing_text(&by_phone).unwrap();
    let signature: p256::ecdsa::Signature =
        p256::ecdsa::signature::Signer::<p256::ecdsa::Signature>::sign(&phone_key, &text)
            .normalize_s();
    let signature = base64::engine::general_purpose::STANDARD.encode(signature.to_bytes());
    let by_phone = Signed::completed(
        Kind::HeldApproval,
        by_phone,
        phone.id.clone(),
        signature,
        &phone.public_key,
    )
    .unwrap();
    serde_json::json!({
        "newest": { "canonical": canonical_of(&newest.body).unwrap(), "digest": newest.digest(), "signature": newest.signature },
        "held": serde_json::to_value(&held).unwrap(),
        "change": { "canonical": held_change_text(&held).unwrap(), "digest": held_change_digest(&held).unwrap() },
        "browser": entry(&newest, &held, &by_browser, &browser.public_key),
        "phone": entry(&newest, &held, &by_phone, &phone.public_key),
    })
}
