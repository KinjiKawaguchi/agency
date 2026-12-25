//! Renaming a device end to end: one of a member's devices signs a change that gives a device a new label, the home node
//! relays it to the root's node, which writes the next version; a rename of a key kept better than the signer's waits for
//! the root's presence like a removal, and a label or a device the rules refuse changes nothing.
mod common;

use agency_core::devices::add_device;
use agency_proto::{AccountKey, Custody, Device, DeviceChange, DeviceOp, Kind, Signed, Timestamp};
use common::{alice, body, get, id, joined_bob, post, Running, T0, TOKEN};
use reqwest::StatusCode;
use serde_json::{json, Value};

async fn send(running: &Running, path: &str, payload: &Value) -> (StatusCode, Value) {
    body(
        post(running, path, payload)
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await
}

async fn devices(running: &Running) -> Value {
    body(get(running, "/api/devices").send().await.unwrap())
        .await
        .1
}

fn change(account: &str, op: DeviceOp) -> DeviceChange {
    DeviceChange {
        org: id("acme"),
        account: id(account),
        op,
        at: Timestamp::parse(T0).unwrap(),
    }
}

fn add(account: &str, label: &str, key: &AccountKey, custody: Custody) -> DeviceChange {
    let device = Device::new(
        key.public().device_id(),
        label.into(),
        key.public(),
        Timestamp::parse(T0).unwrap(),
    )
    .with_custody(custody);
    change(
        account,
        DeviceOp::Add {
            device: Box::new(device),
        },
    )
}

fn rename(account: &str, target: &AccountKey, label: &str) -> DeviceChange {
    change(
        account,
        DeviceOp::Rename {
            device: target.public().device_id(),
            label: label.into(),
        },
    )
}

fn signed_change(change: DeviceChange, key: &AccountKey) -> Value {
    let signer = key.public().device_id();
    json!(Signed::sign(Kind::Device, change, signer, key).unwrap())
}

/// The label the root's copy of the org gives a device of a member.
fn root_label(alice: &Running, account: &str, device: &AccountKey) -> Option<String> {
    let doc = alice.node.store().load_org(&id("acme")).unwrap()?;
    let (_, listed) = doc
        .body
        .device(&id(account), &device.public().device_id())?;
    Some(listed.label.clone())
}

/// Bob's org with a laptop and a phone he added, and the root's node holding both.
async fn bob_with_two_devices() -> (Running, Running, AccountKey, AccountKey) {
    let (alice, memory) = alice().await;
    let bob = joined_bob(&alice).await;
    common::for_bob(&alice, &memory, "r-1");
    let (laptop, phone) = (AccountKey::generate(), AccountKey::generate());
    add_device(&bob.node, "Laptop", &laptop.public(), None)
        .await
        .unwrap();
    let (status, _) = send(
        &bob,
        "/api/devices/changes",
        &signed_change(add("bob", "Browser", &phone, Custody::File), &laptop),
    )
    .await;
    assert_eq!(status, 200);
    (alice, bob, laptop, phone)
}

#[tokio::test]
async fn a_device_is_renamed_through_the_roots_node_and_only_its_label_changes() {
    let (alice, bob, laptop, phone) = bob_with_two_devices().await;
    let before = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let (status, result) = send(
        &bob,
        "/api/devices/changes",
        &signed_change(rename("bob", &phone, "Kitchen tablet"), &laptop),
    )
    .await;
    assert_eq!(
        (status, result["outcome"].as_str()),
        (StatusCode::OK, Some("delivered")),
        "{result}"
    );
    assert_eq!(
        root_label(&alice, "bob", &phone).as_deref(),
        Some("Kitchen tablet")
    );
    let after = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    assert_eq!(
        after.body.version,
        before.body.version + 1,
        "one new version"
    );
    let mut expected = before.body.clone();
    let renamed = expected
        .people
        .iter_mut()
        .find(|person| person.account == id("bob"))
        .and_then(|person| {
            person
                .devices
                .iter_mut()
                .find(|d| d.public_key == phone.public())
        })
        .unwrap();
    renamed.label = "Kitchen tablet".into();
    assert_eq!(
        after.body.people, expected.people,
        "no other field of any member changed"
    );
    assert_eq!(after.body.revoked, before.body.revoked);
    let listed = devices(&bob).await;
    let labels: Vec<&str> = listed["orgs"][0]["devices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|device| device["label"].as_str().unwrap())
        .collect();
    assert_eq!(
        labels,
        ["Laptop", "Kitchen tablet"],
        "the home node lists the new label"
    );
}

#[tokio::test]
async fn a_rename_the_rules_refuse_changes_nothing() {
    let (alice, bob, laptop, phone) = bob_with_two_devices().await;
    let version = alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
        .version;
    for label in [
        "",
        &"x".repeat(81),
        "tab\there",
        "zero\u{200b}width",
        "Browser",
    ] {
        let (status, _) = send(
            &bob,
            "/api/devices/changes",
            &signed_change(rename("bob", &phone, label), &laptop),
        )
        .await;
        assert_eq!(status, 400, "{label:?}");
    }
    let stranger = AccountKey::generate();
    let (status, _) = send(
        &bob,
        "/api/devices/changes",
        &signed_change(rename("bob", &stranger, "Mine"), &laptop),
    )
    .await;
    assert_eq!(status, 400, "a device nobody lists");
    let (status, _) = send(
        &bob,
        "/api/devices/changes",
        &signed_change(rename("bob", &phone, "Mine"), &stranger),
    )
    .await;
    assert!(
        status.is_client_error(),
        "a key nobody lists signs nothing: {status}"
    );
    assert_eq!(
        alice
            .node
            .store()
            .load_org(&id("acme"))
            .unwrap()
            .unwrap()
            .body
            .version,
        version,
        "no version was written"
    );
    assert_eq!(
        root_label(&alice, "bob", &phone).as_deref(),
        Some("Browser")
    );
}

#[tokio::test]
async fn a_member_cannot_rename_a_device_of_another_member() {
    let (alice, bob, laptop, _) = bob_with_two_devices().await;
    let alice_cli = AccountKey::generate();
    add_device(&alice.node, "CLI", &alice_cli.public(), None)
        .await
        .unwrap();
    let version = alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
        .version;
    // bob's laptop names alice's device, in a change for bob and in one for alice
    for account in ["bob", "alice"] {
        let (status, _) = send(
            &bob,
            "/api/devices/changes",
            &signed_change(rename(account, &alice_cli, "Bob's now"), &laptop),
        )
        .await;
        assert!(status.is_client_error(), "{account}: {status}");
    }
    assert_eq!(
        alice
            .node
            .store()
            .load_org(&id("acme"))
            .unwrap()
            .unwrap()
            .body
            .version,
        version
    );
    assert_eq!(
        root_label(&alice, "alice", &alice_cli).as_deref(),
        Some("CLI")
    );
}

#[tokio::test]
async fn a_rename_of_a_phone_by_a_browser_waits_for_the_root_and_a_browser_renames_itself_at_once()
{
    let (alice, _) = alice().await;
    let (phone, browser) = (AccountKey::generate(), AccountKey::generate());
    agency_core::devices::add_device_kept(
        &alice.node,
        "iPhone",
        &phone.public(),
        Some(Custody::Hardware),
        None,
    )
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
    let (status, _) = send(
        &alice,
        "/api/devices/changes",
        &signed_change(add("alice", "Browser", &browser, Custody::Browser), &phone),
    )
    .await;
    assert_eq!(status, 200, "the phone adds a browser at once");

    // the browser renames itself: no presence
    let (status, result) = send(
        &alice,
        "/api/devices/changes",
        &signed_change(rename("alice", &browser, "Desk browser"), &browser),
    )
    .await;
    assert_eq!(
        (status, result["outcome"].as_str()),
        (StatusCode::OK, Some("applied")),
        "{result}"
    );
    assert_eq!(
        root_label(&alice, "alice", &browser).as_deref(),
        Some("Desk browser")
    );

    // the browser renames the phone: held for the root
    let (status, result) = send(
        &alice,
        "/api/devices/changes",
        &signed_change(rename("alice", &phone, "Mine"), &browser),
    )
    .await;
    assert_eq!(
        (status, result["outcome"].as_str()),
        (StatusCode::OK, Some("pending")),
        "{result}"
    );
    assert_eq!(
        root_label(&alice, "alice", &phone).as_deref(),
        Some("iPhone"),
        "not yet"
    );
    let held = agency_core::pending_root::waiting(&alice.node).unwrap();
    assert_eq!(held.len(), 1);
    assert!(
        held[0].what().contains("rename device") && held[0].what().contains("Mine"),
        "{}",
        held[0].what()
    );
    let current = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    assert!(
        held[0]
            .named(&current.body)
            .contains(&phone.public().pairing_code()),
        "the prompt names the key it renames by its pairing code: {}",
        held[0].named(&current.body)
    );
    let on_the_desk = held[0].as_ref_for_desk();
    assert_eq!(
        (
            on_the_desk.kind,
            on_the_desk.label.as_deref(),
            on_the_desk.device.as_ref()
        ),
        (
            agency_proto::root_change::RootChangeKind::RenameDevice,
            Some("Mine"),
            Some(&phone.public().device_id())
        )
    );
    let ids: Vec<String> = held.into_iter().map(|one| one.id).collect();
    alice.root_keys.ask_presence(true);
    agency_core::pending_root::sign_held(&alice.node, &id("acme"), &ids)
        .await
        .unwrap();
    alice.root_keys.ask_presence(false);
    assert_eq!(root_label(&alice, "alice", &phone).as_deref(), Some("Mine"));
    // the phone renames the browser: its key is kept better, so no presence
    let (status, result) = send(
        &alice,
        "/api/devices/changes",
        &signed_change(rename("alice", &browser, "Study browser"), &phone),
    )
    .await;
    assert_eq!(
        (status, result["outcome"].as_str()),
        (StatusCode::OK, Some("applied")),
        "{result}"
    );
}
