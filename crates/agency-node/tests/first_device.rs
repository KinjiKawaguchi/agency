//! A person's first device in an org, approved from a hardware device they have in another org whose root key is on
//! the same node (agency#2736): the home node signs the add with the account key, and the org's root holds it for its
//! presence when the new key is held apart from files. A browser never approves, nor a device of an org whose root key
//! is elsewhere, nor an approval for an org where the account has a device already.
mod common;

use agency_core::devices::{
    add_requested_device, approve_first_device, pending_requests, request_device, Added,
};
use agency_core::{orgs, pending_root, ErrorKind};
use agency_proto::client::{DeviceChangeOutcome, DeviceRequestInput};
use agency_proto::{AccountKey, Custody, Device, DeviceChange, DeviceOp, Kind, Signed, Timestamp};
use common::access::{access_token, PUBLIC_HOST};
use common::guests::{with_guest_and_runtime, CAROL};
use common::{id, Running, TOKEN};
use serde_json::Value;

const OWNER: &str = "alice@example.com";

/// Adds `key` to acme as `custody`, signed by `by` (the account key when none), and signs what the root holds.
async fn add_to_acme(alice: &Running, key: &AccountKey, custody: Custody, by: Option<&AccountKey>) {
    let signed = approval(
        alice,
        "acme",
        key,
        Some(custody),
        by.unwrap_or(alice.node.key()),
        by.is_some(),
    );
    agency_core::devices::submit_device_change(&alice.node, signed)
        .await
        .unwrap();
    sign_held(alice, "acme").await;
}

async fn sign_held(alice: &Running, org: &str) {
    let held: Vec<String> = pending_root::waiting(&alice.node)
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect();
    alice.root_keys.ask_presence(true);
    pending_root::sign_held(&alice.node, &id(org), &held)
        .await
        .unwrap();
    alice.root_keys.ask_presence(false);
}

/// An add of `key` to `org` for alice, signed by `by`: as one of her devices when `as_device`, else as her account.
fn approval(
    alice: &Running,
    org: &str,
    key: &AccountKey,
    custody: Option<Custody>,
    by: &AccountKey,
    as_device: bool,
) -> Signed<DeviceChange> {
    let now = Timestamp::parse(&alice.node.now_text()).unwrap();
    // A label of the approval's own: the device added takes the request's.
    let device = Device::new(
        key.public().device_id(),
        "As approved".into(),
        key.public(),
        now.clone(),
    );
    let device = custody.map_or(device.clone(), |custody| device.with_custody(custody));
    let change = DeviceChange {
        org: id(org),
        account: id("alice"),
        op: DeviceOp::Add {
            device: Box::new(device),
        },
        at: now,
    };
    let signer = if as_device {
        by.public().device_id()
    } else {
        id("alice")
    };
    Signed::sign(Kind::Device, change, signer, by).unwrap()
}

/// Alice's node with her phone (hardware) and a browser in acme, a second org `beta` whose root key is on the same node
/// and where she has no device, and a laptop browser asking to be added.
async fn ready() -> (Running, AccountKey, AccountKey, AccountKey) {
    let (alice, _, _) = with_guest_and_runtime().await;
    let (phone, browser, laptop) = (
        AccountKey::generate(),
        AccountKey::generate(),
        AccountKey::generate(),
    );
    add_to_acme(&alice, &phone, Custody::Hardware, None).await;
    add_to_acme(&alice, &browser, Custody::Browser, Some(&phone)).await;
    orgs::create(&alice.node, id("beta"), "Beta".into()).unwrap();
    let input = DeviceRequestInput {
        label: "Laptop".into(),
        public_key: laptop.public(),
        custody: Some(Custody::Browser),
    };
    request_device(&alice.node, input).unwrap();
    (alice, phone, browser, laptop)
}

fn devices_in(alice: &Running, org: &str) -> Vec<Device> {
    let doc = alice.node.store().load_org(&id(org)).unwrap().unwrap();
    doc.body.member(&id("alice")).unwrap().devices.clone()
}

#[tokio::test]
async fn the_phone_in_acme_approves_the_first_device_in_beta_and_the_root_holds_it_for_presence() {
    let (alice, phone, _, laptop) = ready().await;
    let answer = approve_first_device(
        &alice.node,
        approval(
            &alice,
            "beta",
            &laptop,
            Some(Custody::Browser),
            &phone,
            true,
        ),
    )
    .await
    .unwrap();
    assert_eq!(answer.outcome, DeviceChangeOutcome::Pending, "{answer:?}");
    assert!(
        devices_in(&alice, "beta").is_empty(),
        "held for the root's presence"
    );
    sign_held(&alice, "beta").await;
    let added = devices_in(&alice, "beta");
    assert_eq!(added.len(), 1, "{added:?}");
    assert_eq!(added[0].public_key, laptop.public());
    assert_eq!(added[0].custody, Some(Custody::Browser));
    assert_eq!(added[0].label, "Laptop", "the request's label");
}

#[tokio::test]
async fn a_key_that_is_a_device_in_acme_is_asked_for_and_added_to_beta_by_the_terminal_leaving_acme_as_it_is(
) {
    let (alice, phone, _, _) = ready().await;
    let tablet = AccountKey::generate();
    // The tablet is a device in acme already (a file key, added by the phone), and the account has no device in beta.
    add_to_acme(&alice, &tablet, Custody::File, Some(&phone)).await;
    let acme_before = devices_in(&alice, "acme");
    let input = DeviceRequestInput {
        label: "Tablet".into(),
        public_key: tablet.public(),
        custody: Some(Custody::File),
    };
    // The node takes the request for a key that is a device in one org, and it waits: it is not in every org.
    let request = request_device(&alice.node, input).unwrap();
    assert!(
        pending_requests(&alice.node)
            .unwrap()
            .iter()
            .any(|one| one.public_key == tablet.public()),
        "still waiting for beta"
    );

    // The terminal adds it where the account has no device, and leaves acme as it is.
    let added = add_requested_device(&alice.node, &request, None)
        .await
        .unwrap();
    let outcome = |org: &str| &added.iter().find(|(name, _)| name == &id(org)).unwrap().1;
    assert!(
        matches!(outcome("acme"), Added::NeedsDevice),
        "an org that has a device is approved from it: {added:?}"
    );
    assert!(
        matches!(outcome("beta"), Added::Done(result) if result.outcome == DeviceChangeOutcome::Applied),
        "{added:?}"
    );
    assert_eq!(devices_in(&alice, "acme"), acme_before, "acme is as it was");
    let in_beta = devices_in(&alice, "beta");
    assert_eq!(in_beta.len(), 1, "{in_beta:?}");
    assert_eq!(in_beta[0].public_key, tablet.public());
    assert_eq!(in_beta[0].label, "Tablet", "the request's label");
    assert_eq!(
        in_beta[0].custody,
        Some(Custody::File),
        "the request's custody"
    );
    assert!(
        !pending_requests(&alice.node)
            .unwrap()
            .iter()
            .any(|one| one.public_key == tablet.public()),
        "a key that is a device in every org stops waiting"
    );
}

#[tokio::test]
async fn a_browser_never_approves_a_first_device() {
    let (alice, _, browser, laptop) = ready().await;
    let error = approve_first_device(
        &alice.node,
        approval(
            &alice,
            "beta",
            &laptop,
            Some(Custody::Browser),
            &browser,
            true,
        ),
    )
    .await
    .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Forbidden, "{error:?}");
    assert!(pending_root::waiting(&alice.node).unwrap().is_empty());
    assert!(devices_in(&alice, "beta").is_empty());
}

#[tokio::test]
async fn a_device_of_an_org_whose_root_key_is_elsewhere_never_approves() {
    let (alice, phone, _, laptop) = ready().await;
    let mut elsewhere = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    elsewhere.body.root.public_key = AccountKey::generate().public();
    alice.replace_kept_version(&elsewhere);
    let error = approve_first_device(
        &alice.node,
        approval(
            &alice,
            "beta",
            &laptop,
            Some(Custody::Browser),
            &phone,
            true,
        ),
    )
    .await
    .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Forbidden, "{error:?}");
    assert!(devices_in(&alice, "beta").is_empty());
}

/// A keychain that cannot answer counts as not holding a root key: a locked one, with the approver's org rooted
/// elsewhere, is refused, as it is when unlocked.
#[tokio::test]
async fn a_locked_keychain_never_stands_for_a_root_key_held_elsewhere() {
    let (alice, phone, _, laptop) = ready().await;
    let mut elsewhere = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    elsewhere.body.root.public_key = AccountKey::generate().public();
    alice.replace_kept_version(&elsewhere);
    alice.root_keys.lock(true);
    let error = approve_first_device(
        &alice.node,
        approval(
            &alice,
            "beta",
            &laptop,
            Some(Custody::Browser),
            &phone,
            true,
        ),
    )
    .await
    .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Forbidden, "{error:?}");
    assert!(pending_root::waiting(&alice.node).unwrap().is_empty());
    assert!(devices_in(&alice, "beta").is_empty());
}

/// An org whose root is another account is not this account's, even with its root key on this node.
#[tokio::test]
async fn a_device_of_an_org_rooted_by_another_account_never_approves() {
    let (alice, phone, _, laptop) = ready().await;
    let mut other = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    other.body.root.account = id("bob");
    alice.replace_kept_version(&other);
    let error = approve_first_device(
        &alice.node,
        approval(
            &alice,
            "beta",
            &laptop,
            Some(Custody::Browser),
            &phone,
            true,
        ),
    )
    .await
    .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Forbidden, "{error:?}");
    assert!(devices_in(&alice, "beta").is_empty());
}

#[tokio::test]
async fn an_org_with_a_device_already_is_approved_from_one_of_its_own() {
    let (alice, phone, _, laptop) = ready().await;
    approve_first_device(
        &alice.node,
        approval(
            &alice,
            "beta",
            &laptop,
            Some(Custody::Browser),
            &phone,
            true,
        ),
    )
    .await
    .unwrap();
    sign_held(&alice, "beta").await;
    let other = AccountKey::generate();
    let input = DeviceRequestInput {
        label: "Other".into(),
        public_key: other.public(),
        custody: Some(Custody::Browser),
    };
    request_device(&alice.node, input).unwrap();
    let error = approve_first_device(
        &alice.node,
        approval(&alice, "beta", &other, Some(Custody::Browser), &phone, true),
    )
    .await
    .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
}

#[tokio::test]
async fn a_key_no_request_names_is_not_added() {
    let (alice, phone, _, _) = ready().await;
    let stranger = AccountKey::generate();
    let error = approve_first_device(
        &alice.node,
        approval(
            &alice,
            "beta",
            &stranger,
            Some(Custody::Browser),
            &phone,
            true,
        ),
    )
    .await
    .unwrap_err();
    assert_eq!(error.kind, ErrorKind::BadRequest, "{error:?}");
    assert_eq!(
        error.message,
        "no device of this account waits to be added with this key"
    );
    assert!(pending_root::waiting(&alice.node).unwrap().is_empty());
}

/// Removes `key` from alice's devices in `org`, signed by that device itself, and signs what the root holds.
async fn remove_from(alice: &Running, org: &str, key: &AccountKey) {
    let change = DeviceChange {
        org: id(org),
        account: id("alice"),
        op: DeviceOp::Remove {
            device: key.public().device_id(),
        },
        at: Timestamp::parse(&alice.node.now_text()).unwrap(),
    };
    let signed = Signed::sign(Kind::Device, change, key.public().device_id(), key).unwrap();
    agency_core::devices::submit_device_change(&alice.node, signed)
        .await
        .unwrap();
    if !pending_root::waiting(&alice.node).unwrap().is_empty() {
        sign_held(alice, org).await;
    }
}

/// An approval is taken once: once the device it added is removed, within the approval's hour and with the request
/// still open, the same approval sent again is refused as taken, before the node signs anything for it.
#[tokio::test]
async fn an_approval_is_taken_once_even_after_the_device_it_added_is_removed() {
    let (alice, phone, _, laptop) = ready().await;
    let approved = approval(
        &alice,
        "beta",
        &laptop,
        Some(Custody::Browser),
        &phone,
        true,
    );
    approve_first_device(&alice.node, approved.clone())
        .await
        .unwrap();
    sign_held(&alice, "beta").await;
    assert_eq!(devices_in(&alice, "beta").len(), 1, "added");
    remove_from(&alice, "beta", &laptop).await;
    assert!(devices_in(&alice, "beta").is_empty(), "removed");

    let error = approve_first_device(&alice.node, approved)
        .await
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
    assert!(pending_root::waiting(&alice.node).unwrap().is_empty());
    assert!(
        devices_in(&alice, "beta").is_empty(),
        "the same approval adds nothing"
    );
}

/// The record of approvals taken that cannot be read refuses every approval, so that none passes for one not taken.
#[tokio::test]
async fn an_unreadable_record_of_approvals_taken_refuses_the_approval() {
    let (alice, phone, _, laptop) = ready().await;
    std::fs::write(
        alice.data_dir().join("first-device-approvals.json"),
        "not json",
    )
    .unwrap();
    let approved = approval(
        &alice,
        "beta",
        &laptop,
        Some(Custody::Browser),
        &phone,
        true,
    );
    approve_first_device(&alice.node, approved)
        .await
        .unwrap_err();
    assert!(pending_root::waiting(&alice.node).unwrap().is_empty());
    assert!(devices_in(&alice, "beta").is_empty());
}

/// The check and the record of an approval are made under the device requests' lock: while another holds it (a
/// command of the CLI), the node that serves takes nothing and says to try again, so two copies sent at once are
/// never both taken.
#[tokio::test(flavor = "multi_thread")]
async fn an_approval_is_not_taken_while_another_holds_the_requests_lock() {
    let (alice, phone, _, laptop) = ready().await;
    let held = alice.node.store().lock_device_requests(true).unwrap();
    let approved = approval(
        &alice,
        "beta",
        &laptop,
        Some(Custody::Browser),
        &phone,
        true,
    );
    // A node that waited for the lock would block its thread until the holder lets go: the approval runs on a thread
    // of its own, and the lock is let go after a bounded wait, so that such a node fails the test instead of hanging.
    let (node, copy, runtime) = (
        alice.node.clone(),
        approved.clone(),
        tokio::runtime::Handle::current(),
    );
    let answer =
        tokio::task::spawn_blocking(move || runtime.block_on(approve_first_device(&node, copy)));
    let answer = tokio::time::timeout(std::time::Duration::from_secs(10), answer).await;
    let Ok(answer) = answer else {
        // Lets the waiting approval go on, so that its thread ends.
        drop(held);
        panic!("the node that serves does not wait for the lock");
    };
    let error = answer.unwrap().unwrap_err();
    assert_eq!(error.kind, ErrorKind::Unavailable, "{error:?}");
    assert!(pending_root::waiting(&alice.node).unwrap().is_empty());
    drop(held);
    approve_first_device(&alice.node, approved).await.unwrap();
}

async fn call(running: &Running, email: &str, body: &Value) -> (u16, Value) {
    let response = reqwest::Client::new()
        .post(format!("{}/api/devices/first", running.url()))
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1")
        .header("cf-access-jwt-assertion", access_token(email, |_| {}))
        .header("x-agency-token", TOKEN)
        .json(body)
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

#[tokio::test]
async fn the_route_is_the_owners_alone() {
    let (alice, phone, _, laptop) = ready().await;
    let body = serde_json::to_value(approval(
        &alice,
        "beta",
        &laptop,
        Some(Custody::Browser),
        &phone,
        true,
    ))
    .unwrap();
    let (status, answer) = call(&alice, CAROL, &body).await;
    assert_eq!(status, 403, "a guest: {answer}");
    assert!(pending_root::waiting(&alice.node).unwrap().is_empty());
    let (status, answer) = call(&alice, OWNER, &body).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["outcome"], "pending", "{answer}");
}
