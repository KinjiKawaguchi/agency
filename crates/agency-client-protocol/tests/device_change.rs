mod common;

use agency_client_protocol::{prepare_device_removal, PreparedDeviceChange, ProtocolError};
use agency_proto::org::Root;
use agency_proto::{
    canonical::canonical_of, clock, AccountKey, Device, DeviceChange, DeviceOp, Id, Kind,
    OrgDefinition, Person, PublicKey, Signed, Timestamp,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use common::{text, vectors};
use serde_json::Value;
use std::sync::Arc;

const AT: &str = "2026-11-24T12:00:00Z";

/// The P-256 group order: a signature with `s` above half of it is refused by the protocol.
const P256_ORDER: [u8; 32] = [
    0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xbc, 0xe6, 0xfa, 0xad, 0xa7, 0x17, 0x9e, 0x84, 0xf3, 0xb9, 0xca, 0xc2, 0xfc, 0x63, 0x25, 0x51,
];

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

/// The two pinned removals, with the key each one's signer holds: the Ed25519 device `laptop`
/// (seed 09) and the P-256 device (scalar 0b).
fn pinned() -> Vec<(&'static str, Value, String)> {
    let all = vectors();
    let removal = &all["deviceChangeRemove"];
    vec![
        (
            "ed25519",
            removal["ed25519"].clone(),
            text(&all["device"], "publicKey"),
        ),
        (
            "p256",
            removal["p256"].clone(),
            text(&removal["p256"], "publicKey"),
        ),
    ]
}

/// Prepares the removal a vector pins, from the fields its canonical JSON carries.
fn prepare_pinned(vector: &Value, key: &str) -> Arc<PreparedDeviceChange> {
    let body: Value = serde_json::from_str(&text(vector, "canonical")).unwrap();
    let field = |name: &str| body[name].as_str().unwrap().to_owned();
    assert_eq!(field("op"), "remove");
    prepare_device_removal(
        field("org"),
        field("account"),
        field("device"),
        field("at"),
        text(vector, "signer"),
        key.to_owned(),
    )
    .unwrap()
}

/// `signature` with its `s` replaced by the group order minus `s`: the same signature in its high-s form.
fn high_s(signature: &str) -> String {
    let mut bytes = STANDARD.decode(signature).unwrap();
    let mut borrow = 0i16;
    for index in (0..32).rev() {
        let difference = i16::from(P256_ORDER[index]) - i16::from(bytes[32 + index]) - borrow;
        borrow = i16::from(difference < 0);
        bytes[32 + index] = u8::try_from(difference.rem_euclid(256)).unwrap();
    }
    STANDARD.encode(bytes)
}

#[test]
fn pinned_removals_complete_without_changing_the_signed_fields() {
    for (name, vector, key) in pinned() {
        let prepared = prepare_pinned(&vector, &key);
        assert_eq!(
            prepared.signing_text(),
            text(&vector, "signedText").as_bytes(),
            "{name}"
        );
        assert_eq!(
            prepared.signing_text(),
            format!("agency/v1/device\n{}", text(&vector, "canonical")).as_bytes()
        );
        let document = prepared.completed(text(&vector, "signature")).unwrap();
        let signed: Signed<DeviceChange> = serde_json::from_str(&document).unwrap();
        assert_eq!(
            serde_json::to_value(&signed.body).unwrap(),
            serde_json::from_str::<Value>(&text(&vector, "canonical")).unwrap()
        );
        assert!(matches!(signed.body.op, DeviceOp::Remove { .. }));
        assert_eq!(signed.signer.as_str(), text(&vector, "signer"));
        assert!(signed.unit.is_none() && signed.sequence.is_none() && signed.note.is_none());
        assert!(signed.verify(Kind::Device, &PublicKey::try_from(key).unwrap()));
        assert_eq!(document, canonical_of(&signed).unwrap(), "{name}");
    }
}

/// An org whose person `alice` lists the device `signer` (with `key`) and the device `removed`.
fn org_listing(signer: &str, key: &str, removed: &Id) -> OrgDefinition {
    let at = Timestamp::parse(AT).unwrap();
    let account = AccountKey::from_seed([7; 32]).public();
    let other = AccountKey::from_seed([5; 32]).public();
    let devices = vec![
        Device::new(
            id(signer),
            "Phone".into(),
            PublicKey::try_from(key.to_owned()).unwrap(),
            at.clone(),
        ),
        Device::new(removed.clone(), "Tablet".into(), other, at),
    ];
    OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), account.clone()),
        AT.into(),
    )
    .with_people(vec![Person::new(
        id("alice"),
        "Alice",
        id("alice"),
        account,
    )
    .with_devices(devices)])
}

#[test]
fn the_nodes_verifier_takes_what_the_library_makes_and_removes_the_device() {
    let now = clock::parse(AT).unwrap();
    for (name, vector, key) in pinned() {
        let document = prepare_pinned(&vector, &key)
            .completed(text(&vector, "signature"))
            .unwrap();
        let signed: Signed<DeviceChange> = serde_json::from_str(&document).unwrap();
        let DeviceOp::Remove { device } = signed.body.op.clone() else {
            panic!("{name}: not a removal")
        };
        let current = org_listing(&text(&vector, "signer"), &key, &device);
        let changed = agency_proto::device::check_device_change(&current, &signed, now)
            .unwrap_or_else(|why| panic!("{name}: {why}"));
        assert!(changed.device(&id("alice"), &device).is_none(), "{name}");
        assert!(changed
            .device(&id("alice"), &id(&text(&vector, "signer")))
            .is_some());
    }
}

#[test]
fn a_signature_for_another_field_kind_or_key_never_completes() {
    let (_, vector, key) = pinned().remove(1);
    let body: Value = serde_json::from_str(&text(&vector, "canonical")).unwrap();
    let field = |name: &str| body[name].as_str().unwrap().to_owned();
    let prepare = |org: &str, account: &str, device: &str, at: &str| {
        prepare_device_removal(
            org.into(),
            account.into(),
            device.into(),
            at.into(),
            text(&vector, "signer"),
            key.clone(),
        )
        .unwrap()
    };
    let (org, account, device, at) = (field("org"), field("account"), field("device"), field("at"));
    for changed in [
        prepare("other", &account, &device, &at),
        prepare(&org, "other", &device, &at),
        prepare(&org, &account, "d-000000000000", &at),
        prepare(&org, &account, &device, "2026-11-24T12:00:01Z"),
    ] {
        assert_eq!(
            changed.completed(text(&vector, "signature")),
            Err(ProtocolError::InvalidSignature)
        );
    }
    let prepared = prepare(&org, &account, &device, &at);
    let other_key = AccountKey::from_seed([3; 32]);
    let rename = DeviceChange {
        op: DeviceOp::Rename {
            device: id(&device),
            label: "x".into(),
        },
        ..serde_json::from_value(body.clone()).unwrap()
    };
    for foreign in [
        // The same body under another kind.
        Signed::sign(
            Kind::Envelope,
            serde_json::from_value::<DeviceChange>(body.clone()).unwrap(),
            id("laptop"),
            &other_key,
        )
        .unwrap()
        .signature,
        // Another operation on the same device, and another key's signature over this text.
        Signed::sign(Kind::Device, rename, id("laptop"), &other_key)
            .unwrap()
            .signature,
        other_key.sign(&prepared.signing_text()),
    ] {
        assert_eq!(
            prepared.completed(foreign),
            Err(ProtocolError::InvalidSignature)
        );
    }
}

#[test]
fn a_high_s_p256_signature_never_completes_and_its_low_s_form_does() {
    let (_, vector, key) = pinned().remove(1);
    let prepared = prepare_pinned(&vector, &key);
    let low = text(&vector, "signature");
    let high = high_s(&low);
    assert_ne!(high, low);
    assert_eq!(high_s(&high), low, "the flip is its own inverse");
    assert!(prepared.completed(low).is_ok());
    assert_eq!(
        prepared.completed(high),
        Err(ProtocolError::InvalidSignature)
    );
}

#[test]
fn returned_signing_bytes_are_a_copy_and_bad_signatures_never_complete() {
    let (_, vector, key) = pinned().remove(0);
    let prepared = prepare_pinned(&vector, &key);
    let mut bytes = prepared.signing_text();
    bytes.fill(0);
    assert_ne!(prepared.signing_text(), bytes);
    for signature in [
        String::new(),
        "A".repeat(88),
        "?".repeat(88),
        "x".repeat(1000),
        text(&vector, "signature").trim_end_matches('=').into(),
    ] {
        assert_eq!(
            prepared.completed(signature),
            Err(ProtocolError::InvalidSignature)
        );
    }
    assert!(prepared.completed(text(&vector, "signature")).is_ok());
}

#[test]
fn malformed_fields_are_refused_with_the_error_of_their_kind() {
    let (_, vector, key) = pinned().remove(0);
    let signer = text(&vector, "signer");
    let good = |index: usize| ["acme", "alice", "d-71857d1d2d3d", AT][index].to_owned();
    for (index, junk) in [
        (0, "Acme"),
        (0, ""),
        (1, "ali ce"),
        (2, "-leading"),
        (2, &"d".repeat(41)),
        (3, "2026-11-24T12:00:00+09:00"),
        (3, "2026-11-24"),
        (3, "2026-13-24T12:00:00Z"),
    ] {
        let mut fields = [good(0), good(1), good(2), good(3)];
        fields[index] = junk.to_owned();
        let [org, account, device, at] = fields;
        let result = prepare_device_removal(org, account, device, at, signer.clone(), key.clone());
        assert_eq!(result.err(), Some(ProtocolError::InvalidDeviceChange));
    }
    let prepare = |signer: &str, key: &str| {
        prepare_device_removal(
            good(0),
            good(1),
            good(2),
            good(3),
            signer.into(),
            key.into(),
        )
        .err()
    };
    assert_eq!(prepare("Laptop", &key), Some(ProtocolError::InvalidSigner));
    assert_eq!(prepare("", &key), Some(ProtocolError::InvalidSigner));
    assert_eq!(
        prepare(&signer, "not a key"),
        Some(ProtocolError::InvalidPublicKey)
    );
    assert_eq!(
        prepare(&signer, &"A".repeat(129)),
        Some(ProtocolError::InvalidPublicKey)
    );
}

#[test]
fn a_signer_that_is_not_the_keys_device_id_is_still_prepared() {
    // A device listed under another id stays removable: the node verifies against the key it lists for the signer.
    let (_, vector, key) = pinned().remove(0);
    let prepared = prepare_pinned(&vector, &key);
    let signed: Signed<DeviceChange> =
        serde_json::from_str(&prepared.completed(text(&vector, "signature")).unwrap()).unwrap();
    let derived = PublicKey::try_from(key).unwrap().device_id();
    assert_ne!(signed.signer, derived);
}
