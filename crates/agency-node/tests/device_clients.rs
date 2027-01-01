//! What kind of client a device is, for the icon beside its label (docs/protocol.md, "What a device is, for the eye"):
//! noted from the `x-agency-client` header of an admitted request that was kept, shown in the two lists of devices, and
//! read by no rule.
mod common;

use agency_adapters::files::DataDir;
use agency_core::device_clients::{ClientWord, DeviceClients, MAX_UNLISTED, UNLISTED_DAYS};
use agency_core::devices::request_device_as;
use agency_core::guests::Caller;
use agency_core::ports::DeviceRequestStore;
use agency_proto::client::DeviceRequestInput;
use agency_proto::client_version::Platform;
use agency_proto::clock::Duration;
use agency_proto::device_client::DeviceClient;
use agency_proto::{AccountKey, Custody, Device, DeviceChange, DeviceOp, Kind, Signed, Timestamp};
use common::access::{access_token, PUBLIC_HOST};
use common::drafts::{add_device, OWNER};
use common::guests::{with_guest, CAROL};
use common::{id, Running, TOKEN};
use serde_json::{json, Value};
use std::path::PathBuf;

/// The platforms a client can name, and none.
const PLATFORMS: [Option<&str>; 6] = [
    None,
    Some("ios/0.3.0 (12)"),
    Some("macos/0.3.0"),
    Some("android/0.3.0"),
    Some("windows/0.1.0"),
    Some("linux/0.1.0"),
];

fn key(seed: u8) -> AccountKey {
    AccountKey::from_seed([seed; 32])
}

fn file(running: &Running) -> PathBuf {
    running.data_dir().join("device-clients.json")
}

/// A call of `email` through the sign-in, with a sign-in that outlives the clock the tests move.
async fn call(
    running: &Running,
    path: &str,
    email: &str,
    body: Option<&Value>,
    app: Option<&str>,
) -> (u16, Value) {
    let token = access_token(email, |claims| {
        claims["exp"] = json!(1_795_521_600u64 + 90 * 86_400)
    });
    let url = format!("{}{path}", running.url());
    let client = reqwest::Client::new();
    let mut request = match body {
        Some(body) => client.post(url).json(body),
        None => client.get(url),
    }
    .header("host", PUBLIC_HOST)
    .header("cf-ray", "1")
    .header("cf-access-jwt-assertion", token)
    .header("x-agency-token", TOKEN);
    if let Some(app) = app {
        request = request.header("x-agency-client", app);
    }
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

async fn ask(running: &Running, email: &str, key: &AccountKey, app: Option<&str>) -> (u16, Value) {
    let body = json!({ "label": "Device", "publicKey": key.public(), "custody": "hardware" });
    call(running, "/api/devices/requests", email, Some(&body), app).await
}

fn noted(running: &Running) -> DeviceClients {
    running.node.store().device_clients().unwrap()
}

fn kind_of(running: &Running, key: &AccountKey) -> Option<DeviceClient> {
    noted(running)
        .get(&key.public().device_id())
        .and_then(|one| match one.client {
            ClientWord::Known(client) => Some(client),
            ClientWord::Later(_) => None,
        })
}

/// The kinds `GET /api/devices` tells `email`.
async fn clients(running: &Running, email: &str) -> Value {
    let (status, list) = call(running, "/api/devices", email, None, None).await;
    assert_eq!(status, 200, "{list}");
    list["clients"].clone()
}

/// The kind the members list tells of the device of `key`.
async fn in_members(running: &Running, key: &AccountKey) -> Value {
    let (status, list) = call(running, "/api/orgs/acme/members", OWNER, None, None).await;
    assert_eq!(status, 200, "{list}");
    let wanted = key.public().device_id();
    let devices = list["members"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|member| member["devices"].as_array().unwrap());
    let found: Vec<&Value> = devices
        .filter(|device| device["id"] == wanted.as_str())
        .collect();
    assert_eq!(found.len(), 1, "{list}");
    found[0]["client"].clone()
}

#[tokio::test]
async fn the_lists_tell_the_platform_the_app_named_when_it_asked() {
    let (alice, _) = with_guest().await;
    let phone = key(1);
    let (status, answer) = ask(&alice, OWNER, &phone, Some("ios/0.3.0 (12)")).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer.get("client"), None, "a waiting request says nothing");
    assert_eq!(clients(&alice, OWNER).await, Value::Null, "not listed yet");

    add_device(&alice, &phone, Custody::Hardware, None).await;
    let id = phone.public().device_id();
    assert_eq!(clients(&alice, OWNER).await, json!({ id.as_str(): "ios" }));
    assert_eq!(in_members(&alice, &phone).await, "ios");

    // The file holds the device's id, the word and when: no label, no key, no address, no version.
    let text: Value =
        serde_json::from_str(&std::fs::read_to_string(file(&alice)).unwrap()).unwrap();
    let when = noted(&alice)[&id].requested_at.clone();
    assert_eq!(
        text,
        json!({ id.as_str(): { "client": "ios", "requestedAt": when } })
    );
}

#[tokio::test]
async fn a_browser_is_known_by_its_signed_custody_and_any_other_device_is_left_out() {
    let (alice, carols) = with_guest().await;
    let (phone, browser, laptop) = (key(1), key(2), key(3));
    for one in [&phone, &browser, &laptop] {
        ask(&alice, OWNER, one, None).await;
    }
    ask(&alice, OWNER, &laptop, Some("toaster/1.0.0")).await;
    add_device(&alice, &phone, Custody::Hardware, None).await;
    add_device(&alice, &browser, Custody::Browser, Some(&phone)).await;
    add_device(&alice, &laptop, Custody::File, Some(&phone)).await;

    assert!(!file(&alice).exists(), "no app named a platform");
    let browser_id = browser.public().device_id();
    assert_eq!(
        clients(&alice, OWNER).await,
        json!({ browser_id.as_str(): "browser" })
    );
    assert_eq!(in_members(&alice, &browser).await, "browser");
    for unknown in [&phone, &laptop, &carols] {
        assert_eq!(in_members(&alice, unknown).await, Value::Null);
    }
}

#[tokio::test]
async fn a_guest_is_told_the_kinds_of_its_own_devices_only() {
    let (alice, carols) = with_guest().await;
    let phone = key(1);
    ask(&alice, OWNER, &phone, Some("ios/0.3.0")).await;
    add_device(&alice, &phone, Custody::Hardware, None).await;
    assert_eq!(clients(&alice, CAROL).await, Value::Null);

    // Carol's laptop is listed; the kind noted for it is hers to read.
    let all = [(
        carols.public().device_id(),
        agency_core::device_clients::NotedClient {
            client: ClientWord::Known(DeviceClient::Linux),
            requested_at: alice.node.now_text(),
            guest: None,
        },
    )];
    let all = noted(&alice).into_iter().chain(all).collect();
    alice.node.store().save_device_clients(&all).unwrap();
    assert_eq!(
        clients(&alice, CAROL).await,
        json!({ carols.public().device_id().as_str(): "linux" })
    );
}

/// How a device comes in: the custody of the one that signs, the custody it says of itself, and whether the root key
/// asks for presence. Then whether the change waits for the root key.
type Case = (Custody, Custody, bool, bool);

/// What a node answers, keeps and decides about one device that asks with `app`.
async fn whole_way(app: Option<&str>, (by, custody, presence, _): Case) -> Value {
    let (alice, _) = with_guest().await;
    let (first, device) = (key(1), key(2));
    add_device(&alice, &first, by, None).await;
    let body = json!({ "label": "Device", "publicKey": device.public(), "custody": custody });
    let asked = call(&alice, "/api/devices/requests", OWNER, Some(&body), app).await;
    let kept = std::fs::read_to_string(alice.data_dir().join("device-requests.json")).unwrap();

    alice.root_keys.ask_presence(presence);
    let now = Timestamp::parse(&alice.node.now_text()).unwrap();
    let public = device.public();
    let added = Device::new(public.device_id(), "Device".into(), public, now.clone());
    let change = DeviceChange {
        org: id("acme"),
        account: id("alice"),
        op: DeviceOp::Add {
            device: Box::new(added.with_custody(custody)),
        },
        at: now,
    };
    let signed = Signed::sign(Kind::Device, change, first.public().device_id(), &first).unwrap();
    let signed = serde_json::to_value(signed).unwrap();
    let outcome = call(&alice, "/api/devices/changes", OWNER, Some(&signed), app).await;
    // The handle of a held change is random; all else of it is compared.
    let held: Vec<Value> = agency_core::pending_root::waiting(&alice.node)
        .unwrap()
        .into_iter()
        .map(|one| {
            let mut held = serde_json::to_value(one).unwrap();
            held.as_object_mut().unwrap().remove("id").unwrap();
            held
        })
        .collect();
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let devices = &doc.body.member(&id("alice")).unwrap().devices;
    json!({
        "asked": asked.1, "askedStatus": asked.0, "kept": kept,
        "outcome": outcome.1["outcome"], "outcomeStatus": outcome.0,
        "held": held, "version": doc.body.version, "devices": devices,
    })
}

/// The rule this feature stands on: the word an app says of itself changes an icon and nothing else.
#[tokio::test]
async fn no_rule_reads_the_kind() {
    use Custody::{Browser, File, Hardware};
    let cases: [Case; 9] = [
        (Hardware, Hardware, true, true),
        (Hardware, File, true, true),
        // Without presence a change waits where it adds a key kept better than the one that signs it.
        (File, Hardware, false, true),
        (Browser, Hardware, false, true),
        (File, Browser, false, true),
        (Hardware, Hardware, false, false),
        (Hardware, Browser, false, false),
        (Browser, Browser, false, false),
        (File, File, false, false),
    ];
    for case in cases {
        let (_, custody, _, waits) = case;
        let silent = whole_way(None, case).await;
        assert_eq!(silent["askedStatus"], 200, "{silent}");
        let asked = &silent["asked"];
        assert_eq!(asked["pairingCode"], key(2).public().pairing_code());
        assert_eq!(asked["custody"], json!(custody));
        let (outcome, held) = if waits {
            ("pending", 1)
        } else {
            ("applied", 0)
        };
        assert_eq!(silent["outcome"], outcome, "{case:?}");
        assert_eq!(silent["held"].as_array().unwrap().len(), held, "{case:?}");
        let id = key(2).public().device_id();
        let is_listed = silent["devices"].to_string().contains(id.as_str());
        assert_eq!(is_listed, !waits, "{case:?}");
        for app in PLATFORMS {
            assert_eq!(whole_way(app, case).await, silent, "{app:?} {case:?}");
        }
    }
}

#[tokio::test]
async fn a_request_that_is_not_admitted_or_not_kept_notes_nothing() {
    let (alice, _) = with_guest().await;
    let app = Some("ios/0.3.0");
    let stranger = ask(&alice, "mallory@example.com", &key(1), app).await;
    assert!(stranger.0 >= 400, "{stranger:?}");
    let unlabelled = json!({ "label": " ", "publicKey": key(1).public() });
    let refused = call(
        &alice,
        "/api/devices/requests",
        OWNER,
        Some(&unlabelled),
        app,
    )
    .await;
    assert_eq!(refused.0, 400, "{refused:?}");
    // Another request of the same app, which is noted for the app's version alone.
    clients(&alice, OWNER).await;
    call(&alice, "/api/me", OWNER, None, app).await;
    assert!(!file(&alice).exists());
}

#[tokio::test]
async fn the_first_word_for_a_key_stays_and_a_listed_device_gets_none() {
    let (alice, carols) = with_guest().await;
    ask(&alice, OWNER, &key(1), Some("ios/0.3.0")).await;
    ask(&alice, OWNER, &key(1), Some("linux/0.1.0")).await;
    assert_eq!(kind_of(&alice, &key(1)), Some(DeviceClient::Ios));
    ask(&alice, CAROL, &carols, Some("macos/0.3.0")).await;
    assert_eq!(kind_of(&alice, &carols), None, "it was added before");
}

#[tokio::test]
async fn an_entry_stays_while_an_org_lists_the_device_and_goes_after_its_days_when_none_does() {
    let (alice, _) = with_guest().await;
    let (listed, unlisted) = (key(1), key(2));
    for one in [&listed, &unlisted] {
        ask(&alice, OWNER, one, Some("ios/0.3.0")).await;
    }
    add_device(&alice, &listed, Custody::Hardware, None).await;

    alice.clock.advance(Duration::days(UNLISTED_DAYS));
    ask(&alice, OWNER, &key(3), Some("android/0.3.0")).await;
    assert_eq!(kind_of(&alice, &unlisted), Some(DeviceClient::Ios));

    alice.clock.advance(Duration::seconds(1));
    ask(&alice, OWNER, &key(4), Some("android/0.3.0")).await;
    assert_eq!(kind_of(&alice, &unlisted), None);
    assert_eq!(kind_of(&alice, &listed), Some(DeviceClient::Ios));

    // Past its days the key may ask again, and its word is the new one.
    ask(&alice, OWNER, &unlisted, Some("linux/0.1.0")).await;
    assert_eq!(kind_of(&alice, &unlisted), Some(DeviceClient::Linux));

    // So is it when no other request took the old entry out in between.
    alice
        .clock
        .advance(Duration::days(UNLISTED_DAYS) + Duration::seconds(1));
    ask(&alice, OWNER, &unlisted, Some("macos/0.3.0")).await;
    assert_eq!(kind_of(&alice, &unlisted), Some(DeviceClient::Macos));
}

#[tokio::test]
async fn the_oldest_entries_of_devices_no_org_lists_make_room() {
    let (alice, _) = with_guest().await;
    let listed = key(200);
    ask(&alice, OWNER, &listed, Some("ios/0.3.0")).await;
    add_device(&alice, &listed, Custody::Hardware, None).await;
    let count = u8::try_from(MAX_UNLISTED).unwrap();
    for seed in 1..=count + 1 {
        alice.clock.advance(Duration::seconds(1));
        ask(&alice, OWNER, &key(seed), Some("linux/0.1.0")).await;
    }
    assert_eq!(noted(&alice).len(), MAX_UNLISTED + 1, "with the listed one");
    assert_eq!(kind_of(&alice, &key(1)), None, "the oldest went");
    for stays in [&key(2), &key(count + 1)] {
        assert_eq!(kind_of(&alice, stays), Some(DeviceClient::Linux));
    }
    assert_eq!(kind_of(&alice, &listed), Some(DeviceClient::Ios));
}

/// The places are counted for the owner and for each guest apart, so that nobody's asking takes another's word away.
#[tokio::test]
async fn what_a_guest_asks_takes_no_place_of_the_owner() {
    let (alice, _) = with_guest().await;
    let owners = key(200);
    ask(&alice, OWNER, &owners, Some("ios/0.3.0")).await;
    let count = u8::try_from(MAX_UNLISTED).unwrap();
    for seed in 1..=count + 1 {
        alice.clock.advance(Duration::seconds(1));
        ask(&alice, CAROL, &key(seed), Some("linux/0.1.0")).await;
    }
    assert_eq!(kind_of(&alice, &owners), Some(DeviceClient::Ios));
    assert_eq!(kind_of(&alice, &key(1)), None, "the guest's own oldest");
    assert_eq!(noted(&alice).len(), MAX_UNLISTED + 1);
    let guest = noted(&alice)[&key(2).public().device_id()].guest.clone();
    assert_eq!(guest.map(|one| one.member), Some(id("carol")));
}

/// A node that went back to this version finds a word it does not know: the others are still told, and it stays.
#[tokio::test]
async fn a_word_of_a_later_version_is_kept_and_not_told() {
    let (alice, _) = with_guest().await;
    let (phone, watch) = (key(1), key(2));
    add_device(&alice, &phone, Custody::Hardware, None).await;
    add_device(&alice, &watch, Custody::Hardware, Some(&phone)).await;
    let (phone, watch) = (phone.public().device_id(), watch.public().device_id());
    let at = alice.node.now_text();
    let kept = json!({
        phone.as_str(): { "client": "ios", "requestedAt": at },
        watch.as_str(): { "client": "watch", "requestedAt": at },
    });
    std::fs::write(file(&alice), kept.to_string()).unwrap();
    assert_eq!(
        clients(&alice, OWNER).await,
        json!({ phone.as_str(): "ios" })
    );

    ask(&alice, OWNER, &key(3), Some("linux/0.1.0")).await;
    let after: Value =
        serde_json::from_str(&std::fs::read_to_string(file(&alice)).unwrap()).unwrap();
    assert_eq!(after[watch.as_str()], kept[watch.as_str()]);
    assert_eq!(kind_of(&alice, &key(3)), Some(DeviceClient::Linux));
}

#[tokio::test]
async fn a_file_that_cannot_be_read_stops_nothing_and_is_not_written_over() {
    let (alice, _) = with_guest().await;
    let (phone, browser) = (key(1), key(2));
    add_device(&alice, &phone, Custody::Hardware, None).await;
    add_device(&alice, &browser, Custody::Browser, Some(&phone)).await;
    std::fs::write(file(&alice), "{ not clients").unwrap();

    let (status, answer) = ask(&alice, OWNER, &key(3), Some("ios/0.3.0")).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(
        std::fs::read_to_string(file(&alice)).unwrap(),
        "{ not clients"
    );
    let log = std::fs::read_to_string(alice.data_dir().join("logs/node.jsonl")).unwrap();
    let said = "could not note what kind of client asked to be added (device-clients.json of this node could not be read";
    assert_eq!(log.matches(said).count(), 1, "{log}");
    assert!(!log.contains("not clients"), "not what the file holds");
    let browser_id = browser.public().device_id();
    assert_eq!(
        clients(&alice, OWNER).await,
        json!({ browser_id.as_str(): "browser" })
    );
    assert_eq!(in_members(&alice, &phone).await, Value::Null);
}

/// The word is noted under the lock of the requests, or one that read the file before another wrote it would take the
/// other's word away. The file is a pipe here, so that the node stands still in the middle of noting, and nobody else
/// gets the lock until it has the file.
#[cfg(unix)]
#[tokio::test]
async fn nobody_else_writes_while_a_word_is_noted() {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    use std::time::Duration as Wait;
    let (alice, _) = with_guest().await;
    let made = std::process::Command::new("mkfifo")
        .arg(file(&alice))
        .status()
        .unwrap();
    assert!(made.success());
    let node = alice.node.clone();
    let asking = std::thread::spawn(move || {
        let input = DeviceRequestInput {
            label: "Device".into(),
            public_key: key(1).public(),
            custody: None,
        };
        request_device_as(&node, &Caller::Owner, input, None, Some(Platform::Linux)).unwrap();
    });
    // A pipe opens for writing without waiting only once somebody is reading it.
    let flag = i32::try_from(rustix::fs::OFlags::NONBLOCK.bits()).unwrap();
    let mut pipe = (0..500)
        .find_map(|_| {
            let opened = std::fs::OpenOptions::new()
                .write(true)
                .custom_flags(flag)
                .open(file(&alice));
            opened
                .map_err(|_| std::thread::sleep(Wait::from_millis(20)))
                .ok()
        })
        .expect("the node reads what is noted");

    let store = DataDir::new(alice.data_dir());
    assert!(
        store.lock_device_requests(false).unwrap().is_none(),
        "the lock is held while a word is noted"
    );
    pipe.write_all(b"{}").unwrap();
    drop(pipe);
    asking.join().unwrap();
    assert_eq!(kind_of(&alice, &key(1)), Some(DeviceClient::Linux));
    assert!(store.lock_device_requests(false).unwrap().is_some());
}
