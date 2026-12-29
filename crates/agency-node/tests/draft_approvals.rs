//! The owner's device approves a draft of the org (agency#4220, docs/protocol.md, "An approval from the owner's device"):
//! the root's node words a draft the owner made in an app, and signs it as the next version on an approval from one of
//! the owner's devices, only where the owner turned approvals on and the root key asks for no presence, only for the
//! custody the draft needs, only for the draft and words the approval names, only onto the version it binds, and only
//! once for each approval. Each test holds one of these conditions.
mod common;

use agency_core::draft_approvals::{self, SpentDraftApproval};
use agency_core::held_approvals;
use agency_core::unit_delegations;
use agency_core::ErrorKind;
use agency_proto::root_approval::{words_digest, DraftApproval, DraftApprovalTerms, RootApproval};
use agency_proto::unit_keys::Delegation;
use agency_proto::{AccountKey, Custody, Kind, OrgDefinition, Signed, Timestamp};
use common::access::{access_token, PUBLIC_HOST};
use common::guests::with_guest_and_runtime;
use common::{id, put_org_in_units, Running, TOKEN};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU32, Ordering};

const OWNER: &str = "alice@example.com";

static NEXT_ONCE: AtomicU32 = AtomicU32::new(1);

/// A one-time id no other approval of this run has.
fn once() -> String {
    format!("{:032x}", NEXT_ONCE.fetch_add(1, Ordering::Relaxed))
}

/// Adds a device of alice's that keeps its key as `custody`, signed by her account key for the first and by `by` after.
async fn add_device(alice: &Running, key: &AccountKey, custody: Custody, by: Option<&AccountKey>) {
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
async fn listed() -> (Running, AccountKey, AccountKey, AccountKey) {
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
fn put_in_units(alice: &Running) {
    let units = json!([
        { "id": "product", "label": "Product", "head": "alice", "weeklyBudgetUsd": 500 },
        { "id": "app", "label": "App", "parent": "product", "team": { "node": alice.url() } },
    ]);
    put_org_in_units(alice, units, json!([]), &[("alice", "product")], "product");
}

/// `listed`, with the org in units, approvals turned on, and a root key that asks for no presence.
async fn ready() -> (Running, AccountKey, AccountKey, AccountKey) {
    let (alice, phone, browser, laptop) = listed().await;
    put_in_units(&alice);
    held_approvals::set(&alice.node, &id("acme"), true).unwrap();
    (alice, phone, browser, laptop)
}

/// `body` numbered and linked as the next version after the newest, made now.
fn as_next(alice: &Running, mut body: OrgDefinition) -> OrgDefinition {
    let next = OrgDefinition::successor_of(&newest(alice), alice.node.now_text());
    body.version = next.version;
    body.prev = next.prev;
    body.at = next.at;
    body
}

fn newest(alice: &Running) -> agency_proto::org::SignedOrg {
    alice.node.store().load_org(&id("acme")).unwrap().unwrap()
}

/// The next version as an app drafts it: the newest, numbered after it, with `edit` applied to its JSON.
fn draft(alice: &Running, edit: impl FnOnce(&mut Value)) -> OrgDefinition {
    let current = newest(alice);
    let next = OrgDefinition::successor_of(&current, alice.node.now_text());
    let mut body = serde_json::to_value(&next).unwrap();
    edit(&mut body);
    serde_json::from_value(body).unwrap()
}

/// A draft that lowers product's weekly budget to `usd`: a browser's to approve.
fn budget_to(alice: &Running, usd: u32) -> OrgDefinition {
    draft(alice, |body| {
        body["units"][0]["weeklyBudgetUsd"] = json!(usd)
    })
}

/// A draft that renames the team: the hardware's to approve.
fn renamed(alice: &Running) -> OrgDefinition {
    draft(alice, |body| {
        body["units"][1]["label"] = json!("Mobile app")
    })
}

/// The approval a device makes of what it was shown: the draft's digest and the digest of the words it showed.
fn approval_of(terms: &DraftApprovalTerms, key: &AccountKey, alice: &Running) -> RootApproval {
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

fn signed(approval: RootApproval, key: &AccountKey) -> Signed<RootApproval> {
    let signer = approval.device.clone();
    Signed::sign(Kind::RootApproval, approval, signer, key).unwrap()
}

/// Sends `draft` with `approval`, as the route does.
async fn send(
    alice: &Running,
    draft: &OrgDefinition,
    approval: Signed<RootApproval>,
) -> agency_core::Result<u64> {
    let input = DraftApproval {
        draft: draft.clone(),
        approval,
    };
    draft_approvals::approve(&alice.node, &id("acme"), &input)
        .await
        .map(|approved| approved.version)
}

/// Reads the terms of `draft` and has `key`'s device approve them.
async fn approve(
    alice: &Running,
    draft: &OrgDefinition,
    key: &AccountKey,
) -> agency_core::Result<u64> {
    let terms = draft_approvals::terms(&alice.node, &id("acme"), draft)?;
    send(alice, draft, signed(approval_of(&terms, key, alice), key)).await
}

async fn call(running: &Running, path: &str, body: &Value) -> (u16, Value) {
    let request = reqwest::Client::new().post(format!("{}{path}", running.url()));
    answer(request.header("x-agency-token", TOKEN).json(body)).await
}

async fn read(running: &Running, path: &str) -> (u16, Value) {
    answer(reqwest::Client::new().get(format!("{}{path}", running.url()))).await
}

/// Sends `request` as the owner, signed in through Access.
async fn answer(request: reqwest::RequestBuilder) -> (u16, Value) {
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

/// The ticket's case, over the routes: the owner renames a team in the app, reads the node's words for it, and the phone
/// approves it; the node signs exactly the draft as the next version, with no presence prompt.
#[tokio::test]
async fn the_phone_approves_a_draft_over_the_routes_and_the_node_signs_exactly_it() {
    let (alice, phone, _, _) = ready().await;
    let before = newest(&alice).body.version;
    let next = renamed(&alice);
    let (status, terms) = call(&alice, "/api/orgs/acme/draft", &json!(next)).await;
    assert_eq!(status, 200, "{terms}");
    let terms: DraftApprovalTerms = serde_json::from_value(terms).unwrap();
    assert_eq!(terms.custody, Custody::Hardware);
    assert_eq!(terms.after, before);
    assert_eq!(terms.words, [r#"units[app].label: "App" → "Mobile app""#]);
    let approval = signed(approval_of(&terms, &phone, &alice), &phone);
    let body = json!({ "draft": next, "approval": approval });
    let (status, answer) = call(&alice, "/api/orgs/acme/draft/approve", &body).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer, json!({ "org": "acme", "version": before + 1 }));
    let signed = newest(&alice);
    assert_eq!(signed.body, next, "the version is the draft, byte for byte");
    assert!(
        signed.verify(Kind::Org, &signed.body.root.public_key),
        "signed by the root key"
    );
    assert!(
        alice
            .root_keys
            .prompts()
            .iter()
            .all(|one| !one.contains("Mobile app")),
        "no presence prompt"
    );
    let log = std::fs::read_to_string(alice.data_dir().join("logs/node.jsonl")).unwrap();
    let said = format!(
        "signed a draft of acme as version {} on the approval of device {}",
        before + 1,
        phone.public().device_id()
    );
    assert!(log.contains(&said), "{log}");
}

/// What a client can do with nothing but the routes: it reads the newest version as it was signed, in units, edits that
/// JSON and names its digest, and the node takes the draft and words only what was edited. Refused while approvals are off.
#[tokio::test]
async fn a_client_makes_a_draft_from_what_the_base_route_gives_it() {
    let (alice, _, _, _) = ready().await;
    let (status, base) = read(&alice, "/api/orgs/acme/draft").await;
    assert_eq!(status, 200, "{base}");
    let current = newest(&alice);
    assert_eq!(
        base,
        json!({ "definition": current.body, "digest": current.digest() })
    );
    let mut next = base["definition"].clone();
    next["version"] = json!(current.body.version + 1);
    next["prev"] = base["digest"].clone();
    next["at"] = json!(alice.node.now_text());
    next["units"][1]["label"] = json!("Mobile app");
    let (status, terms) = call(&alice, "/api/orgs/acme/draft", &next).await;
    assert_eq!(status, 200, "{terms}");
    assert_eq!(
        terms["words"],
        json!([r#"units[app].label: "App" → "Mobile app""#])
    );
    held_approvals::set(&alice.node, &id("acme"), false).unwrap();
    let (status, refused) = read(&alice, "/api/orgs/acme/draft").await;
    assert_eq!(status, 409, "{refused}");
}

/// A browser approves what the table lets it (a budget made lower), and nothing it does not (a label); a file key
/// approves nothing.
#[tokio::test]
async fn a_browser_approves_only_what_the_draft_lets_a_browser_and_a_file_key_nothing() {
    let (alice, _, browser, laptop) = ready().await;
    let lower = budget_to(&alice, 300);
    let terms = draft_approvals::terms(&alice.node, &id("acme"), &lower).unwrap();
    assert_eq!(terms.custody, Custody::Browser);
    let error = approve(&alice, &lower, &laptop).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Forbidden, "a file key: {error:?}");
    let before = newest(&alice).body.version;
    let error = approve(&alice, &renamed(&alice), &browser)
        .await
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Forbidden, "a label: {error:?}");
    assert_eq!(
        error.message,
        "this change is approved only from a device whose key is kept as hardware"
    );
    let error = approve(&alice, &budget_to(&alice, 900), &browser)
        .await
        .unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::Forbidden,
        "a budget raised: {error:?}"
    );
    assert_eq!(newest(&alice).body.version, before, "nothing signed");
    assert_eq!(approve(&alice, &lower, &browser).await.unwrap(), before + 1);
}

/// The approval names the draft and the node's words: an approval of another draft, or of other words, is refused.
#[tokio::test]
async fn an_approval_of_another_draft_or_other_words_is_refused() {
    let (alice, phone, _, _) = ready().await;
    let next = renamed(&alice);
    let terms = draft_approvals::terms(&alice.node, &id("acme"), &next).unwrap();
    let other = budget_to(&alice, 300);
    let approval = signed(approval_of(&terms, &phone, &alice), &phone);
    let error = send(&alice, &other, approval).await.unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::Unauthorized,
        "another draft: {error:?}"
    );
    let mut words = terms.clone();
    words.words.push("change nothing else".into());
    let approval = signed(approval_of(&words, &phone, &alice), &phone);
    let error = send(&alice, &next, approval).await.unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::Unauthorized,
        "other words: {error:?}"
    );
    let log = std::fs::read_to_string(alice.data_dir().join("logs/node.jsonl")).unwrap();
    let said = format!(
        "refused an approval of a draft of acme from device {}: {}",
        phone.public().device_id(),
        error.message
    );
    assert!(log.contains(&said), "{log}");
}

/// An approval signs one version at most: a copy sent again after its version is out is refused, and so is one whose
/// `once` the node spent, as it is after it stopped between spending it and publishing.
#[tokio::test]
async fn an_approval_signs_one_version_at_most() {
    let (alice, phone, _, _) = ready().await;
    let next = renamed(&alice);
    let terms = draft_approvals::terms(&alice.node, &id("acme"), &next).unwrap();
    let approval = signed(approval_of(&terms, &phone, &alice), &phone);
    let version = send(&alice, &next, approval.clone()).await.unwrap();
    let error = send(&alice, &next, approval.clone()).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
    assert_eq!(newest(&alice).body.version, version);
    let spent = alice.node.store().draft_approvals().unwrap();
    assert_eq!(
        spent.get(&approval.body.once),
        Some(&SpentDraftApproval {
            org: id("acme"),
            device: phone.public().device_id(),
            version,
            ends: approval.body.ends.as_str().to_owned(),
        })
    );

    let lower = budget_to(&alice, 300);
    let terms = draft_approvals::terms(&alice.node, &id("acme"), &lower).unwrap();
    let approval = signed(approval_of(&terms, &phone, &alice), &phone);
    let mut stopped = spent;
    stopped.insert(
        approval.body.once.clone(),
        SpentDraftApproval {
            org: id("acme"),
            device: phone.public().device_id(),
            version: version + 1,
            ends: approval.body.ends.as_str().to_owned(),
        },
    );
    alice.node.store().save_draft_approvals(&stopped).unwrap();
    let error = send(&alice, &lower, approval).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
    assert_eq!(error.message, "this approval was used already");
    assert_eq!(newest(&alice).body.version, version, "nothing signed");
}

/// A draft follows the newest version: once another version is signed, the draft and its approval are refused.
#[tokio::test]
async fn a_draft_after_which_another_version_was_signed_is_refused() {
    let (alice, phone, browser, _) = ready().await;
    let next = renamed(&alice);
    let terms = draft_approvals::terms(&alice.node, &id("acme"), &next).unwrap();
    let approval = signed(approval_of(&terms, &phone, &alice), &phone);
    approve(&alice, &budget_to(&alice, 300), &browser)
        .await
        .unwrap();
    let error = send(&alice, &next, approval).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
    let error = draft_approvals::terms(&alice.node, &id("acme"), &next).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
}

/// A draft names the newest version twice, by its number and by its digest: one that has either wrong is refused.
#[tokio::test]
async fn a_draft_with_another_number_or_another_digest_of_the_newest_is_refused() {
    let (alice, _, _, _) = ready().await;
    let version = newest(&alice).body.version;
    for (field, value) in [
        ("version", json!(version + 2)),
        ("prev", json!("0".repeat(64))),
    ] {
        let mut body = serde_json::to_value(budget_to(&alice, 300)).unwrap();
        body[field] = value;
        let next: OrgDefinition = serde_json::from_value(body).unwrap();
        let error = draft_approvals::terms(&alice.node, &id("acme"), &next).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Conflict, "{field}: {error:?}");
        assert!(
            error.message.contains("does not follow the newest version"),
            "{field}: {error:?}"
        );
    }
}

/// A draft's time may be ahead of the node's clock by the skew of a minute, and by no more.
#[tokio::test]
async fn a_draft_is_taken_within_a_minute_ahead_of_the_clock_and_not_beyond() {
    let (alice, _, _, _) = ready().await;
    let made = |seconds: i64| {
        let now = agency_proto::clock::parse(&alice.node.now_text()).unwrap();
        let at = now + agency_proto::clock::Duration::seconds(seconds);
        let mut body = serde_json::to_value(budget_to(&alice, 300)).unwrap();
        body["at"] = json!(agency_proto::clock::format(at));
        let next: OrgDefinition = serde_json::from_value(body).unwrap();
        draft_approvals::terms(&alice.node, &id("acme"), &next)
    };
    made(30).unwrap();
    let error = made(180).unwrap_err();
    assert_eq!(error.kind, ErrorKind::BadRequest, "{error:?}");
    assert_eq!(error.message, "the draft is made ahead of the node's clock");
}

/// What the node never signs on an approval: a draft of another org, one that changes nothing, one that changes the
/// root's keys, and any draft while approvals are off.
#[tokio::test]
async fn drafts_the_node_never_signs_on_an_approval() {
    let (alice, phone, _, _) = ready().await;
    let terms = |draft: &OrgDefinition| draft_approvals::terms(&alice.node, &id("acme"), draft);
    let other = draft(&alice, |body| body["org"] = json!("other"));
    assert_eq!(terms(&other).unwrap_err().kind, ErrorKind::BadRequest);
    let same = draft(&alice, |_| {});
    assert_eq!(terms(&same).unwrap_err().kind, ErrorKind::BadRequest);
    let rooted = draft(&alice, |body| {
        body["root"]["publicKey"] = json!(AccountKey::generate().public());
    });
    assert_eq!(terms(&rooted).unwrap_err().kind, ErrorKind::Forbidden);
    let refused = |draft: &OrgDefinition| {
        let error = terms(draft).unwrap_err();
        assert_eq!(error.kind, ErrorKind::BadRequest, "{error:?}");
        error.message
    };
    let ahead = draft(&alice, |body| body["at"] = json!("2999-01-01T00:00:00Z"));
    assert_eq!(
        refused(&ahead),
        "the draft is made ahead of the node's clock"
    );
    let behind = draft(&alice, |body| body["at"] = json!("2001-01-01T00:00:00Z"));
    assert_eq!(
        refused(&behind),
        "the draft is made before the newest version"
    );
    let unread = draft(&alice, |body| body["at"] = json!("today"));
    assert_eq!(refused(&unread), "the draft's time does not read");
    let orphan = draft(&alice, |body| body["units"][1]["parent"] = json!("nowhere"));
    assert!(
        refused(&orphan).contains("nowhere"),
        "a draft that does not validate"
    );
    let next = renamed(&alice);
    let approval = signed(approval_of(&terms(&next).unwrap(), &phone, &alice), &phone);
    let before = newest(&alice);
    held_approvals::set(&alice.node, &id("acme"), false).unwrap();
    assert_eq!(terms(&next).unwrap_err().kind, ErrorKind::Conflict);
    // An approval a device made while they were on is not taken either.
    let error = send(&alice, &next, approval).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
    assert_eq!(newest(&alice), before, "nothing signed");
}

/// While a recovery of the root waits, the next version the root signs ends it: that is the root's node's to sign, never
/// a device's approval of a draft (which would carry the recovery on, and be signed without it).
#[tokio::test]
async fn no_draft_is_taken_while_a_recovery_of_the_root_waits() {
    let (alice, phone, _, _) = ready().await;
    let current = newest(&alice);
    let mut body =
        serde_json::to_value(OrgDefinition::successor_of(&current, alice.node.now_text())).unwrap();
    body["root"]["pending"] = json!({ "recovery": AccountKey::generate().public() });
    let waiting: OrgDefinition = serde_json::from_value(body).unwrap();
    let signed = Signed::sign(Kind::Org, waiting, id("alice"), alice.node.key()).unwrap();
    alice.node.store().save_org(&signed).unwrap();
    let next = renamed(&alice);
    let error = draft_approvals::terms(&alice.node, &id("acme"), &next).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
    let error = approve(&alice, &next, &phone).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
    assert_eq!(newest(&alice), signed, "nothing signed");
}

/// A node that refuses one version refuses each that follows it, so a draft whose shape no other node takes is refused
/// before a device approves it: departments and teams after units.
#[tokio::test]
async fn a_draft_that_leaves_the_units_is_refused() {
    let (alice, phone, _, _) = listed().await;
    let flat = newest(&alice).body;
    put_in_units(&alice);
    held_approvals::set(&alice.node, &id("acme"), true).unwrap();
    let before = newest(&alice);
    let back = as_next(&alice, flat);
    let error = draft_approvals::terms(&alice.node, &id("acme"), &back).unwrap_err();
    assert_eq!(error.kind, ErrorKind::BadRequest, "{error:?}");
    let error = approve(&alice, &renamed(&alice), &phone).await;
    assert!(error.is_ok(), "a draft in units is signed: {error:?}");
    assert!(agency_proto::org::verify_successor(&before, &newest(&alice)).is_ok());
}

/// The version that moves an org to units changes nothing else: a draft that does is refused, and the move alone is
/// signed as a version every node takes.
#[tokio::test]
async fn a_draft_moves_an_org_to_units_and_changes_nothing_else_with_it() {
    let (alice, phone, _, _) = listed().await;
    held_approvals::set(&alice.node, &id("acme"), true).unwrap();
    let before = newest(&alice);
    let lifted = as_next(&alice, agency_proto::org_units::lift(&before.body).unwrap());
    let mut more = lifted.clone();
    more.label = "Acme Inc".into();
    let error = draft_approvals::terms(&alice.node, &id("acme"), &more).unwrap_err();
    assert_eq!(error.kind, ErrorKind::BadRequest, "{error:?}");
    approve(&alice, &lifted, &phone).await.unwrap();
    assert!(agency_proto::org::verify_successor(&before, &newest(&alice)).is_ok());
}

/// Whatever writes it, the root's node publishes only a version the other nodes take after the one they hold.
#[tokio::test]
async fn a_version_that_does_not_follow_the_newest_is_never_published() {
    let (alice, _, _, _) = ready().await;
    let before = newest(&alice);
    let error = agency_core::orgs::amend(&alice.node, &id("acme"), |body| {
        body.version += 1;
        Ok(())
    })
    .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
    assert_eq!(newest(&alice), before, "nothing published");
}

/// What signing would refuse, the terms refuse, so that no device is asked to approve it: a label with a character that
/// hides how it reads, and a unit that is delegated taken out.
#[tokio::test]
async fn what_signing_would_refuse_is_refused_before_a_device_approves_it() {
    let (alice, _, _, _) = ready().await;
    let hidden = draft(&alice, |body| {
        body["units"][1]["label"] = json!("Mobile\u{202e} app")
    });
    let error = draft_approvals::terms(&alice.node, &id("acme"), &hidden).unwrap_err();
    assert_eq!(error.kind, ErrorKind::BadRequest, "{error:?}");
    unit_delegations::set_sequencer_key(&alice.node, &id("acme")).unwrap();
    let delegation = Delegation {
        unit: id("app"),
        account: id("alice"),
        public_key: AccountKey::generate().public(),
        units: 4,
        agents: 4,
    };
    unit_delegations::set_delegation(&alice.node, &id("acme"), delegation).unwrap();
    let removed = draft(&alice, |body| {
        body["units"].as_array_mut().unwrap().remove(1);
    });
    let error = draft_approvals::terms(&alice.node, &id("acme"), &removed).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
    assert!(error.message.contains("unit-key-remove"), "{error:?}");
}

/// Six approvals of an org's drafts are looked at in a minute, whatever they come to; a seventh is not.
#[tokio::test]
async fn a_seventh_approval_of_a_draft_in_a_minute_is_not_looked_at() {
    let (alice, phone, _, _) = ready().await;
    let next = renamed(&alice);
    let terms = draft_approvals::terms(&alice.node, &id("acme"), &next).unwrap();
    let approval = signed(approval_of(&terms, &phone, &alice), &phone);
    let other = budget_to(&alice, 300);
    for _ in 0..6 {
        let error = send(&alice, &other, approval.clone()).await.unwrap_err();
        assert_eq!(error.kind, ErrorKind::Unauthorized, "{error:?}");
    }
    let error = send(&alice, &next, approval).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::TooMany, "{error:?}");
}

/// A spent approval is kept until it could no longer be taken for its time, the clocks' skew of a minute included, and
/// leaves the file when the next one is written.
#[tokio::test]
async fn a_spent_approval_leaves_the_file_once_its_time_is_past() {
    let (alice, phone, _, _) = ready().await;
    let now = agency_proto::clock::parse(&alice.node.now_text()).unwrap();
    let ended = |seconds: i64| SpentDraftApproval {
        org: id("acme"),
        device: phone.public().device_id(),
        version: 1,
        ends: agency_proto::clock::format(now - agency_proto::clock::Duration::seconds(seconds)),
    };
    let kept = [("old", ended(120)), ("within-the-skew", ended(30))]
        .into_iter()
        .map(|(once, one)| (once.to_owned(), one))
        .collect();
    alice.node.store().save_draft_approvals(&kept).unwrap();
    approve(&alice, &renamed(&alice), &phone).await.unwrap();
    let left = alice.node.store().draft_approvals().unwrap();
    assert!(!left.contains_key("old"), "{left:?}");
    assert!(left.contains_key("within-the-skew"), "{left:?}");
    assert_eq!(left.len(), 2, "and the one just spent: {left:?}");
}
