//! A draft of acme's next version and a device's approval of it, on alice's node behind Access.
use super::access::{access_token, PUBLIC_HOST};
use super::guests::with_guest_and_runtime;
use super::{id, put_org_in_units, Running, TOKEN};
use agency_core::draft_approvals::{self, Approved};
use agency_core::draft_presence::Asker;
use agency_core::held_approvals;
use agency_proto::root_approval::{words_digest, DraftApproval, DraftApprovalTerms, RootApproval};
use agency_proto::{AccountKey, Custody, Kind, OrgDefinition, Signed, Timestamp};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU32, Ordering};

pub const OWNER: &str = "alice@example.com";

static NEXT_ONCE: AtomicU32 = AtomicU32::new(1);

/// A one-time id no other approval of this run has.
pub fn once() -> String {
    format!("{:032x}", NEXT_ONCE.fetch_add(1, Ordering::Relaxed))
}

/// Adds a device of alice's that keeps its key as `custody`, signed by her account key for the first and by `by` after.
pub async fn add_device(
    alice: &Running,
    key: &AccountKey,
    custody: Custody,
    by: Option<&AccountKey>,
) {
    let now = Timestamp::parse(&alice.node.now_text()).unwrap();
    let device = agency_proto::Device::new(
        key.public().device_id(),
        "Device".into(),
        key.public(),
        now.clone(),
    )
    .with_custody(custody);
    let change = agency_proto::DeviceChange {
        org: id("acme"),
        account: id("alice"),
        op: agency_proto::DeviceOp::Add {
            device: Box::new(device),
        },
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
    alice.root_keys.ask_presence(true);
    let ids: Vec<String> = agency_core::pending_root::waiting(&alice.node)
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect();
    agency_core::pending_root::sign_held(&alice.node, &id("acme"), &ids)
        .await
        .unwrap();
    alice.root_keys.ask_presence(false);
}

/// Alice's node behind Access, the root of acme written with teams, with a phone (hardware), a browser and a laptop (a
/// file key) of hers listed.
pub async fn listed() -> (Running, AccountKey, AccountKey, AccountKey) {
    let (alice, _, _) = with_guest_and_runtime().await;
    let (phone, browser, laptop) = (
        AccountKey::generate(),
        AccountKey::generate(),
        AccountKey::generate(),
    );
    add_device(&alice, &phone, Custody::Hardware, None).await;
    add_device(&alice, &browser, Custody::Browser, Some(&phone)).await;
    add_device(&alice, &laptop, Custody::File, Some(&phone)).await;
    (alice, phone, browser, laptop)
}

/// Writes acme in units, with alice's team `app` under `product` and a weekly budget of 500 there.
pub fn put_in_units(alice: &Running) {
    let units = json!([
        { "id": "product", "label": "Product", "head": "alice", "weeklyBudgetUsd": 500 },
        { "id": "app", "label": "App", "parent": "product", "team": { "node": alice.url() } },
    ]);
    put_org_in_units(alice, units, json!([]), &[("alice", "product")], "product");
}

/// `listed`, with the org in units, approvals turned on, and a root key that asks for no presence.
pub async fn ready() -> (Running, AccountKey, AccountKey, AccountKey) {
    let (alice, phone, browser, laptop) = listed().await;
    put_in_units(&alice);
    held_approvals::set(&alice.node, &id("acme"), true).unwrap();
    (alice, phone, browser, laptop)
}

/// `body` numbered and linked as the next version after the newest, made now.
pub fn as_next(alice: &Running, mut body: OrgDefinition) -> OrgDefinition {
    let next = OrgDefinition::successor_of(&newest(alice), alice.node.now_text());
    body.version = next.version;
    body.prev = next.prev;
    body.at = next.at;
    body
}

pub fn newest(alice: &Running) -> agency_proto::org::SignedOrg {
    alice.node.store().load_org(&id("acme")).unwrap().unwrap()
}

/// The next version as an app drafts it: the newest, numbered after it, with `edit` applied to its JSON.
pub fn draft(alice: &Running, edit: impl FnOnce(&mut Value)) -> OrgDefinition {
    let current = newest(alice);
    let next = OrgDefinition::successor_of(&current, alice.node.now_text());
    let mut body = serde_json::to_value(&next).unwrap();
    edit(&mut body);
    serde_json::from_value(body).unwrap()
}

/// A draft that sets product's weekly budget to `usd`: raising it requires hardware.
pub fn budget_to(alice: &Running, usd: u32) -> OrgDefinition {
    draft(alice, |body| {
        body["units"][0]["weeklyBudgetUsd"] = json!(usd)
    })
}

/// A draft that renames the team: a browser may approve it.
pub fn renamed(alice: &Running) -> OrgDefinition {
    draft(alice, |body| {
        body["units"][1]["label"] = json!("Mobile app")
    })
}

/// The approval a device makes of what it was shown: the draft's digest and the digest of the words it showed.
pub fn approval_of(terms: &DraftApprovalTerms, key: &AccountKey, alice: &Running) -> RootApproval {
    let now = agency_proto::clock::parse(&alice.node.now_text()).unwrap();
    let at = |minutes: i64| {
        let time = now + agency_proto::clock::Duration::minutes(minutes);
        Timestamp::parse(&agency_proto::clock::format(time)).unwrap()
    };
    RootApproval {
        org: terms.org.clone(),
        root: terms.root.clone(),
        account: terms.account.clone(),
        device: key.public().device_id(),
        after: terms.after,
        after_digest: terms.after_digest.clone(),
        draft: terms.draft.clone(),
        words: words_digest(&terms.words),
        once: once(),
        at: at(0),
        ends: at(5),
    }
}

pub fn signed(approval: RootApproval, key: &AccountKey) -> Signed<RootApproval> {
    let signer = approval.device.clone();
    Signed::sign(Kind::RootApproval, approval, signer, key).unwrap()
}

/// Sends `draft` with `approval`, as the route does.
pub async fn send(
    alice: &Running,
    draft: &OrgDefinition,
    approval: Signed<RootApproval>,
) -> agency_core::Result<u64> {
    let input = DraftApproval {
        draft: draft.clone(),
        approval,
    };
    draft_approvals::approve(&alice.node, &id("acme"), &input, Asker::default())
        .await
        .map(|approved| match approved {
            Approved::Signed(approved) => approved.version,
            Approved::Asked(_) => panic!("the owner is asked on the screen"),
        })
}

/// Reads the terms of `draft` and has `key`'s device approve them.
pub async fn approve(
    alice: &Running,
    draft: &OrgDefinition,
    key: &AccountKey,
) -> agency_core::Result<u64> {
    let terms = draft_approvals::terms(&alice.node, &id("acme"), draft, Asker::default())?;
    send(alice, draft, signed(approval_of(&terms, key, alice), key)).await
}

pub async fn call(running: &Running, path: &str, body: &Value) -> (u16, Value) {
    let request = reqwest::Client::new().post(format!("{}{path}", running.url()));
    answer(request.header("x-agency-token", TOKEN).json(body)).await
}

pub async fn read(running: &Running, path: &str) -> (u16, Value) {
    answer(reqwest::Client::new().get(format!("{}{path}", running.url()))).await
}

/// Sends `request` as the owner, signed in through Access.
pub async fn answer(request: reqwest::RequestBuilder) -> (u16, Value) {
    let response = request
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1")
        .header("cf-access-jwt-assertion", access_token(OWNER, |_| {}))
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}
