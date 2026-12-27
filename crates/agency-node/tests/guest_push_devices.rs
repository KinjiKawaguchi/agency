//! A guest's push registrations follow the guest's own devices, those of its member in its org: it may name
//! one of them and no device of the owner's, and a definition keeps its registration while the member has the
//! device and takes it once the member no longer does. The owner, likewise, names only the account's devices.
mod common;

use agency_core::notice::{Notice, NoticeKind};
use agency_core::orgs;
use agency_core::push::{send_to_all, Pass};
use agency_proto::client::{GuestRef, VapidKey};
use agency_proto::org::Device;
use agency_proto::{AccountKey, Timestamp};
use common::guests::{call, with_guest, CAROL};
use common::{id, Running};
use reqwest::Method;
use serde_json::{json, Value};

const OWNER: &str = "alice@example.com";
const GUEST_TOKEN: &str = "ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12";
const OWNER_TOKEN: &str = "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef";
const PHONE_TOKEN: &str = "fedcba0987654321fedcba0987654321fedcba0987654321fedcba0987654321";

fn token(raw: &str, device: &str) -> Value {
    json!({ "token": raw, "environment": "sandbox", "label": "iPhone", "device": device })
}

async fn register(running: &Running, email: &str, raw: &str, device: &str) -> (u16, Value) {
    let input = token(raw, device);
    call(
        running,
        Method::POST,
        "/api/push/tokens",
        email,
        Some(input),
    )
    .await
}

fn kept_tokens(running: &Running) -> Vec<String> {
    let tokens = running.node.store().push_tokens().unwrap();
    tokens.into_iter().map(|one| one.token).collect()
}

#[tokio::test]
async fn a_guest_names_its_own_device_and_no_device_of_the_owner() {
    let (alice, laptop) = with_guest().await;
    let owners_device = common::device(&alice).await.public().device_id();
    let guests_device = laptop.public().device_id();

    let (status, answer) = register(&alice, CAROL, GUEST_TOKEN, guests_device.as_str()).await;
    assert_eq!(status, 200, "the guest's own device: {answer}");
    let (status, answer) = register(&alice, CAROL, OWNER_TOKEN, owners_device.as_str()).await;
    assert_eq!(status, 400, "a device of the owner's: {answer}");
    let (status, answer) = register(&alice, OWNER, OWNER_TOKEN, guests_device.as_str()).await;
    assert_eq!(
        status, 400,
        "the owner names no device of the guest's: {answer}"
    );
    let (status, answer) = register(&alice, OWNER, OWNER_TOKEN, owners_device.as_str()).await;
    assert_eq!(status, 200, "the owner's own device: {answer}");
}

#[tokio::test]
async fn a_guests_registration_stays_while_its_member_has_the_device_and_goes_with_it() {
    let (alice, laptop) = with_guest().await;
    let guests_device = laptop.public().device_id();
    let (status, answer) = register(&alice, CAROL, GUEST_TOKEN, guests_device.as_str()).await;
    assert_eq!(status, 200, "{answer}");

    // Any new version is kept through the check of the devices that registrations name.
    orgs::amend(&alice.node, &id("acme"), |body| {
        body.label = "Acme, Inc.".into();
        Ok(())
    })
    .unwrap();
    assert_eq!(
        kept_tokens(&alice),
        [GUEST_TOKEN],
        "carol still has the device"
    );

    // A hosted member always has a device, so the laptop goes by being replaced with another one.
    let phone = AccountKey::from_seed([0x82; 32]);
    let added_at = Timestamp::parse(&alice.node.now_text()).unwrap();
    orgs::amend(&alice.node, &id("acme"), |body| {
        if let Some(carol) = body.people.iter_mut().find(|one| one.id == id("carol")) {
            carol.devices = vec![Device::new(
                phone.public().device_id(),
                "Phone".into(),
                phone.public(),
                added_at,
            )];
        }
        Ok(())
    })
    .unwrap();
    assert!(
        kept_tokens(&alice).is_empty(),
        "the laptop is gone, and so is its registration"
    );
}

/// The devices are read once for each owner of a registration in a pass: the owner's and the guest's are told apart.
#[tokio::test]
async fn a_new_version_keeps_the_owners_and_a_guests_registrations_of_devices_each_has() {
    let (alice, laptop) = with_guest().await;
    let owners_device = common::device(&alice).await.public().device_id();
    let guests_device = laptop.public().device_id();
    assert_eq!(
        register(&alice, OWNER, OWNER_TOKEN, owners_device.as_str())
            .await
            .0,
        200
    );
    assert_eq!(
        register(&alice, CAROL, GUEST_TOKEN, guests_device.as_str())
            .await
            .0,
        200
    );

    orgs::amend(&alice.node, &id("acme"), |body| {
        body.label = "Acme, Inc.".into();
        Ok(())
    })
    .unwrap();
    let mut kept = kept_tokens(&alice);
    kept.sort();
    assert_eq!(
        kept,
        [OWNER_TOKEN, GUEST_TOKEN],
        "each still has its device"
    );
}

const P256DH: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
const AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";

async fn subscribe(running: &Running, endpoint: &str, device: &str) -> (u16, Value) {
    let input = json!({
        "endpoint": endpoint, "p256dh": P256DH, "auth": AUTH, "label": "Firefox", "device": device,
    });
    call(
        running,
        Method::POST,
        "/api/push/subscriptions",
        CAROL,
        Some(input),
    )
    .await
}

fn replace_devices_of_carol(running: &Running, phone: &AccountKey) -> agency_core::Result<()> {
    let added_at = Timestamp::parse(&running.node.now_text()).unwrap();
    orgs::amend(&running.node, &id("acme"), |body| {
        if let Some(carol) = body.people.iter_mut().find(|one| one.id == id("carol")) {
            carol.devices = vec![Device::new(
                phone.public().device_id(),
                "Phone".into(),
                phone.public(),
                added_at,
            )];
        }
        Ok(())
    })
    .map(|_| ())
}

#[tokio::test]
async fn a_send_to_a_guest_goes_only_to_registrations_of_devices_its_member_has() {
    let (alice, laptop) = with_guest().await;
    alice.notifier.0.lock().unwrap().web_key = Some(VapidKey {
        public_key: "BPublic".into(),
        key_id: "key-one".into(),
    });
    let laptop_id = laptop.public().device_id();
    let old = "https://fcm.googleapis.com/fcm/send/old-laptop-APA91bHun4MxP5egoKMw";
    let new = "https://fcm.googleapis.com/fcm/send/new-phone-APA91bHun4MxP5egoKMwt";
    // The owner's registration naming a device is read first by the drop, which needs every org file.
    let owners_device = common::device(&alice).await.public().device_id();
    assert_eq!(
        register(&alice, OWNER, OWNER_TOKEN, owners_device.as_str())
            .await
            .0,
        200
    );
    assert_eq!(
        register(&alice, CAROL, GUEST_TOKEN, laptop_id.as_str())
            .await
            .0,
        200
    );
    assert_eq!(subscribe(&alice, old, laptop_id.as_str()).await.0, 200);

    // The laptop goes while another org's file cannot be read: the version is taken, and the answer says so.
    let orgs_dir = alice.data_dir().join("orgs");
    std::fs::write(orgs_dir.join("other.json"), "{ not an org").unwrap();
    let phone = AccountKey::from_seed([0x82; 32]);
    replace_devices_of_carol(&alice, &phone).expect("a kept version is not reported as failed");
    assert!(
        kept_tokens(&alice).contains(&GUEST_TOKEN.to_owned()),
        "the laptop's token is still stored"
    );
    std::fs::remove_file(orgs_dir.join("other.json")).unwrap();

    let phone_id = phone.public().device_id();
    assert_eq!(
        register(&alice, CAROL, PHONE_TOKEN, phone_id.as_str())
            .await
            .0,
        200
    );
    assert_eq!(subscribe(&alice, new, phone_id.as_str()).await.0, 200);
    let recovery = Notice {
        kind: NoticeKind::Recovery {
            org: id("acme"),
            started_at: None,
            takes_effect_at: None,
        },
        badge: 0,
    };
    let carol = GuestRef {
        member: id("carol"),
        org: id("acme"),
    };
    send_to_all(&alice.node, &recovery, Some(&carol), &mut Pass::default())
        .await
        .unwrap();

    let sent = alice.notifier.0.lock().unwrap();
    let tokens: Vec<&str> = sent.sent.iter().map(|(token, _)| token.as_str()).collect();
    assert_eq!(tokens, [PHONE_TOKEN], "only the phone's token");
    let phone_browser = alice
        .node
        .store()
        .web_subscriptions()
        .unwrap()
        .into_iter()
        .find(|one| one.device.as_ref() == Some(&phone_id))
        .unwrap()
        .id;
    let browsers: Vec<&str> = sent.sent_web.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(
        browsers,
        [phone_browser.as_str()],
        "only the phone's browser"
    );
}
