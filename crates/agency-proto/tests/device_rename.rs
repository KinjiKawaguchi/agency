//! Renaming a device (docs/protocol.md, "Devices"): a change that gives one of a person's devices a new label and
//! changes nothing else of it. Each rule has a test that fails when its line goes, and the rule that the label is the
//! only change is checked over generated orgs (`only_the_label_changes`).
use agency_proto::device::{check_device_change, custody_needs_presence};
use agency_proto::{
    AccountKey, Custody, Device, DeviceChange, DeviceOp, Id, Kind, OrgDefinition, Person, Signed,
    Timestamp,
};
use proptest::prelude::*;
mod common;
use common::*;

/// A device of the key made from `seed`, labelled `label`, kept as `custody`.
fn device(seed: u8, label: &str, custody: Custody) -> (AccountKey, Device) {
    let key = AccountKey::from_seed([seed; 32]);
    let device = Device::new(
        key.public().device_id(),
        label.into(),
        key.public(),
        Timestamp::parse(AT).unwrap(),
    )
    .with_custody(custody);
    (key, device)
}

/// Alice's org, her member holding `devices`.
fn org_with(devices: Vec<Device>) -> OrgDefinition {
    let mut body = genesis(&AccountKey::from_seed([7u8; 32])).body;
    body.people[0].devices = devices;
    body
}

fn rename_op(device: &Device, label: &str) -> DeviceOp {
    DeviceOp::Rename {
        device: device.id.clone(),
        label: label.into(),
    }
}

/// A change of `account`'s devices, signed by `signer`.
fn signed_for(
    account: &str,
    op: DeviceOp,
    signer: &Device,
    key: &AccountKey,
) -> Signed<DeviceChange> {
    let body = DeviceChange {
        org: id("acme"),
        account: id(account),
        op,
        at: Timestamp::parse(AT).unwrap(),
    };
    Signed::sign(Kind::Device, body, signer.id.clone(), key).unwrap()
}

fn clock_at(raw: &str) -> time::OffsetDateTime {
    agency_proto::clock::parse(raw).unwrap()
}

fn check(current: &OrgDefinition, signed: &Signed<DeviceChange>) -> Result<OrgDefinition, String> {
    check_device_change(current, signed, clock_at(AT))
}

#[test]
fn a_rename_changes_the_label_and_nothing_else() {
    let (phone_key, phone) = device(1, "iPhone", Custody::Hardware);
    let (_, browser) = device(2, "Browser", Custody::Browser);
    let current = org_with(vec![phone.clone(), browser.clone()]);
    let next = check(
        &current,
        &signed_for(
            "alice",
            rename_op(&browser, "Work laptop"),
            &phone,
            &phone_key,
        ),
    )
    .unwrap();
    let mut expected = current.clone();
    expected.people[0].devices[1].label = "Work laptop".into();
    assert_eq!(next, expected, "only the label of that device differs");
    let renamed = &next.people[0].devices[1];
    assert_eq!(
        (
            &renamed.id,
            &renamed.public_key,
            renamed.custody(),
            &renamed.added_at
        ),
        (
            &browser.id,
            &browser.public_key,
            Custody::Browser,
            &browser.added_at
        ),
        "its id, key, custody and the time it was added stay"
    );
    assert_eq!(
        next.revoked, current.revoked,
        "no key is revoked by a rename"
    );
}

#[test]
fn a_device_renames_itself() {
    let (key, browser) = device(2, "Browser", Custody::Browser);
    let current = org_with(vec![browser.clone()]);
    let signed = signed_for(
        "alice",
        rename_op(&browser, "Kitchen tablet"),
        &browser,
        &key,
    );
    assert_eq!(custody_needs_presence(&current, &signed), None);
    let next = check(&current, &signed).unwrap();
    assert_eq!(next.people[0].devices[0].label, "Kitchen tablet");
}

#[test]
fn a_label_a_device_may_not_have_is_refused() {
    let (key, browser) = device(2, "Browser", Custody::Browser);
    let current = org_with(vec![browser.clone()]);
    let try_label = |label: &str| {
        check(
            &current,
            &signed_for("alice", rename_op(&browser, label), &browser, &key),
        )
    };
    for (label, why) in [
        ("", "empty"),
        (&"a".repeat(81), "81 characters"),
        ("tab\there", "a control character"),
        ("line\nbreak", "a line break"),
        ("name\u{202e}reversed", "a bidirectional control"),
        ("zero\u{200b}width", "a zero-width space"),
        ("Browser", "the label it already has"),
    ] {
        assert!(try_label(label).is_err(), "{why}: {label:?}");
    }
    for label in [&"a".repeat(80), "ブラウザ（仕事用）", "Alice's iPhone 🚀"] {
        assert!(try_label(label).is_ok(), "{label:?}");
    }
}

#[test]
fn a_device_of_another_person_is_refused() {
    let (alice_key, alice_phone) = device(1, "iPhone", Custody::Hardware);
    let (bob_key, bob_phone) = device(3, "Bob's phone", Custody::Hardware);
    let mut current = org_with(vec![alice_phone.clone()]);
    let mut bob = Person::new(
        id("bob"),
        "Bob",
        id("bob"),
        AccountKey::from_seed([8u8; 32]).public(),
    );
    bob.devices = vec![bob_phone.clone()];
    current.people.push(bob);
    // alice names bob's device in a change for herself, and for bob
    let for_herself = signed_for(
        "alice",
        rename_op(&bob_phone, "Mine now"),
        &alice_phone,
        &alice_key,
    );
    assert!(check(&current, &for_herself)
        .unwrap_err()
        .contains("no device"));
    let for_bob = signed_for(
        "bob",
        rename_op(&bob_phone, "Mine now"),
        &alice_phone,
        &alice_key,
    );
    assert!(
        check(&current, &for_bob).is_err(),
        "a device of alice does not sign for bob"
    );
    // and bob's device signs only for bob
    let bob_for_alice = signed_for(
        "alice",
        rename_op(&alice_phone, "Bob's now"),
        &bob_phone,
        &bob_key,
    );
    assert!(check(&current, &bob_for_alice).is_err());
    let bob_for_bob = signed_for(
        "bob",
        rename_op(&bob_phone, "Bob's iPhone"),
        &bob_phone,
        &bob_key,
    );
    assert!(check(&current, &bob_for_bob).is_ok());
}

#[test]
fn only_a_listed_device_is_renamed_and_only_by_a_listed_device() {
    let (key, phone) = device(1, "iPhone", Custody::Hardware);
    let (_, unlisted) = device(4, "Gone", Custody::File);
    let current = org_with(vec![phone.clone()]);
    let unknown = signed_for("alice", rename_op(&unlisted, "Back"), &phone, &key);
    assert!(check(&current, &unknown).unwrap_err().contains("no device"));
    // the account key signs only the first device's add: not a rename, with or without devices
    let account = AccountKey::from_seed([7u8; 32]);
    let by_account = signed_for("alice", rename_op(&phone, "Mine"), &phone, &account);
    assert!(
        check(&current, &by_account).is_err(),
        "signed by the account key under a device's id"
    );
    let empty = org_with(vec![]);
    let as_account = Device::new(
        id("alice"),
        "account".into(),
        account.public(),
        Timestamp::parse(AT).unwrap(),
    );
    let nothing_to_rename = signed_for("alice", rename_op(&phone, "Mine"), &as_account, &account);
    assert!(check(&empty, &nothing_to_rename).is_err());
    // a removed device no longer signs
    let removed = org_with(vec![]);
    let after_removal = signed_for("alice", rename_op(&phone, "Still me"), &phone, &key);
    assert!(check(&removed, &after_removal).is_err());
}

#[test]
fn a_rename_of_a_key_kept_better_than_the_signer_waits_for_the_root() {
    let (_, phone) = device(1, "iPhone", Custody::Hardware);
    let (_, browser) = device(2, "Browser", Custody::Browser);
    let (_, cli) = device(3, "CLI", Custody::File);
    let (_, old) = device(5, "Old", Custody::File);
    let current = org_with(vec![
        phone.clone(),
        browser.clone(),
        cli.clone(),
        old.clone(),
    ]);
    let waits = |signer: &Device, target: &Device| {
        // the signature does not matter to the custody rule: it reads who signed and what is renamed
        let key = AccountKey::from_seed([9u8; 32]);
        custody_needs_presence(
            &current,
            &signed_for("alice", rename_op(target, "New name"), signer, &key),
        )
    };
    assert_eq!(
        waits(&browser, &phone),
        Some("it renames a key kept better than the key that signed it"),
        "a browser does not rename the owner's phone alone"
    );
    assert!(
        waits(&cli, &phone).is_some(),
        "a file does not rename a phone alone"
    );
    assert!(
        waits(&cli, &browser).is_some(),
        "a file does not rename a browser alone"
    );
    assert_eq!(waits(&phone, &browser), None);
    assert_eq!(waits(&phone, &cli), None);
    assert_eq!(waits(&browser, &browser), None, "a browser renames itself");
    assert_eq!(waits(&browser, &cli), None);
    assert_eq!(waits(&cli, &old), None, "a file renames a file");
}

/// The org the property is checked on: alice with `labels.len()` devices, the kept-as of each given.
fn generated_org(devices: &[(String, Custody)]) -> (OrgDefinition, Vec<(AccountKey, Device)>) {
    let pairs: Vec<(AccountKey, Device)> = devices
        .iter()
        .enumerate()
        .map(|(index, (label, custody))| device(20 + index as u8, label, *custody))
        .collect();
    let org = org_with(pairs.iter().map(|(_, device)| device.clone()).collect());
    (org, pairs)
}

fn any_custody() -> impl Strategy<Value = Custody> {
    prop_oneof![
        Just(Custody::Hardware),
        Just(Custody::Browser),
        Just(Custody::File)
    ]
}

/// Labels of every kind a person types: plain ASCII, and any Unicode text (whose control and hidden characters the rule refuses).
fn any_label() -> impl Strategy<Value = String> {
    prop_oneof!["[ -~]{0,90}", "\\PC{0,90}", "[a-z]{1,8}"]
}

proptest! {
    /// For any org, any of its devices as the signer, any of its devices as the target and any label: the rename is
    /// taken exactly when the label is one a node may write and differs from the old one, and then the result is the
    /// org with that one label changed: the same people, the same devices in the same order, each with its id, key,
    /// custody and added-at, the same revoked keys and the same root.
    #[test]
    fn only_the_label_changes(
        devices in prop::collection::vec(("[a-zA-Z]{1,12}", any_custody()), 1..6),
        signer_at in 0usize..6,
        target_at in 0usize..6,
        new_label in any_label(),
    ) {
        let (current, pairs) = generated_org(&devices);
        let (signer_key, signer) = &pairs[signer_at % pairs.len()];
        let (_, target) = &pairs[target_at % pairs.len()];
        let signed = signed_for("alice", rename_op(target, &new_label), signer, signer_key);
        let result = check(&current, &signed);
        let allowed = agency_proto::org::label_ok_to_write(&new_label) && new_label != target.label;
        prop_assert_eq!(result.is_ok(), allowed);
        if let Ok(next) = result {
            let mut expected = current.clone();
            let listed = expected.people[0].devices.iter_mut().find(|one| one.id == target.id).unwrap();
            listed.label = new_label.clone();
            prop_assert_eq!(&next, &expected);
            prop_assert_eq!(&next.revoked, &current.revoked);
            prop_assert_eq!(next.people.len(), current.people.len());
        }
    }

    /// A device's id names the same key before and after a rename, and the signer of the rename is never changed.
    #[test]
    fn a_rename_keeps_every_key_listed(
        devices in prop::collection::vec(("[a-zA-Z]{1,12}", any_custody()), 1..6),
        target_at in 0usize..6,
    ) {
        let (current, pairs) = generated_org(&devices);
        let (key, signer) = &pairs[0];
        let (_, target) = &pairs[target_at % pairs.len()];
        let signed = signed_for("alice", rename_op(target, "A different name"), signer, key);
        if let Ok(next) = check(&current, &signed) {
            let before: Vec<(&Id, &agency_proto::PublicKey)> = current.people[0].devices.iter().map(|d| (&d.id, &d.public_key)).collect();
            let after: Vec<(&Id, &agency_proto::PublicKey)> = next.people[0].devices.iter().map(|d| (&d.id, &d.public_key)).collect();
            prop_assert_eq!(before, after);
        }
    }
}
