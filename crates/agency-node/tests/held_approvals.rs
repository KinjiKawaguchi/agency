//! The owner's device approves a held change (agency#2794, docs/protocol.md, "An approval of a held change"): the root's
//! node signs a held change on an approval from one of the owner's devices, only where the owner turned approvals on and
//! the root key asks for no presence, only for a kind and custody its own table allows, only for the change as it holds
//! it, and only once for each approval. Each test holds one of these conditions.
mod common;

use agency_core::held_approvals::{self, MOST_APPROVALS_PER_MINUTE};
use agency_core::pending_root::{self, PendingRootChange, SigningMark, UsedApproval};
use agency_core::talk_custody_changes::{self, TalkCustodyChange};
use agency_core::ErrorKind;
use agency_proto::held_approval::{held_change_digest, HeldApproval, HeldApprovalTerms};
use agency_proto::root_change::RootAnswer;
use agency_proto::{AccountKey, Custody, Kind, Signed, Timestamp};
use common::access::{access_token, PUBLIC_HOST};
use common::guests::with_guest_and_runtime;
use common::{id, put_org_in_units, Running, TOKEN};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU32, Ordering};

const OWNER: &str = "alice@example.com";
const BROWSERS: [Custody; 2] = [Custody::Hardware, Custody::Browser];

static NEXT_ONCE: AtomicU32 = AtomicU32::new(1);

/// A one-time id no other approval of this run has.
fn once() -> String {
    format!("{:032x}", NEXT_ONCE.fetch_add(1, Ordering::Relaxed))
}

/// A device change of alice's, signed by `by` (a device key) or, for her first device, by her account key, sent to her
/// node.
async fn send_device_change(alice: &Running, op: agency_proto::DeviceOp, by: Option<&AccountKey>) {
    let now = Timestamp::parse(&alice.node.now_text()).unwrap();
    let change = agency_proto::DeviceChange {
        org: id("acme"),
        account: id("alice"),
        op,
        at: now,
    };
    let signed = match by {
        Some(device) => Signed::sign(Kind::Device, change, device.public().device_id(), device),
        None => Signed::sign(Kind::Device, change, id("alice"), alice.node.key()),
    }
    .unwrap();
    agency_core::devices::submit_device_change(&alice.node, signed)
        .await
        .unwrap();
}

/// Adds a device of alice's that keeps its key as `custody`, and signs what is held with presence.
async fn add_device(alice: &Running, key: &AccountKey, custody: Custody, by: Option<&AccountKey>) {
    let now = Timestamp::parse(&alice.node.now_text()).unwrap();
    let device =
        agency_proto::Device::new(key.public().device_id(), "Device".into(), key.public(), now)
            .with_custody(custody);
    let op = agency_proto::DeviceOp::Add {
        device: Box::new(device),
    };
    send_device_change(alice, op, by).await;
    alice.root_keys.ask_presence(true);
    let ids: Vec<String> = waiting(alice).into_iter().map(|one| one.id).collect();
    pending_root::sign_held(&alice.node, &id("acme"), &ids)
        .await
        .unwrap();
    alice.root_keys.ask_presence(false);
}

/// Alice's node behind Access, the root of acme written in units with her team `app`, with a phone (hardware), a browser
/// and a laptop (a file key) of hers listed, approvals turned on, and a root key that asks for no presence.
async fn ready() -> (Running, AccountKey, AccountKey, AccountKey) {
    let (alice, _, _) = with_guest_and_runtime().await;
    let (phone, browser, laptop) = (
        AccountKey::generate(),
        AccountKey::generate(),
        AccountKey::generate(),
    );
    add_device(&alice, &phone, Custody::Hardware, None).await;
    add_device(&alice, &browser, Custody::Browser, Some(&phone)).await;
    add_device(&alice, &laptop, Custody::File, Some(&phone)).await;
    let units = json!([
        { "id": "product", "label": "Product", "head": "alice" },
        { "id": "app", "label": "App", "parent": "product", "team": { "node": alice.url() } },
    ]);
    put_org_in_units(&alice, units, json!([]), &[("alice", "product")], "product");
    held_approvals::set(&alice.node, &id("acme"), true).unwrap();
    (alice, phone, browser, laptop)
}

fn waiting(alice: &Running) -> Vec<PendingRootChange> {
    pending_root::waiting(&alice.node).unwrap()
}

/// Asks to let browsers write to app's agents: held whatever the root key asks, and its handle.
fn hold_browsers(alice: &Running) -> String {
    let change = TalkCustodyChange {
        team: id("app"),
        custody: BROWSERS.to_vec(),
    };
    match talk_custody_changes::request(&alice.node, &id("acme"), change).unwrap() {
        RootAnswer::Pending(held) => held.pending,
        RootAnswer::Signed(_) => panic!("letting browsers write is held"),
    }
}

fn written_by(alice: &Running) -> Option<Vec<Custody>> {
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    doc.body.talk_custody(&id("app"))
}

fn version(alice: &Running) -> u64 {
    alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
        .version
}

/// The approval a device makes of what it was shown: the digest is the device's own, of the fields of `terms.change`.
fn approval_of(terms: &HeldApprovalTerms, key: &AccountKey, alice: &Running) -> HeldApproval {
    let now = agency_proto::clock::parse(&alice.node.now_text()).unwrap();
    HeldApproval {
        org: terms.org.clone(),
        root: terms.root.clone(),
        account: terms.account.clone(),
        device: key.public().device_id(),
        handle: terms.change.id.clone(),
        change: held_change_digest(&terms.change).unwrap(),
        after: terms.after,
        after_digest: terms.after_digest.clone(),
        once: once(),
        at: Timestamp::parse(&agency_proto::clock::format(now)).unwrap(),
        ends: Timestamp::parse(&agency_proto::clock::format(
            now + agency_proto::clock::Duration::minutes(5),
        ))
        .unwrap(),
    }
}

fn signed(approval: HeldApproval, key: &AccountKey) -> Signed<HeldApproval> {
    let signer = approval.device.clone();
    Signed::sign(Kind::HeldApproval, approval, signer, key).unwrap()
}

/// Reads the terms of `handle` and has `key`'s device approve them.
async fn approve(alice: &Running, handle: &str, key: &AccountKey) -> agency_core::Result<u64> {
    let terms = held_approvals::terms(&alice.node, &id("acme"), handle)?;
    let approval = signed(approval_of(&terms, key, alice), key);
    held_approvals::approve(&alice.node, &id("acme"), handle, &approval)
        .await
        .map(|approved| approved.version)
}

async fn call(running: &Running, path: &str, body: Option<Value>) -> (u16, Value) {
    let method = if body.is_some() {
        reqwest::Method::POST
    } else {
        reqwest::Method::GET
    };
    let mut request = reqwest::Client::new()
        .request(method, format!("{}{path}", running.url()))
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1")
        .header("cf-access-jwt-assertion", access_token(OWNER, |_| {}))
        .header("x-agency-token", TOKEN);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

/// The ticket's case: letting browsers write, which a root key that asks for nothing never signs, is signed on the
/// phone's approval, as one version, and the owner's other devices see it.
#[tokio::test]
async fn the_phone_approves_letting_browsers_write_and_the_node_signs_it() {
    let (alice, phone, _, _) = ready().await;
    let handle = hold_browsers(&alice);
    let before = version(&alice);
    let signed_in = approve(&alice, &handle, &phone).await.unwrap();
    assert_eq!(signed_in, before + 1, "one version");
    assert_eq!(written_by(&alice), Some(BROWSERS.to_vec()));
    assert!(waiting(&alice).is_empty(), "nothing waits any more");
    let used = held_approvals::used(&alice.node).unwrap();
    assert_eq!(used.len(), 1, "{used:?}");
    assert_eq!(used[0].device, phone.public().device_id());
    assert_eq!(used[0].version, signed_in);
    assert!(
        alice
            .root_keys
            .prompts()
            .iter()
            .all(|one| !one.contains("browsers")),
        "no presence prompt"
    );
}

/// Once the node signs a held change on an approval, the owner's devices are told so once: which device approved it, the
/// version it signed, and what the change was (the node does not hide titles).
#[tokio::test]
async fn the_owner_is_told_once_that_a_device_approved_a_held_change_and_what_it_was() {
    use agency_core::notice::NoticeKind;
    use agency_core::push::notify_waiting;
    let (alice, phone, _, _) = ready().await;
    let token = json!({ "token": "ab12".repeat(16), "environment": "sandbox", "label": "iPhone", "events": ["root"] });
    let (status, answer) = call(&alice, "/api/push/tokens", Some(token)).await;
    assert_eq!(status, 200, "{answer}");
    notify_waiting(&alice.node).await.unwrap();
    let handle = hold_browsers(&alice);
    let signed_in = approve(&alice, &handle, &phone).await.unwrap();
    notify_waiting(&alice.node).await.unwrap();
    notify_waiting(&alice.node).await.unwrap();
    let told: Vec<NoticeKind> = alice
        .notifier
        .0
        .lock()
        .unwrap()
        .sent
        .iter()
        .map(|(_, notice)| notice.kind.clone())
        .filter(|kind| matches!(kind, NoticeKind::RootApproved { .. }))
        .collect();
    assert_eq!(told.len(), 1, "once: {told:?}");
    let NoticeKind::RootApproved {
        org,
        device,
        version,
        what,
        ..
    } = &told[0]
    else {
        unreachable!()
    };
    assert_eq!(org, &id("acme"));
    assert_eq!(device, &phone.public().device_id());
    assert_eq!(*version, signed_in);
    assert!(
        what.is_some(),
        "the change is named where titles are not hidden: {told:?}"
    );
}

/// The node's table decides, by the change it holds: a browser never approves what lets browsers write.
#[tokio::test]
async fn a_browser_never_approves_letting_browsers_write() {
    let (alice, _, browser, laptop) = ready().await;
    let handle = hold_browsers(&alice);
    for (key, who) in [(&browser, "browser"), (&laptop, "file key")] {
        let error = approve(&alice, &handle, key).await.unwrap_err();
        assert_eq!(error.kind, ErrorKind::Forbidden, "{who}: {error:?}");
    }
    assert_eq!(written_by(&alice), None);
    assert_eq!(waiting(&alice).len(), 1, "it still waits");
}

/// A refusal for want of custody names the custody the change needs, and the node's log keeps it with the org, the device
/// and the reason.
#[tokio::test]
async fn a_refused_approval_names_the_custody_it_needs_and_is_logged() {
    let (alice, _, browser, _) = ready().await;
    let handle = hold_browsers(&alice);
    let error = approve(&alice, &handle, &browser).await.unwrap_err();
    assert_eq!(
        error.message,
        "this change is approved only from a device whose key is kept as hardware"
    );
    let log = std::fs::read_to_string(alice.data_dir().join("logs/node.jsonl")).unwrap();
    let said = format!(
        "refused an approval of a held change of acme from device {}: {}",
        browser.public().device_id(),
        error.message
    );
    let logged = log
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .any(|line| line["level"] == "warn" && line["message"] == said.as_str());
    assert!(logged, "{log}");
}

/// The device rule applied to the approver: removing a browser of alice's, sent from her laptop (a file key, which
/// never makes such a change pass), is approved by another browser, and removing the phone is not.
#[tokio::test]
async fn removing_a_device_needs_an_approver_of_at_least_its_custody() {
    let (alice, phone, browser, laptop) = ready().await;
    let other_browser = AccountKey::generate();
    add_device(&alice, &other_browser, Custody::Browser, Some(&phone)).await;
    let remove = |key: &AccountKey| agency_proto::DeviceOp::Remove {
        device: key.public().device_id(),
    };
    send_device_change(&alice, remove(&phone), Some(&laptop)).await;
    let phone_removal = waiting(&alice)[0].id.clone();
    let error = approve(&alice, &phone_removal, &browser).await.unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::Forbidden,
        "a browser removes no phone: {error:?}"
    );
    pending_root::refuse(&alice.node, &phone_removal).unwrap();
    send_device_change(&alice, remove(&other_browser), Some(&laptop)).await;
    let browser_removal = waiting(&alice)[0].id.clone();
    approve(&alice, &browser_removal, &browser).await.unwrap();
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    assert!(doc.body.revoked.contains(&other_browser.public()));
}

/// A device a change removed approves nothing after it, even with an approval it made before.
#[tokio::test]
async fn an_approver_that_an_earlier_change_removed_approves_nothing_after_it() {
    let (alice, phone, _, laptop) = ready().await;
    let handle = hold_browsers(&alice);
    let early = held_approvals::terms(&alice.node, &id("acme"), &handle).unwrap();
    let early = signed(approval_of(&early, &phone, &alice), &phone);
    let removal = agency_proto::DeviceOp::Remove {
        device: phone.public().device_id(),
    };
    send_device_change(&alice, removal, Some(&laptop)).await;
    let removal = waiting(&alice)
        .into_iter()
        .find(|one| one.id != handle)
        .unwrap()
        .id;
    approve(&alice, &removal, &phone).await.unwrap();
    let error = held_approvals::approve(&alice.node, &id("acme"), &handle, &early)
        .await
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Unauthorized, "{error:?}");
    let error = approve(&alice, &handle, &phone).await.unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::Unauthorized,
        "a fresh one too: {error:?}"
    );
    assert_eq!(written_by(&alice), None);
}

/// The device digests what it showed. Terms changed on the way (another list of custodies) make an approval the
/// node refuses, and nothing is signed.
#[tokio::test]
async fn an_approval_of_fields_other_than_the_nodes_is_refused() {
    let (alice, phone, _, _) = ready().await;
    let handle = hold_browsers(&alice);
    let mut terms = held_approvals::terms(&alice.node, &id("acme"), &handle).unwrap();
    terms.change.custody = Some(vec![Custody::Hardware]);
    let approval = signed(approval_of(&terms, &phone, &alice), &phone);
    let error = held_approvals::approve(&alice.node, &id("acme"), &handle, &approval)
        .await
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Unauthorized, "{error:?}");
    assert_eq!(written_by(&alice), None);
}

/// An approval signs one version at most. Used once, it is refused again; and an approval spent on a version that
/// was never published (the node stopped in between) is refused too, while the change waits for a new one.
#[tokio::test]
async fn an_approval_signs_one_version_at_most() {
    let (alice, phone, _, _) = ready().await;
    let handle = hold_browsers(&alice);
    let terms = held_approvals::terms(&alice.node, &id("acme"), &handle).unwrap();
    let approval = signed(approval_of(&terms, &phone, &alice), &phone);
    let spent = waiting(&alice).into_iter().next().unwrap();
    let stopped = PendingRootChange {
        signing: Some(SigningMark {
            version: version(&alice) + 1,
            digest: "0".repeat(64),
        }),
        approvals: vec![UsedApproval {
            once: approval.body.once.clone(),
            device: phone.public().device_id(),
            version: version(&alice) + 1,
        }],
        ..spent
    };
    alice.node.store().put_pending_root(&stopped).unwrap();
    assert_eq!(
        waiting(&alice).len(),
        1,
        "a mark of a version never published leaves it waiting"
    );
    let error = held_approvals::approve(&alice.node, &id("acme"), &handle, &approval)
        .await
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "spent: {error:?}");
    let before = version(&alice);
    let fresh = signed(approval_of(&terms, &phone, &alice), &phone);
    held_approvals::approve(&alice.node, &id("acme"), &handle, &fresh)
        .await
        .unwrap();
    assert_eq!(version(&alice), before + 1);
    let again = held_approvals::approve(&alice.node, &id("acme"), &handle, &fresh).await;
    assert!(
        again.is_err(),
        "the change is signed, and the approval spent"
    );
    assert_eq!(version(&alice), before + 1, "never a second version");
}

/// The approval binds the newest version: a version signed after it was made leaves it good for nothing.
#[tokio::test]
async fn an_approval_made_before_another_version_is_refused() {
    let (alice, phone, _, _) = ready().await;
    let handle = hold_browsers(&alice);
    let terms = held_approvals::terms(&alice.node, &id("acme"), &handle).unwrap();
    let approval = signed(approval_of(&terms, &phone, &alice), &phone);
    let change = TalkCustodyChange {
        team: id("app"),
        custody: vec![Custody::Hardware],
    };
    talk_custody_changes::request(&alice.node, &id("acme"), change).unwrap();
    let error = held_approvals::approve(&alice.node, &id("acme"), &handle, &approval)
        .await
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Unauthorized, "{error:?}");
}

/// The opt-in: off, nothing is signed on an approval; a root key that asks for presence cannot be turned on, and one
/// that starts asking stops every approval.
#[tokio::test]
async fn approvals_sign_nothing_unless_turned_on_and_the_root_key_asks_nothing() {
    let (alice, phone, _, _) = ready().await;
    let handle = hold_browsers(&alice);
    held_approvals::set(&alice.node, &id("acme"), false).unwrap();
    let error = approve(&alice, &handle, &phone).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "off: {error:?}");
    alice.root_keys.ask_presence(true);
    let error = held_approvals::set(&alice.node, &id("acme"), true).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
    alice.root_keys.ask_presence(false);
    held_approvals::set(&alice.node, &id("acme"), true).unwrap();
    alice.root_keys.ask_presence(true);
    let error = approve(&alice, &handle, &phone).await.unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::Conflict,
        "a key that asks: {error:?}"
    );
    assert_eq!(written_by(&alice), None);
}

/// A kind the table does not list is never signed on an approval, whatever the device.
#[tokio::test]
async fn a_kind_off_the_table_is_never_signed_on_an_approval() {
    let (alice, phone, _, _) = ready().await;
    let handle = hold_browsers(&alice);
    let held = waiting(&alice).into_iter().next().unwrap();
    let unlisted = PendingRootChange {
        change: pending_root::RootChange::Unit {
            held: Box::new(alice.node.store().load_org(&id("acme")).unwrap().unwrap()),
            changes: vec!["a change".into()],
        },
        ..held
    };
    alice.node.store().put_pending_root(&unlisted).unwrap();
    let error = held_approvals::terms(&alice.node, &id("acme"), &handle).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Forbidden, "{error:?}");
    let desk = unlisted.as_ref_for_desk();
    let now = agency_proto::clock::parse(&alice.node.now_text()).unwrap();
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let approval = HeldApproval {
        org: id("acme"),
        root: doc.body.root.public_key.clone(),
        account: doc.body.root.account.clone(),
        device: phone.public().device_id(),
        handle: handle.clone(),
        change: held_change_digest(&desk).unwrap(),
        after: doc.body.version,
        after_digest: doc.digest(),
        once: once(),
        at: Timestamp::parse(&agency_proto::clock::format(now)).unwrap(),
        ends: Timestamp::parse(&agency_proto::clock::format(
            now + agency_proto::clock::Duration::minutes(5),
        ))
        .unwrap(),
    };
    let error =
        held_approvals::approve(&alice.node, &id("acme"), &handle, &signed(approval, &phone))
            .await
            .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Forbidden, "{error:?}");
}

/// At most so many approvals of an org are looked at in a minute, refused ones included.
#[tokio::test]
async fn approvals_are_limited_in_a_minute_and_looked_at_again_once_it_passed() {
    let (alice, _, browser, _) = ready().await;
    let handle = hold_browsers(&alice);
    for _ in 0..MOST_APPROVALS_PER_MINUTE {
        let error = approve(&alice, &handle, &browser).await.unwrap_err();
        assert_eq!(error.kind, ErrorKind::Forbidden, "{error:?}");
    }
    let error = approve(&alice, &handle, &browser).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::TooMany, "{error:?}");
    alice
        .clock
        .advance(agency_proto::clock::Duration::seconds(60));
    let error = approve(&alice, &handle, &browser).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Forbidden, "a minute on: {error:?}");
}

/// The routes: `/api/about` lists `heldApprovals` and `/api/me` gives the owner `rootApprovals` (empty before any), the
/// owner reads the terms and sends the approval, and `/api/me` then names the device it was signed on.
#[tokio::test]
async fn the_owner_approves_over_the_routes_and_every_device_sees_it() {
    let (alice, phone, _, _) = ready().await;
    let (status, about) = call(&alice, "/api/about", None).await;
    assert_eq!(status, 200, "{about}");
    assert!(
        about["capabilities"]
            .as_array()
            .unwrap()
            .contains(&json!("heldApprovals")),
        "{about}"
    );
    let (status, me) = call(&alice, "/api/me", None).await;
    assert_eq!(status, 200, "{me}");
    assert_eq!(
        me["rootApprovals"],
        json!([]),
        "present though empty, for a client to know: {me}"
    );
    let handle = hold_browsers(&alice);
    let path = format!("/api/orgs/acme/root-changes/{handle}");
    let (status, terms) = call(&alice, &format!("{path}/approval"), None).await;
    assert_eq!(status, 200, "{terms}");
    assert_eq!(terms["custody"], "hardware", "{terms}");
    let terms: HeldApprovalTerms = serde_json::from_value(terms).unwrap();
    let approval = signed(approval_of(&terms, &phone, &alice), &phone);
    let (status, answer) = call(
        &alice,
        &format!("{path}/approve"),
        Some(serde_json::to_value(&approval).unwrap()),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["version"], version(&alice));
    let (status, me) = call(&alice, "/api/me", None).await;
    assert_eq!(status, 200, "{me}");
    assert_eq!(
        me["rootApprovals"][0]["device"],
        json!(phone.public().device_id()),
        "{me}"
    );
    assert_eq!(me["rootApprovals"][0]["kind"], "setTalkCustody", "{me}");
    let (status, again) = call(
        &alice,
        &format!("{path}/approve"),
        Some(serde_json::to_value(&approval).unwrap()),
    )
    .await;
    assert_eq!(status, 404, "the change no longer waits: {again}");
}

/// Puts `change` in the place of the held change `handle`, as if the owner's app had asked for it: a change that a root key
/// asking for nothing signs at once is never held otherwise.
fn hold_instead(alice: &Running, handle: &str, change: agency_core::owner_changes::OwnerChange) {
    let held = waiting(alice)
        .into_iter()
        .find(|one| one.id == handle)
        .unwrap();
    let replaced = PendingRootChange {
        change: pending_root::RootChange::Owner(change),
        ..held
    };
    alice.node.store().put_pending_root(&replaced).unwrap();
}

/// The node takes the higher of its table and of what the version it signs needs: a unit's weekly budget is a browser's
/// kind, but a budget given where the unit had none needs the hardware.
#[tokio::test]
async fn a_budget_given_needs_the_hardware_though_its_kind_is_a_browsers() {
    let (alice, phone, browser, _) = ready().await;
    let handle = hold_browsers(&alice);
    hold_instead(
        &alice,
        &handle,
        agency_core::owner_changes::OwnerChange::SetUnitBudget {
            by: id("alice"),
            unit: id("app"),
            weekly_budget_usd: 500,
        },
    );
    let terms = held_approvals::terms(&alice.node, &id("acme"), &handle).unwrap();
    assert_eq!(terms.custody, Custody::Browser, "the table's row");
    let error = approve(&alice, &handle, &browser).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Forbidden, "{error:?}");
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    assert_eq!(doc.body.unit_budget(&id("app")), None);
    approve(&alice, &handle, &phone).await.unwrap();
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    assert_eq!(doc.body.unit_budget(&id("app")), Some(500));
}

/// A change that no longer holds when it is signed is dropped and said so, and nothing is signed.
#[tokio::test]
async fn a_change_that_no_longer_holds_is_dropped_not_signed() {
    let (alice, phone, _, _) = ready().await;
    let handle = hold_browsers(&alice);
    hold_instead(
        &alice,
        &handle,
        agency_core::owner_changes::OwnerChange::ClearUnitBudget {
            by: id("alice"),
            unit: id("app"),
        },
    );
    let before = version(&alice);
    let error = approve(&alice, &handle, &phone).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
    assert_eq!(version(&alice), before);
    assert!(waiting(&alice).is_empty(), "dropped");
}

/// Approvals are turned on only on the node that holds the org's root key, and a node that no longer holds it signs
/// nothing on one.
#[tokio::test]
async fn approvals_are_only_for_the_node_that_holds_the_root_key() {
    let (alice, phone, _, _) = ready().await;
    let handle = hold_browsers(&alice);
    held_approvals::set(&alice.node, &id("acme"), false).unwrap();
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    use agency_core::ports::RootKeys;
    alice
        .root_keys
        .forget(&id("acme"), &doc.body.root.public_key)
        .unwrap();
    let error = held_approvals::set(&alice.node, &id("acme"), true).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Forbidden, "{error:?}");
    assert!(!held_approvals::is_on(&alice.node, &id("acme")));
    alice
        .node
        .update_config(|config| config.root_approvals.push(id("acme")))
        .unwrap();
    let error = approve(&alice, &handle, &phone).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
}

/// A held change is found under its own org only: its handle, under another org's address whose approvals are on too,
/// names nothing there, and an approval made under that org signs nothing in either.
#[tokio::test]
async fn a_held_change_is_approved_only_under_its_own_org() {
    let (alice, phone, _, _) = ready().await;
    let handle = hold_browsers(&alice);
    agency_core::orgs::create(&alice.node, id("beta"), "Beta".into()).unwrap();
    held_approvals::set(&alice.node, &id("beta"), true).unwrap();
    let (acme_before, beta_before) = (version(&alice), beta_version(&alice));

    let error = held_approvals::terms(&alice.node, &id("beta"), &handle).unwrap_err();
    assert_eq!(error.kind, ErrorKind::NotFound, "{error:?}");
    // What a device would sign under beta's address for acme's change: beta's root and newest, acme's handle and fields.
    let acme_terms = held_approvals::terms(&alice.node, &id("acme"), &handle).unwrap();
    let beta = alice.node.store().load_org(&id("beta")).unwrap().unwrap();
    let crossed = HeldApprovalTerms {
        org: id("beta"),
        root: beta.body.root.public_key.clone(),
        account: beta.body.root.account.clone(),
        after: beta.body.version,
        after_digest: beta.digest(),
        ..acme_terms
    };
    let approval = signed(approval_of(&crossed, &phone, &alice), &phone);
    let error = held_approvals::approve(&alice.node, &id("beta"), &handle, &approval)
        .await
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::NotFound, "{error:?}");

    assert_eq!(
        (version(&alice), beta_version(&alice)),
        (acme_before, beta_before),
        "nothing is signed"
    );
    assert!(
        waiting(&alice).iter().any(|one| one.id == handle),
        "acme's change still waits"
    );
}

fn beta_version(alice: &Running) -> u64 {
    alice
        .node
        .store()
        .load_org(&id("beta"))
        .unwrap()
        .unwrap()
        .body
        .version
}
