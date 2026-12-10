//! Device keys end to end: a new device asks through the Client API, the terminal adds the first device
//! with the account key, an existing device adds and removes later ones, and only devices sign decisions
//! relayed by the home node. A member's changes travel to the root's node, through the outbox when it
//! sleeps.
mod common;

use agency_core::devices::{add_device, Added, DeviceSigner};
use agency_core::outbox::deliver_due;
use agency_core::signed_decisions::decide_with_device;
use agency_core::views::refresh;
use agency_proto::client::DeviceChangeOutcome;
use agency_proto::{
    AccountKey, Device, DeviceChange, DeviceOp, Envelope, EnvelopeId, EnvelopeKind, Kind, Payload,
    Signed, Timestamp,
};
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

async fn ask_to_add(running: &Running, label: &str, key: &AccountKey) -> Value {
    let (status, request) = send(
        running,
        "/api/devices/requests",
        &json!({ "label": label, "publicKey": key.public().encoded() }),
    )
    .await;
    assert_eq!(status, 200, "{request}");
    request
}

fn envelope(account: &str, target: &str) -> Envelope {
    Envelope {
        id: EnvelopeId::from_bytes(rand_bytes(target)),
        kind: EnvelopeKind::Answer,
        org: id("acme"),
        team: id("app"),
        target: target.into(),
        payload: Payload {
            text: String::new(),
            choice: Some("a".into()),
        },
        account: id(account),
        at: T0.into(),
    }
}

/// Distinct envelope ids per target, without randomness.
fn rand_bytes(seed: &str) -> [u8; 16] {
    let mut bytes = [0u8; 16];
    for (index, byte) in seed.bytes().enumerate() {
        bytes[index % 16] ^= byte;
    }
    bytes
}

fn signed_by(body: Envelope, key: &AccountKey) -> Value {
    let signer = key.public().device_id();
    let signed = Signed::sign(Kind::Envelope, body, signer, key).unwrap();
    json!({ "envelope": signed, "title": "Make a key?" })
}

fn change(account: &str, op: DeviceOp) -> DeviceChange {
    DeviceChange {
        org: id("acme"),
        account: id(account),
        op,
        at: Timestamp::parse(T0).unwrap(),
    }
}

fn add(account: &str, label: &str, key: &AccountKey) -> DeviceChange {
    let device = Device::new(
        key.public().device_id(),
        label.into(),
        key.public(),
        Timestamp::parse(T0).unwrap(),
    );
    change(
        account,
        DeviceOp::Add {
            device: Box::new(device),
        },
    )
}

fn signed_change(change: DeviceChange, key: &AccountKey) -> Value {
    let signer = key.public().device_id();
    json!(Signed::sign(Kind::Device, change, signer, key).unwrap())
}

#[tokio::test]
async fn the_terminal_adds_the_first_device_and_only_devices_decide() {
    let (alice, memory) = alice().await;
    let phone = AccountKey::generate();
    let request = ask_to_add(&alice, "Phone", &phone).await;
    assert_eq!(request["pairingCode"], phone.public().pairing_code());
    assert_eq!(request["deviceId"], phone.public().device_id().to_string());
    let listed = devices(&alice).await;
    assert_eq!(listed["requests"][0]["label"], "Phone");
    assert_eq!(listed["orgs"][0]["devices"], json!([]));

    let added = add_device(&alice.node, "Phone", &phone.public(), None).await.unwrap();
    assert!(matches!(
        &added[..],
        [(org, Added::Done(result))] if org == &id("acme") && result.outcome == DeviceChangeOutcome::Applied
    ));
    let listed = devices(&alice).await;
    assert_eq!(listed["orgs"][0]["devices"][0]["label"], "Phone");
    assert_eq!(
        listed["requests"],
        json!([]),
        "an added device stops waiting"
    );

    let again = add_device(
        &alice.node,
        "Tablet",
        &AccountKey::generate().public(),
        None,
    )
    .await.unwrap();
    assert!(
        matches!(&again[..], [(_, Added::NeedsDevice)]),
        "the account key adds only the first device"
    );

    let path = "/api/orgs/acme/teams/app/envelopes";
    let (status, result) = send(&alice, path, &signed_by(envelope("alice", "r-1"), &phone)).await;
    assert_eq!(
        (status, result["outcome"].as_str()),
        (StatusCode::ACCEPTED, Some("queued"))
    );
    agency_core::outbox::deliver_due(&alice.node).await.unwrap();
    assert_eq!(memory.lock().unwrap().applied[0].by, id("alice"));
    let log = body(get(&alice, "/api/decisions").send().await.unwrap())
        .await
        .1;
    assert_eq!(log["entries"][0]["title"], "Make a key?");

    let by_account = Signed::sign(
        Kind::Envelope,
        envelope("alice", "r-1"),
        id("alice"),
        alice.node.key(),
    )
    .unwrap();
    let (status, refused) = send(&alice, path, &json!({ "envelope": by_account })).await;
    assert_eq!(
        status, 401,
        "the node's account key does not sign a relayed decision"
    );
    assert_eq!(refused["code"], "deviceNotListed", "{refused}");
    let stranger = AccountKey::generate();
    let (status, refused) = send(
        &alice,
        path,
        &signed_by(envelope("alice", "r-1"), &stranger),
    )
    .await;
    assert_eq!(status, 401, "a device that was never added");
    assert_eq!(refused["code"], "deviceNotListed", "{refused}");
    let (status, _) = send(&alice, path, &signed_by(envelope("bob", "r-1"), &phone)).await;
    assert_eq!(
        status, 403,
        "the node relays only its own account's decisions"
    );
    let (status, _) = send(
        &alice,
        "/api/orgs/acme/teams/other/envelopes",
        &signed_by(envelope("alice", "r-1"), &phone),
    )
    .await;
    assert_eq!(status, 400, "an envelope for another team than its path");
    let (status, _) = send(
        &alice,
        "/api/devices/changes",
        &signed_change(add("bob", "Phone", &AccountKey::generate()), &phone),
    )
    .await;
    assert_eq!(
        status, 403,
        "the node relays only its own account's device changes"
    );
    assert_eq!(memory.lock().unwrap().applied.len(), 1);
}

#[tokio::test]
async fn the_cli_device_decides_only_once_added() {
    let (alice, memory) = alice().await;
    let cli = AccountKey::generate();
    let cli_id = cli.public().device_id();
    let (org, team) = (id("acme"), id("app"));
    let decide = || {
        decide_with_device(
            &alice.node,
            DeviceSigner {
                id: &cli_id,
                key: &cli,
            },
            &org,
            &team,
            EnvelopeKind::Answer,
            "r-1".into(),
            Payload {
                text: "Go".into(),
                choice: None,
            },
        )
    };
    assert_eq!(
        decide().await.unwrap_err().kind,
        agency_core::ErrorKind::Unauthorized
    );
    add_device(&alice.node, "CLI", &cli.public(), None).await.unwrap();
    decide().await.unwrap();
    assert_eq!(memory.lock().unwrap().applied[0].payload.text, "Go");

    let phone = AccountKey::generate();
    let stranger = AccountKey::generate();
    let stranger_id = cli_id.clone();
    let not_added = DeviceSigner {
        id: &stranger_id,
        key: &stranger,
    };
    let refused = add_device(&alice.node, "Phone", &phone.public(), Some(&not_added)).await.unwrap();
    assert!(
        matches!(&refused[..], [(_, Added::NeedsDevice)]),
        "only a CLI device that was added signs later adds"
    );
    let signer = DeviceSigner {
        id: &cli_id,
        key: &cli,
    };
    let added = add_device(&alice.node, "Phone", &phone.public(), Some(&signer)).await.unwrap();
    assert!(matches!(&added[..], [(_, Added::Done(_))]), "{added:?}");
    let doc = alice.node.store().load_org(&org).unwrap().unwrap();
    assert!(doc
        .body
        .device(&id("alice"), &phone.public().device_id())
        .is_some());
}

#[tokio::test]
async fn a_members_devices_are_added_and_removed_through_the_roots_node() {
    let (alice, memory) = alice().await;
    let bob = joined_bob(&alice).await;
    common::for_bob(&alice, &memory, "r-1");
    let (laptop, phone) = (AccountKey::generate(), AccountKey::generate());

    let added = add_device(&bob.node, "Laptop", &laptop.public(), None).await.unwrap();
    assert!(matches!(
        &added[..],
        [(_, Added::Done(result))] if result.outcome == DeviceChangeOutcome::Delivered
    ));
    let root_copy = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    assert!(root_copy
        .body
        .device(&id("bob"), &laptop.public().device_id())
        .is_some());

    ask_to_add(&bob, "Phone", &phone).await;
    let by_account = json!(Signed::sign(
        Kind::Device,
        add("bob", "Phone", &phone),
        id("bob"),
        bob.node.key()
    )
    .unwrap());
    let (status, _) = send(&bob, "/api/devices/changes", &by_account).await;
    assert_eq!(status, 400, "the account key cannot add a second device");
    let (status, result) = send(
        &bob,
        "/api/devices/changes",
        &signed_change(add("bob", "Phone", &phone), &laptop),
    )
    .await;
    assert_eq!(
        (status, result["outcome"].as_str()),
        (StatusCode::OK, Some("delivered"))
    );
    assert_eq!(
        devices(&bob).await["orgs"][0]["devices"][1]["label"],
        "Phone"
    );

    let path = "/api/orgs/acme/teams/app/envelopes";
    let (status, result) = send(&bob, path, &signed_by(envelope("bob", "r-1"), &phone)).await;
    assert_eq!(
        (status, result["outcome"].as_str()),
        (StatusCode::ACCEPTED, Some("queued"))
    );
    agency_core::outbox::deliver_due(&bob.node).await.unwrap();
    assert_eq!(
        memory.lock().unwrap().applied[0].by,
        id("bob"),
        "applied as bob by alice's node"
    );

    let lost = change(
        "bob",
        DeviceOp::Remove {
            device: phone.public().device_id(),
        },
    );
    let (status, _) = send(&bob, "/api/devices/changes", &signed_change(lost, &laptop)).await;
    assert_eq!(status, 200);
    let (status, _) = send(&bob, path, &signed_by(envelope("bob", "r-2"), &phone)).await;
    assert_eq!(status, 401, "a removed device no longer decides");
    let delivered = Signed::sign(
        Kind::Envelope,
        envelope("bob", "r-3"),
        phone.public().device_id(),
        &phone,
    )
    .unwrap();
    let direct = reqwest::Client::new()
        .post(format!("{}/fed/v1/teams/acme/app/envelopes", alice.url()))
        .json(&delivered)
        .send()
        .await
        .unwrap();
    assert_eq!(
        direct.status(),
        404,
        "the team's node refuses it too, like an unknown team"
    );
    assert_eq!(memory.lock().unwrap().applied.len(), 1);
}

#[tokio::test]
async fn a_change_waits_in_the_outbox_while_the_roots_node_sleeps() {
    let (mut alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let laptop = AccountKey::generate();
    alice.stop().await;
    let added = add_device(&bob.node, "Laptop", &laptop.public(), None).await.unwrap();
    assert!(matches!(
        &added[..],
        [(_, Added::Done(result))] if result.outcome == DeviceChangeOutcome::Queued
    ));
    alice.start().await;
    bob.clock
        .advance(agency_proto::clock::Duration::seconds(15));
    deliver_due(&bob.node).await.unwrap();
    refresh(&bob.node).await.unwrap();
    let copy = bob.node.store().load_org(&id("acme")).unwrap().unwrap();
    assert!(copy
        .body
        .device(&id("bob"), &laptop.public().device_id())
        .is_some());
}

#[tokio::test]
async fn device_requests_are_checked_and_expire() {
    let (alice, _) = alice().await;
    let request = |label: &str, key: String| json!({ "label": label, "publicKey": key });
    let phone = AccountKey::generate().public().encoded();
    let account = alice.node.key().public().encoded();
    for (name, input) in [
        ("an empty label", request(" ", phone.clone())),
        ("the account key", request("Phone", account)),
        ("not a key", request("Phone", "AAAA".into())),
    ] {
        assert_eq!(
            send(&alice, "/api/devices/requests", &input).await.0,
            400,
            "{name}"
        );
    }
    let unsigned = post(
        &alice,
        "/api/devices/requests",
        &request("Phone", phone.clone()),
    )
    .send()
    .await
    .unwrap();
    assert_eq!(unsigned.status(), 403, "a write needs the page's token");

    ask_to_add(&alice, "Phone", &AccountKey::generate()).await;
    alice
        .clock
        .advance(agency_proto::clock::Duration::minutes(61));
    assert_eq!(
        devices(&alice).await["requests"],
        json!([]),
        "a request waits an hour"
    );
}

async fn post_fed(running: &Running, path: &str, payload: &Value) -> StatusCode {
    reqwest::Client::new()
        .post(format!("{}{path}", running.url()))
        .json(payload)
        .send()
        .await
        .unwrap()
        .status()
}

#[tokio::test]
async fn only_the_roots_node_writes_a_device_change_and_only_a_valid_one() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let laptop = AccountKey::generate();
    let first = json!(Signed::sign(
        Kind::Device,
        add("bob", "Laptop", &laptop),
        id("bob"),
        bob.node.key()
    )
    .unwrap());
    assert_eq!(
        post_fed(&bob, "/fed/v1/orgs/acme/devices", &first).await,
        403,
        "a member's node does not hold the root key"
    );
    let stranger = AccountKey::generate();
    let forged = json!(Signed::sign(
        Kind::Device,
        add("bob", "Laptop", &laptop),
        id("bob"),
        &stranger
    )
    .unwrap());
    assert_eq!(
        post_fed(&alice, "/fed/v1/orgs/acme/devices", &forged).await,
        404,
        "not signed by bob's account key: refused like an unknown org"
    );
    assert_eq!(
        post_fed(&alice, "/fed/v1/orgs/acme/devices", &first).await,
        200
    );
}

/// A node that answers every device change with a next version signed by some other key.
async fn fake_root(doc: agency_proto::org::SignedOrg) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let forger = AccountKey::generate();
    let mut body = agency_proto::OrgDefinition::successor_of(&doc, T0.into());
    body.label = "Taken over".into();
    let forged = Signed::sign(Kind::Org, body, doc.body.root.account.clone(), &forger).unwrap();
    let app = axum::Router::new().route(
        "/fed/v1/orgs/{org}/devices",
        axum::routing::post(move || async move { axum::Json(forged.clone()) }),
    );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

#[tokio::test]
async fn a_version_from_the_roots_node_is_kept_only_if_the_root_signed_it() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let before = bob.node.store().load_org(&id("acme")).unwrap().unwrap();
    let fake = fake_root(before.clone()).await;
    bob.node
        .update_config(|config| {
            config.trust_with_root_node(
                id("acme"),
                before.body.root.public_key.fingerprint(),
                fake.clone(),
            )
        })
        .unwrap();
    let added = add_device(&bob.node, "Laptop", &AccountKey::generate().public(), None).await.unwrap();
    assert!(matches!(&added[..], [(_, Added::Failed(_))]), "{added:?}");
    let after = bob.node.store().load_org(&id("acme")).unwrap().unwrap();
    assert_eq!(after.body.version, before.body.version);
    assert_eq!(after.body.label, "Acme");
}

#[tokio::test]
async fn a_device_says_where_it_keeps_its_key_and_the_approver_sees_it() {
    let (alice, _) = alice().await;
    let phone = AccountKey::generate();
    let (status, request) = send(
        &alice,
        "/api/devices/requests",
        &json!({ "label": "iPhone", "publicKey": phone.public().encoded(), "custody": "hardware" }),
    )
    .await;
    assert_eq!(status, 200, "{request}");
    assert_eq!(request["custody"], "hardware");
    assert_eq!(
        request["via"],
        json!({ "kind": "local" }),
        "a direct request on the node's machine says so"
    );
    let listed = devices(&alice).await;
    assert_eq!(listed["requests"][0]["custody"], "hardware", "{listed}");
    let waiting = agency_core::devices::pending_requests(&alice.node).unwrap();
    assert_eq!(waiting[0].custody, Some(agency_proto::Custody::Hardware));

    let (status, refused) = send(
        &alice,
        "/api/devices/requests",
        &json!({ "label": "x", "publicKey": AccountKey::generate().public().encoded(), "custody": "vault" }),
    )
    .await;
    assert_eq!(
        status, 400,
        "a custody the protocol does not name is refused: {refused}"
    );
}

#[tokio::test]
async fn the_account_key_adding_a_hardware_key_is_held_for_the_root_and_a_file_key_is_not() {
    let (alice, _) = alice().await;
    let phone = AccountKey::generate();
    let added = agency_core::devices::add_device_kept(
        &alice.node,
        "iPhone",
        &phone.public(),
        Some(agency_proto::Custody::Hardware),
        None,
    )
    .await.unwrap();
    assert!(
        matches!(&added[..], [(_, Added::Done(result))] if result.outcome == DeviceChangeOutcome::Pending),
        "the first phone is held for the root, though alice's root key asks no presence: {added:?}"
    );
    let listed = devices(&alice).await;
    assert_eq!(listed["orgs"][0]["devices"], json!([]), "not added yet");

    let cli = AccountKey::generate();
    let added = agency_core::devices::add_device_kept(
        &alice.node,
        "CLI",
        &cli.public(),
        Some(agency_proto::Custody::File),
        None,
    )
    .await.unwrap();
    assert!(
        matches!(&added[..], [(_, Added::Done(result))] if result.outcome == DeviceChangeOutcome::Applied),
        "{added:?}"
    );
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let (_, kept) = doc
        .body
        .device(&id("alice"), &cli.public().device_id())
        .unwrap();
    assert_eq!(
        kept.custody,
        Some(agency_proto::Custody::File),
        "the custody is signed into the change"
    );
}

/// Alice's org with her phone listed as a hardware key: its add is held for the root and signed.
async fn with_a_hardware_phone() -> (Running, AccountKey) {
    let (alice, _) = alice().await;
    let phone = AccountKey::generate();
    agency_core::devices::add_device_kept(
        &alice.node,
        "iPhone",
        &phone.public(),
        Some(agency_proto::Custody::Hardware),
        None,
    )
    .await.unwrap();
    let held: Vec<String> = agency_core::pending_root::waiting(&alice.node)
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect();
    // A custody hold is signed only where signing asks for presence (RED-55).
    alice.root_keys.ask_presence(true);
    agency_core::pending_root::sign_held(&alice.node, &id("acme"), &held)
        .await
        .unwrap();
    alice.root_keys.ask_presence(false);
    (alice, phone)
}

fn approved(
    phone: &AccountKey,
    new: &AccountKey,
    custody: agency_proto::Custody,
) -> agency_proto::Signed<DeviceChange> {
    let device = Device::new(
        new.public().device_id(),
        "Tablet".into(),
        new.public(),
        Timestamp::parse(T0).unwrap(),
    )
    .with_custody(custody);
    let change = DeviceChange {
        org: id("acme"),
        account: id("alice"),
        op: agency_proto::DeviceOp::Add {
            device: Box::new(device),
        },
        at: Timestamp::parse(T0).unwrap(),
    };
    Signed::sign(Kind::Device, change, phone.public().device_id(), phone).unwrap()
}

#[tokio::test]
async fn an_approver_may_lower_the_custody_a_device_asked_with_but_never_raise_it() {
    let (alice, phone) = with_a_hardware_phone().await;
    let tablet = AccountKey::generate();
    let (status, _) = send(
        &alice,
        "/api/devices/requests",
        &json!({ "label": "Tablet", "publicKey": tablet.public().encoded(), "custody": "browser" }),
    )
    .await;
    assert_eq!(status, 200);
    let raised = agency_core::devices::submit_device_change(
        &alice.node,
        approved(&phone, &tablet, agency_proto::Custody::Hardware),
    )
    .await;
    assert_eq!(
        raised.unwrap_err().kind,
        agency_core::ErrorKind::BadRequest,
        "asked as browser, signed as hardware"
    );
    let lowered = agency_core::devices::submit_device_change(
        &alice.node,
        approved(&phone, &tablet, agency_proto::Custody::File),
    )
    .await
    .unwrap();
    assert_eq!(
        lowered.outcome,
        DeviceChangeOutcome::Applied,
        "a lower custody is signed as written"
    );
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let (_, kept) = doc
        .body
        .device(&id("alice"), &tablet.public().device_id())
        .unwrap();
    assert_eq!(kept.custody, Some(agency_proto::Custody::File));
}

/// The devices the account has in `org`, as the org's definition says.
fn devices_in(alice: &Running, org: &str) -> Vec<Device> {
    let doc = alice.node.store().load_org(&id(org)).unwrap().unwrap();
    doc.body.member(&id("alice")).unwrap().devices.clone()
}

#[tokio::test]
async fn a_key_that_is_a_device_in_one_org_is_asked_for_and_added_to_another_by_the_terminal() {
    let (alice, _) = alice().await;
    let phone = AccountKey::generate();
    // The phone is a device in acme, which is the only org yet.
    let first = add_device(&alice.node, "Phone", &phone.public(), None).await.unwrap();
    assert!(matches!(&first[..], [(org, Added::Done(_))] if org == &id("acme")), "{first:?}");
    // A second org of the same account, where the account has no device.
    agency_core::orgs::create(&alice.node, id("beta"), "Beta".into()).unwrap();
    let acme_before = devices_in(&alice, "acme");

    // The node takes a request for a key that is a device already, and it waits: it is not in every org.
    let request = ask_to_add(&alice, "Phone", &phone).await;
    assert_eq!(request["pairingCode"], phone.public().pairing_code());
    assert_eq!(
        devices(&alice).await["requests"][0]["label"],
        "Phone",
        "a key that lacks one org still waits"
    );

    // The terminal adds it where the account has no device, and leaves acme as it is.
    let waiting = agency_core::devices::pending_requests(&alice.node).unwrap().remove(0);
    let added = agency_core::devices::add_requested_device(&alice.node, &waiting, None).await.unwrap();
    let outcome = |org: &str| &added.iter().find(|(name, _)| name == &id(org)).unwrap().1;
    assert!(matches!(outcome("acme"), Added::NeedsDevice), "an org that has a device is approved from it: {added:?}");
    assert!(
        matches!(outcome("beta"), Added::Done(result) if result.outcome == DeviceChangeOutcome::Applied),
        "{added:?}"
    );
    assert_eq!(devices_in(&alice, "acme"), acme_before, "acme is as it was");
    let in_beta = devices_in(&alice, "beta");
    assert_eq!(in_beta.len(), 1, "{in_beta:?}");
    assert_eq!(in_beta[0].public_key, phone.public());
    assert_eq!(in_beta[0].label, "Phone");
    assert_eq!(
        devices(&alice).await["requests"],
        json!([]),
        "a key that is a device in every org stops waiting"
    );
}

#[tokio::test]
async fn a_requested_device_is_added_with_the_custody_it_asked_with() {
    let (alice, _) = alice().await;
    let cli = AccountKey::generate();
    let (status, _) = send(
        &alice,
        "/api/devices/requests",
        &json!({ "label": "CLI", "publicKey": cli.public().encoded(), "custody": "file" }),
    )
    .await;
    assert_eq!(status, 200);
    let request = agency_core::devices::pending_requests(&alice.node)
        .unwrap()
        .remove(0);
    let added = agency_core::devices::add_requested_device(&alice.node, &request, None).await.unwrap();
    assert!(
        matches!(&added[..], [(_, Added::Done(result))] if result.outcome == DeviceChangeOutcome::Applied),
        "{added:?}"
    );
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let (_, kept) = doc
        .body
        .device(&id("alice"), &cli.public().device_id())
        .unwrap();
    assert_eq!(
        kept.custody,
        Some(agency_proto::Custody::File),
        "the request's custody is signed into the add"
    );
}

#[tokio::test]
async fn a_request_that_states_no_custody_is_a_file_key_and_no_approver_raises_it() {
    let (alice, phone) = with_a_hardware_phone().await;
    let tablet = AccountKey::generate();
    let (status, _) = send(
        &alice,
        "/api/devices/requests",
        &json!({ "label": "Tablet", "publicKey": tablet.public().encoded() }),
    )
    .await;
    assert_eq!(status, 200);
    let raised = agency_core::devices::submit_device_change(
        &alice.node,
        approved(&phone, &tablet, agency_proto::Custody::Hardware),
    )
    .await;
    assert_eq!(
        raised.unwrap_err().kind,
        agency_core::ErrorKind::BadRequest,
        "asked as nothing (a file), signed as hardware"
    );
}

#[test]
fn the_node_terminals_own_request_says_it_came_from_the_nodes_machine() {
    let root = tempfile::tempdir().unwrap();
    let data = agency_adapters::files::DataDir::new(root.path().join("node"));
    data.create_key().unwrap();
    let account = agency_core::config::Account {
        id: id("alice"),
        label: "ALICE".into(),
    };
    let config =
        agency_core::config::NodeConfig::new("http://127.0.0.1:1", "127.0.0.1:1", account, "scrum");
    agency_core::ports::ConfigStore::save_config(&data, &config).unwrap();
    let opened = agency_node::open(data, agency_node::Overrides::default()).unwrap();
    let input = agency_proto::client::DeviceRequestInput {
        label: "CLI".into(),
        public_key: AccountKey::generate().public(),
        custody: Some(agency_proto::Custody::File),
    };
    let request = agency_core::devices::request_device(&opened.node, input).unwrap();
    assert_eq!(request.via, Some(agency_proto::client::RequestVia::Local));
}

/// What the device list answers: the status and the body.
async fn device_list_answer(running: &Running) -> (StatusCode, Value) {
    body(get(running, "/api/devices").send().await.unwrap()).await
}

#[tokio::test]
async fn the_device_list_fails_when_an_org_cannot_be_read_and_never_leaves_it_out() {
    let (alice, _) = alice().await;
    let (status, list) = device_list_answer(&alice).await;
    assert_eq!((status, list["orgs"].as_array().map(Vec::len)), (StatusCode::OK, Some(1)), "{list}");
    let file = alice.data_dir().join("orgs").join("acme.json");
    std::fs::write(&file, "{ not an org").unwrap();
    let (status, answer) = device_list_answer(&alice).await;
    assert!(status.is_server_error(), "{status} {answer}");
    let words = answer["error"].as_str().unwrap_or_default();
    assert!(words.contains("could not be read") && words.contains("acme.json"), "{answer}");
    assert!(!words.contains("not an org"), "what the file holds is not in the error: {answer}");
    assert!(!words.contains(alice.data_dir().to_str().unwrap()), "nor is the path: {answer}");
    assert!(answer.get("orgs").is_none(), "no list at all: {answer}");
}

#[tokio::test]
async fn the_device_list_fails_when_the_orgs_folder_cannot_be_read_and_is_not_an_empty_list() {
    let (alice, _) = alice().await;
    let orgs = alice.data_dir().join("orgs");
    std::fs::remove_dir_all(&orgs).unwrap();
    // A node with no orgs folder has no orgs.
    let (status, list) = device_list_answer(&alice).await;
    assert_eq!((status, list["orgs"].as_array().map(Vec::len)), (StatusCode::OK, Some(0)), "{list}");
    // A folder that cannot be read is another thing: a file is where the folder was.
    std::fs::write(&orgs, "").unwrap();
    let (status, answer) = device_list_answer(&alice).await;
    assert!(status.is_server_error(), "{status} {answer}");
    assert!(answer["error"].as_str().unwrap_or_default().contains("could not be read"), "{answer}");
    assert!(answer.get("orgs").is_none(), "no list at all: {answer}");
}

#[tokio::test]
async fn the_files_the_orgs_folder_holds_beside_the_orgs_are_not_orgs_to_the_device_list() {
    let (alice, _) = alice().await;
    let orgs = alice.data_dir().join("orgs");
    // The root's node keeps an index of the versions it marked beside the org, and a lock for the versions.
    std::fs::write(orgs.join("acme.unit-marks.json"), "[]").unwrap();
    std::fs::write(orgs.join("acme.lock"), "").unwrap();
    let (status, list) = device_list_answer(&alice).await;
    assert_eq!((status, list["orgs"].as_array().map(Vec::len)), (StatusCode::OK, Some(1)), "{list}");
}
