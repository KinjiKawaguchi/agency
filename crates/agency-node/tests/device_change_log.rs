//! The root's node writes one line to its log for each device change it refuses (warn, with the words the sender got)
//! and for each it holds (info, with why), naming the change by its ids alone (agency#2388).
mod common;

use agency_core::devices::change_log::{held_line, refused_line, EVENT};
use agency_core::devices::submit_device_change;
use agency_proto::{
    AccountKey, Custody, Device, DeviceChange, DeviceOp, Id, Kind, Signed, Timestamp,
};
use common::{alice, device, id, Running};
use proptest::prelude::*;
use serde_json::{json, Value};

/// The log's lines of `level` and the device-change event, by their message.
fn lines(running: &Running, level: &str) -> Vec<String> {
    std::fs::read_to_string(running.data_dir().join("logs/node.jsonl"))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|line| line["level"] == level && line["event"] == EVENT)
        .map(|line| line["message"].as_str().unwrap_or_default().to_owned())
        .collect()
}

fn now(running: &Running) -> Timestamp {
    Timestamp::parse(&running.node.now_text()).unwrap()
}

fn add(running: &Running, key: &AccountKey, custody: Option<Custody>) -> DeviceOp {
    let device = Device::new(
        key.public().device_id(),
        "Laptop".into(),
        key.public(),
        now(running),
    );
    DeviceOp::Add {
        device: Box::new(custody.map_or(device.clone(), |custody| device.with_custody(custody))),
    }
}

fn change(running: &Running, op: DeviceOp) -> DeviceChange {
    DeviceChange {
        org: id("acme"),
        account: id("alice"),
        op,
        at: now(running),
    }
}

/// `change` signed by `key`, named as `signer`.
fn signed(change: DeviceChange, signer: Id, key: &AccountKey) -> Signed<DeviceChange> {
    Signed::sign(Kind::Device, change, signer, key).unwrap()
}

/// The line a change's refusal has: what it names, as the node writes it, and the words its sender got.
fn expected_refusal(change: &Signed<DeviceChange>, reason: &str) -> String {
    let (op, device) = match &change.body.op {
        DeviceOp::Add { device } => ("an add", device.id.to_string()),
        DeviceOp::Remove { device } => ("a removal", device.to_string()),
        DeviceOp::Rename { device, .. } => ("a rename", device.to_string()),
    };
    let named = format!(
        "{op} of device {device} for alice in acme, signed by {}",
        change.signer
    );
    refused_line(&named, reason)
}

/// Sends `change` from the owner's client, and checks that it is refused for `cause` and that the log has exactly one
/// warn line for it, in the words the client got.
async fn refused_for(alice: &Running, change: Signed<DeviceChange>, cause: &str) {
    let before = lines(alice, "warn").len();
    let error = submit_device_change(&alice.node, change.clone())
        .await
        .unwrap_err();
    assert!(error.message.contains(cause), "{cause}: {error:?}");
    let written = lines(alice, "warn");
    assert_eq!(written.len(), before + 1, "{cause}: one line: {written:?}");
    assert_eq!(
        written[before],
        expected_refusal(&change, &error.message),
        "{cause}"
    );
}

#[tokio::test]
async fn each_refusal_of_check_device_change_writes_one_line_with_its_reason() {
    let (alice, _) = alice().await;
    let (stranger, laptop) = (AccountKey::generate(), AccountKey::generate());
    let first = change(&alice, add(&alice, &laptop, None));
    refused_for(
        &alice,
        signed(first, stranger.public().device_id(), &stranger),
        "adds their first device with their account key",
    )
    .await;

    let phone = device(&alice).await;
    let by_phone = |change: DeviceChange| signed(change, phone.public().device_id(), &phone);
    let by_stranger = signed(
        change(&alice, add(&alice, &laptop, None)),
        stranger.public().device_id(),
        &stranger,
    );
    refused_for(
        &alice,
        by_stranger,
        "not signed by one of the person's devices",
    )
    .await;
    let forged = signed(
        change(&alice, add(&alice, &laptop, None)),
        phone.public().device_id(),
        &stranger,
    );
    refused_for(
        &alice,
        forged,
        "the signature of the device change does not match",
    )
    .await;
    let mut stale = change(&alice, add(&alice, &laptop, None));
    stale.at = Timestamp::parse("2020-01-01T00:00:00Z").unwrap();
    refused_for(&alice, by_phone(stale), "too old or too far ahead").await;
    let misnamed = Device::new(
        id("not-its-code"),
        "Laptop".into(),
        laptop.public(),
        now(&alice),
    );
    let misnamed = DeviceOp::Add {
        device: Box::new(misnamed),
    };
    refused_for(
        &alice,
        by_phone(change(&alice, misnamed)),
        "not its key's pairing code",
    )
    .await;
    let unknown = DeviceOp::Remove {
        device: id("no-such-device"),
    };
    refused_for(
        &alice,
        by_phone(change(&alice, unknown)),
        "no device no-such-device",
    )
    .await;
    // A rename's line names the device by its id alone, never the label it was given.
    let unknown = DeviceOp::Rename {
        device: id("no-such-device"),
        label: "Work laptop".into(),
    };
    refused_for(&alice, by_phone(change(&alice, unknown)), "no-such-device").await;
    assert!(
        lines(&alice, "warn")
            .iter()
            .all(|line| !line.contains("Work laptop")),
        "no label in a line"
    );
    refused_for(
        &alice,
        by_phone(change(&alice, add(&alice, &phone, None))),
        "key",
    )
    .await;
    let unnamed = Device::new(
        laptop.public().device_id(),
        String::new(),
        laptop.public(),
        now(&alice),
    );
    let unnamed = DeviceOp::Add {
        device: Box::new(unnamed),
    };
    refused_for(&alice, by_phone(change(&alice, unnamed)), "label").await;
}

/// A refusal that tells its sender only "not found" (another org, or an account that is no member) is logged once by the
/// federation route, with its reason, and not again as a device change.
#[tokio::test]
async fn a_hidden_refusal_is_logged_by_the_federation_route_alone() {
    let (alice, _) = alice().await;
    let stranger = AccountKey::generate();
    let mut outsider = change(&alice, add(&alice, &AccountKey::generate(), None));
    outsider.account = id("mallory");
    let outsider = signed(outsider, id("mallory"), &stranger);
    let status = reqwest::Client::new()
        .post(format!("{}/fed/v1/orgs/acme/devices", alice.url()))
        .json(&json!(outsider))
        .send()
        .await
        .unwrap()
        .status();
    assert_eq!(status, 404);
    let log = std::fs::read_to_string(alice.data_dir().join("logs/node.jsonl")).unwrap_or_default();
    assert!(log.contains("who is not a member of acme"), "{log}");
    assert!(lines(&alice, "warn").is_empty(), "not written twice");
}

/// A change a member's device signed that comes from a peer, over the federation route, and is refused on its merits (here
/// stale): the root's node writes its line as for its own client's.
#[tokio::test]
async fn a_peers_signed_change_refused_on_the_root_writes_its_line() {
    let (alice, _) = alice().await;
    let phone = device(&alice).await;
    let mut stale = change(&alice, add(&alice, &AccountKey::generate(), None));
    stale.at = Timestamp::parse("2020-01-01T00:00:00Z").unwrap();
    let stale = signed(stale, phone.public().device_id(), &phone);
    let answer = reqwest::Client::new()
        .post(format!("{}/fed/v1/orgs/acme/devices", alice.url()))
        .json(&json!(stale))
        .send()
        .await
        .unwrap();
    assert_eq!(answer.status(), 400);
    let words: Value = answer.json().await.unwrap();
    let reason = words["error"].as_str().unwrap();
    assert!(reason.contains("too old or too far ahead"), "{words}");
    assert_eq!(lines(&alice, "warn"), [expected_refusal(&stale, reason)]);
}

/// An approval of a first device that is refused before any add is made writes its line, naming the approval.
#[tokio::test]
async fn a_refused_approval_of_a_first_device_writes_its_line() {
    let (alice, _) = alice().await;
    let phone = device(&alice).await;
    let approval = signed(
        change(
            &alice,
            add(&alice, &AccountKey::generate(), Some(Custody::Browser)),
        ),
        phone.public().device_id(),
        &phone,
    );
    let error = agency_core::devices::approve_first_device(&alice.node, approval.clone())
        .await
        .unwrap_err();
    assert_eq!(
        lines(&alice, "warn"),
        [expected_refusal(&approval, &error.message)]
    );
}

#[tokio::test]
async fn a_change_held_for_the_owners_presence_writes_why_and_an_applied_one_writes_nothing() {
    let (alice, _) = alice().await;
    let phone = device(&alice).await;
    let by_phone = |change: DeviceChange| signed(change, phone.public().device_id(), &phone);

    let file = by_phone(change(&alice, add(&alice, &AccountKey::generate(), None)));
    submit_device_change(&alice.node, file).await.unwrap();
    assert!(
        lines(&alice, "info").is_empty() && lines(&alice, "warn").is_empty(),
        "an applied change writes no line"
    );

    let hardware = by_phone(change(
        &alice,
        add(&alice, &AccountKey::generate(), Some(Custody::Hardware)),
    ));
    let named = |change: &Signed<DeviceChange>| {
        let DeviceOp::Add { device } = &change.body.op else {
            unreachable!()
        };
        format!(
            "an add of device {} for alice in acme, signed by {}",
            device.id, change.signer
        )
    };
    let held = named(&hardware);
    submit_device_change(&alice.node, hardware).await.unwrap();
    assert_eq!(
        lines(&alice, "info"),
        [held_line(
            &held,
            "it adds a key kept better than the key that signed it"
        )]
    );

    alice.root_keys.ask_presence(true);
    let asked = by_phone(change(&alice, add(&alice, &AccountKey::generate(), None)));
    let asked_named = named(&asked);
    submit_device_change(&alice.node, asked).await.unwrap();
    assert_eq!(
        lines(&alice, "info").last().unwrap(),
        &held_line(
            &asked_named,
            "the org's root key asks for the owner's presence"
        )
    );
    assert!(lines(&alice, "warn").is_empty());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]
    /// Whatever a change carries (any label, well formed or not, any custody, fresh or stale), the lines written for
    /// it hold no key, no signature and no label: only ids and the reason.
    #[test]
    fn a_line_holds_no_key_signature_or_label(label in "LABEL-(\\PC|\\n|\\t){0,90}", custody in prop::option::of(prop_oneof![Just(Custody::File), Just(Custody::Browser), Just(Custody::Hardware)]), is_stale in any::<bool>()) {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let (alice, _) = alice().await;
            let phone = device(&alice).await;
            let laptop = AccountKey::generate();
            let mut new = Device::new(laptop.public().device_id(), label.clone(), laptop.public(), now(&alice));
            new.custody = custody;
            let mut asked = change(&alice, DeviceOp::Add { device: Box::new(new) });
            if is_stale {
                asked.at = Timestamp::parse("2020-01-01T00:00:00Z").unwrap();
            }
            let sent = signed(asked, phone.public().device_id(), &phone);
            let _ = submit_device_change(&alice.node, sent.clone()).await;
            let written: Vec<String> = lines(&alice, "warn").into_iter().chain(lines(&alice, "info")).collect();
            for line in &written {
                for secret in [laptop.public().encoded(), phone.public().encoded(), sent.signature.clone()] {
                    prop_assert!(!line.contains(&secret), "{line}");
                }
                prop_assert!(!line.contains("LABEL-"), "{line}");
            }
            Ok(())
        })?;
    }
}
