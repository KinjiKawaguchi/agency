//! Key custody (docs/protocol.md, "Devices"): a key held apart from files (`hardware`, `browser`) is added or removed
//! without the root's presence only by a change a key held apart signed. A file (the account key, the CLI device) can
//! neither add a "hardware" key that is really a file nor take the owner's phone away, and a device that states no
//! custody counts as a file. Each rule has a test that fails when its line goes.
use agency_proto::device::{check_device_change, custody_needs_presence};
use agency_proto::{
    AccountKey, Custody, Device, DeviceChange, DeviceOp, Kind, OrgDefinition, Signed, Timestamp,
};
mod common;
use common::*;

fn device(seed: u8, custody: Option<Custody>) -> (AccountKey, Device) {
    let key = AccountKey::from_seed([seed; 32]);
    let device = Device::new(
        key.public().device_id(),
        format!("device {seed}"),
        key.public(),
        Timestamp::parse(AT).unwrap(),
    );
    (
        key,
        match custody {
            Some(custody) => device.with_custody(custody),
            None => device,
        },
    )
}

/// Alice's org, her member holding `devices`.
fn org_with(devices: Vec<Device>) -> OrgDefinition {
    let mut body = genesis(&AccountKey::from_seed([7u8; 32])).body;
    body.people[0].devices = devices;
    body
}

fn change(op: DeviceOp, signer: &str, key: &AccountKey) -> Signed<DeviceChange> {
    let body = DeviceChange {
        org: id("acme"),
        account: id("alice"),
        op,
        at: Timestamp::parse(AT).unwrap(),
    };
    Signed::sign(Kind::Device, body, id(signer), key).unwrap()
}

fn add(new: Device, signer: &str, key: &AccountKey) -> Signed<DeviceChange> {
    change(
        DeviceOp::Add {
            device: Box::new(new),
        },
        signer,
        key,
    )
}

fn remove(gone: &Device, signer: &str, key: &AccountKey) -> Signed<DeviceChange> {
    change(
        DeviceOp::Remove {
            device: gone.id.clone(),
        },
        signer,
        key,
    )
}

#[test]
fn the_account_key_adds_a_file_key_at_once_and_a_key_held_apart_only_with_the_roots_presence() {
    let account = AccountKey::from_seed([7u8; 32]);
    let first = org_with(vec![]);
    assert_eq!(
        custody_needs_presence(
            &first,
            &add(device(1, Some(Custody::File)).1, "alice", &account)
        ),
        None
    );
    assert_eq!(
        custody_needs_presence(&first, &add(device(1, None).1, "alice", &account)),
        None
    );
    for custody in [Custody::Hardware, Custody::Browser] {
        assert!(
            custody_needs_presence(&first, &add(device(1, Some(custody)).1, "alice", &account))
                .is_some(),
            "the owner's first phone is held for the root: {custody:?}"
        );
    }
}

#[test]
fn a_file_device_cannot_add_a_key_held_apart_without_the_root() {
    let (cli_key, cli) = device(2, Some(Custody::File));
    let current = org_with(vec![cli.clone()]);
    let signer = cli.id.as_str().to_owned();
    assert!(custody_needs_presence(
        &current,
        &add(device(3, Some(Custody::Hardware)).1, &signer, &cli_key)
    )
    .is_some());
    assert!(custody_needs_presence(
        &current,
        &add(device(3, Some(Custody::Browser)).1, &signer, &cli_key)
    )
    .is_some());
    assert_eq!(
        custody_needs_presence(
            &current,
            &add(device(3, Some(Custody::File)).1, &signer, &cli_key)
        ),
        None
    );
}

#[test]
fn a_device_that_states_no_custody_counts_as_a_file() {
    let (old_key, old) = device(4, None);
    let current = org_with(vec![old.clone()]);
    assert!(custody_needs_presence(
        &current,
        &add(
            device(5, Some(Custody::Hardware)).1,
            old.id.as_str(),
            &old_key
        )
    )
    .is_some());
}

#[test]
fn a_hardware_key_adds_any_key_at_once() {
    let (phone_key, phone) = device(6, Some(Custody::Hardware));
    let current = org_with(vec![phone.clone()]);
    for custody in [Custody::Hardware, Custody::Browser, Custody::File] {
        assert_eq!(
            custody_needs_presence(
                &current,
                &add(device(7, Some(custody)).1, phone.id.as_str(), &phone_key)
            ),
            None
        );
    }
}

#[test]
fn a_file_device_cannot_take_a_key_held_apart_away_without_the_root() {
    let (cli_key, cli) = device(8, Some(Custody::File));
    let (_, phone) = device(9, Some(Custody::Hardware));
    let (_, old) = device(10, None);
    let current = org_with(vec![cli.clone(), phone.clone(), old.clone()]);
    assert!(custody_needs_presence(&current, &remove(&phone, cli.id.as_str(), &cli_key)).is_some());
    assert_eq!(
        custody_needs_presence(&current, &remove(&old, cli.id.as_str(), &cli_key)),
        None,
        "a file removes a file"
    );
}

#[test]
fn a_hardware_key_removes_any_device_at_once() {
    let (phone_key, phone) = device(11, Some(Custody::Hardware));
    let (_, browser) = device(12, Some(Custody::Browser));
    let (_, cli) = device(13, Some(Custody::File));
    let current = org_with(vec![phone.clone(), browser.clone(), cli.clone()]);
    assert_eq!(
        custody_needs_presence(&current, &remove(&browser, phone.id.as_str(), &phone_key)),
        None
    );
    assert_eq!(
        custody_needs_presence(&current, &remove(&cli, phone.id.as_str(), &phone_key)),
        None
    );
}

#[test]
fn no_change_makes_a_listed_key_another_custody() {
    let (phone_key, phone) = device(14, Some(Custody::File));
    let current = org_with(vec![phone.clone()]);
    let again = phone.clone().with_custody(Custody::Hardware);
    let error = check_device_change(
        &current,
        &add(again, phone.id.as_str(), &phone_key),
        clock_at(AT),
    )
    .unwrap_err();
    assert!(
        !error.is_empty(),
        "the key is listed already, so it cannot be added again under any custody"
    );
}

#[test]
fn a_browser_key_adds_browser_and_file_keys_at_once_and_a_hardware_key_only_with_the_root() {
    let (browser_key, browser) = device(15, Some(Custody::Browser));
    let current = org_with(vec![browser.clone()]);
    let signer = browser.id.as_str().to_owned();
    let with = |custody| add(device(16, Some(custody)).1, &signer, &browser_key);
    assert_eq!(
        custody_needs_presence(&current, &with(Custody::Browser)),
        None
    );
    assert_eq!(custody_needs_presence(&current, &with(Custody::File)), None);
    assert!(
        custody_needs_presence(&current, &with(Custody::Hardware)).is_some(),
        "a browser profile the agents' OS user can read must not vouch for a hardware key"
    );
}

#[test]
fn a_browser_key_cannot_take_the_owners_phone_away_without_the_root() {
    let (browser_key, browser) = device(17, Some(Custody::Browser));
    let (_, phone) = device(18, Some(Custody::Hardware));
    let (_, other) = device(19, Some(Custody::Browser));
    let current = org_with(vec![browser.clone(), phone.clone(), other.clone()]);
    let signer = browser.id.as_str().to_owned();
    assert!(custody_needs_presence(&current, &remove(&phone, &signer, &browser_key)).is_some());
    assert_eq!(
        custody_needs_presence(&current, &remove(&other, &signer, &browser_key)),
        None
    );
}

fn clock_at(raw: &str) -> time::OffsetDateTime {
    agency_proto::clock::parse(raw).unwrap()
}

#[test]
fn a_key_nobody_lists_vouches_for_nothing() {
    let stranger = AccountKey::from_seed([20u8; 32]);
    let (_, phone) = device(21, Some(Custody::Hardware));
    let current = org_with(vec![phone.clone()]);
    let unknown = "d-000000000000";
    assert!(
        custody_needs_presence(
            &current,
            &add(device(22, Some(Custody::Hardware)).1, unknown, &stranger)
        )
        .is_some(),
        "a signer neither the account key nor a listed device ranks as a file"
    );
    assert!(custody_needs_presence(&current, &remove(&phone, unknown, &stranger)).is_some());
    let first = org_with(vec![]);
    assert!(custody_needs_presence(
        &first,
        &add(device(22, Some(Custody::Hardware)).1, unknown, &stranger)
    )
    .is_some());
}
