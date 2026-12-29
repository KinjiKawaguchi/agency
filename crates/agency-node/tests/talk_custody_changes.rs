//! Who may write to a team's agents, set from the owner's app (agency#2736, docs/protocol.md, "Who may write, from the
//! owner's client"): one setting in the org's definition that the node reads at each message, so a team switched to
//! browsers takes a browser-signed message without a restart and a team left at the hardware still refuses it. A change
//! that lets browsers write is held for `agency root-sign` whatever the root key asks, and signed only where signing
//! asks the platform for presence; taking browsers out is signed at once by a key that asks nothing.
mod common;

use agency_core::conversations::accept_message;
use agency_core::decisions::Accepted;
use agency_core::pending_root;
use agency_core::talk_custody_changes::{self, TalkCustodyChange};
use agency_core::ErrorKind;
use agency_proto::root_change::RootAnswer;
use agency_proto::view::PersonStatus;
use agency_proto::{AccountKey, Custody, EnvelopeId, Kind, Message, Signed};
use common::access::{access_token, PUBLIC_HOST};
use common::guests::{with_guest_and_runtime, CAROL};
use common::{id, put_org_in_units, Running, TOKEN};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU8, Ordering};

static NEXT: AtomicU8 = AtomicU8::new(1);

const OWNER: &str = "alice@example.com";
const BROWSERS: [Custody; 2] = [Custody::Hardware, Custody::Browser];

/// Adds a device of alice's that keeps its key as `custody`, signed by `by` (a device of hers) or, for her first device,
/// by her account key, and signs what is held with presence.
async fn add_device(alice: &Running, key: &AccountKey, custody: Custody, by: Option<&AccountKey>) {
    let now = agency_proto::Timestamp::parse(&alice.node.now_text()).unwrap();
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
    sign_all(alice).await;
    alice.root_keys.ask_presence(false);
}

/// Alice's node behind Access with her team acme/app, written in units, an agent `lead` her runtime offers, and a phone
/// (hardware) and a browser of hers listed.
async fn ready() -> (Running, AccountKey, AccountKey) {
    let (alice, _, memory) = with_guest_and_runtime().await;
    let (phone, browser) = (AccountKey::generate(), AccountKey::generate());
    add_device(&alice, &phone, Custody::Hardware, None).await;
    add_device(&alice, &browser, Custody::Browser, Some(&phone)).await;
    let units = json!([
        { "id": "product", "label": "Product", "head": "alice" },
        { "id": "app", "label": "App", "parent": "product", "team": { "node": alice.url() } },
    ]);
    put_org_in_units(&alice, units, json!([]), &[("alice", "product")], "product");
    let mut lead: PersonStatus = serde_json::from_value(json!({
        "id": "lead", "label": "lead", "kind": "agent", "role": "member", "state": "idle", "status": "", "holding": []
    }))
    .unwrap();
    lead.talk_with = Some("lead".into());
    memory.lock().unwrap().people = vec![lead];
    (alice, phone, browser)
}

fn held_ids(alice: &Running) -> Vec<String> {
    pending_root::waiting(&alice.node)
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect()
}

async fn sign_all(alice: &Running) -> pending_root::SignRun {
    pending_root::sign_held(&alice.node, &id("acme"), &held_ids(alice))
        .await
        .unwrap()
}

fn set(alice: &Running, custody: &[Custody]) -> agency_core::Result<RootAnswer> {
    let change = TalkCustodyChange {
        team: id("app"),
        custody: custody.to_vec(),
    };
    talk_custody_changes::request(&alice.node, &id("acme"), change)
}

fn written_by(alice: &Running) -> Option<Vec<Custody>> {
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    doc.body.talk_custody(&id("app"))
}

async fn send(alice: &Running, key: &AccountKey) -> Result<Accepted, ErrorKind> {
    let body = Message {
        id: EnvelopeId::from_bytes([NEXT.fetch_add(1, Ordering::Relaxed); 16]),
        org: id("acme"),
        team: id("app"),
        to: "lead".into(),
        text: "Where are we on the sign-in page?".into(),
        in_reply_to: None,
        account: id("alice"),
        at: alice.node.now_text(),
    };
    let signer = key.public().device_id();
    let signed = Signed::sign(Kind::Message, body, signer, key).unwrap();
    accept_message(
        &alice.node,
        &id("acme"),
        &id("app"),
        signed,
        agency_core::unseen::Asker::Federation,
    )
    .await
    .map_err(|error| error.kind)
}

#[tokio::test]
async fn a_team_switched_to_browsers_takes_a_browser_signed_message_without_a_restart() {
    let (alice, phone, browser) = ready().await;
    assert_eq!(
        send(&alice, &browser).await,
        Err(ErrorKind::Forbidden),
        "hardware only at first"
    );
    let (_, chart) = call(&alice, "/api/orgs/acme/chart", OWNER, None).await;
    assert!(chart.to_string().contains("\"team\":{\"node\""), "{chart}");
    assert!(
        !chart.to_string().contains("talkCustody"),
        "the org says nothing yet: {chart}"
    );
    alice.root_keys.ask_presence(true);
    assert!(matches!(set(&alice, &BROWSERS), Ok(RootAnswer::Pending(_))));
    assert_eq!(written_by(&alice), None, "nothing changes before root-sign");
    assert_eq!(send(&alice, &browser).await, Err(ErrorKind::Forbidden));
    let run = sign_all(&alice).await;
    assert_eq!(run.signed.len(), 1, "{run:?}");
    assert_eq!(written_by(&alice), Some(BROWSERS.to_vec()));
    assert_eq!(
        send(&alice, &browser).await,
        Ok(Accepted::Applied),
        "the same node, no restart"
    );
    let (status, chart) = call(&alice, "/api/orgs/acme/chart", OWNER, None).await;
    assert_eq!(status, 200, "{chart}");
    let app = chart["units"]
        .as_array()
        .and_then(|units| units.iter().find(|one| one["id"] == "app"))
        .unwrap_or_else(|| panic!("{chart}"));
    assert_eq!(
        app["team"]["talkCustody"],
        json!(["hardware", "browser"]),
        "the screen reads the org's setting"
    );
    let (status, list) = call(&alice, "/api/conversations", OWNER, None).await;
    assert_eq!(status, 200, "{list}");
    let lead = list["agents"]
        .as_array()
        .and_then(|agents| agents.iter().find(|one| one["talkWith"] == "lead"))
        .unwrap_or_else(|| panic!("{list}"));
    assert_eq!(
        lead["takesCustody"],
        json!(["hardware", "browser"]),
        "{lead}"
    );
    assert_eq!(send(&alice, &phone).await, Ok(Accepted::Applied));
}

#[tokio::test]
async fn a_team_the_org_leaves_at_the_hardware_refuses_a_browser_whatever_this_node_says() {
    let (alice, phone, browser) = ready().await;
    alice
        .node
        .update_config(|config| {
            let team = config.teams[0].clone();
            config.teams[0] = team.with_talk_custody(BROWSERS.to_vec());
        })
        .unwrap();
    assert_eq!(
        send(&alice, &browser).await,
        Err(ErrorKind::Forbidden),
        "the org says nothing, so the default: the node's own is never read (agency#2824)"
    );
    let answer = set(&alice, &[Custody::Hardware]).unwrap();
    assert!(
        matches!(answer, RootAnswer::Signed(_)),
        "with a key that asks nothing"
    );
    assert_eq!(written_by(&alice), Some(vec![Custody::Hardware]));
    assert_eq!(send(&alice, &browser).await, Err(ErrorKind::Forbidden));
    assert_eq!(send(&alice, &phone).await, Ok(Accepted::Applied));
}

#[tokio::test]
async fn letting_browsers_write_waits_for_presence_even_where_the_root_key_asks_for_nothing() {
    let (alice, _, browser) = ready().await;
    let answer = set(&alice, &BROWSERS).unwrap();
    assert!(
        matches!(answer, RootAnswer::Pending(_)),
        "held, never signed at once"
    );
    let run = sign_all(&alice).await;
    assert!(
        run.signed.is_empty(),
        "not signed without presence: {run:?}"
    );
    assert_eq!(written_by(&alice), None);
    assert_eq!(send(&alice, &browser).await, Err(ErrorKind::Forbidden));
    assert_eq!(held_ids(&alice).len(), 1, "it still waits for the keychain");
    alice.root_keys.ask_presence(true);
    sign_all(&alice).await;
    assert_eq!(written_by(&alice), Some(BROWSERS.to_vec()));
}

#[tokio::test]
async fn a_list_the_rule_refuses_and_a_setting_the_org_has_are_refused_at_once() {
    let (alice, _, _) = ready().await;
    for wrong in [
        vec![],
        vec![Custody::Browser],
        vec![Custody::Hardware, Custody::File],
    ] {
        let error = set(&alice, &wrong).unwrap_err();
        assert_eq!(error.kind, ErrorKind::BadRequest, "{wrong:?}: {error:?}");
    }
    set(&alice, &[Custody::Hardware]).unwrap();
    let error = set(&alice, &[Custody::Hardware]).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
    let error = talk_custody_changes::request(
        &alice.node,
        &id("acme"),
        TalkCustodyChange {
            team: id("product"),
            custody: BROWSERS.to_vec(),
        },
    )
    .unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::NotFound,
        "a unit that is no team: {error:?}"
    );
    assert!(held_ids(&alice).is_empty());
}

#[tokio::test]
async fn a_team_the_org_says_nothing_of_starts_from_the_hardware_whatever_this_node_says() {
    let (alice, _, browser) = ready().await;
    alice
        .node
        .update_config(|config| {
            let team = config.teams[0].clone();
            config.teams[0] = team.with_talk_custody(BROWSERS.to_vec());
        })
        .unwrap();
    assert_eq!(
        send(&alice, &browser).await,
        Err(ErrorKind::Forbidden),
        "the node's own is not read, though the org says nothing"
    );
    let answer = set(&alice, &BROWSERS).unwrap();
    assert!(
        matches!(answer, RootAnswer::Pending(_)),
        "adding browsers to the default needs presence, not to this node's"
    );
    assert_eq!(held_ids(&alice).len(), 1);
}

fn status_of(alice: &Running) -> String {
    let output = common::agency_in(&alice.data_dir())
        .arg("status")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn talk_lines(status: &str) -> Vec<&str> {
    status
        .lines()
        .filter(|line| line.contains("talk.custody"))
        .collect()
}

fn node_says(alice: &Running, custody: Vec<Custody>) {
    alice
        .node
        .update_config(|config| {
            let team = config.teams[0].clone();
            config.teams[0] = team.with_talk_custody(custody.clone());
        })
        .unwrap();
}

#[tokio::test]
async fn status_names_the_team_whose_setting_the_org_overrides_and_only_then() {
    let (alice, _, _) = ready().await;
    node_says(&alice, BROWSERS.to_vec());
    let unread = [
        r#"  teams acme/app talk.custody in config.json is not read: the org's definition says ["hardware"]; take it out of config.json"#,
    ];
    assert_eq!(
        talk_lines(&status_of(&alice)),
        unread,
        "the org says nothing, which is the default"
    );
    set(&alice, &[Custody::Hardware]).unwrap();
    assert_eq!(
        talk_lines(&status_of(&alice)),
        [
            r#"  teams acme/app talk.custody in config.json is not read: the org's definition says ["hardware"]; take it out of config.json"#
        ]
    );
    node_says(&alice, vec![Custody::Hardware]);
    assert_eq!(
        talk_lines(&status_of(&alice)),
        Vec::<&str>::new(),
        "the two agree"
    );
}

#[tokio::test]
async fn status_says_a_wrong_setting_of_the_node_is_not_read_and_turns_nothing_off() {
    let (alice, _, _) = ready().await;
    node_says(&alice, vec![]);
    let status = status_of(&alice);
    assert!(
        !status.contains("messages to its agents are off"),
        "{status}"
    );
    assert_eq!(
        talk_lines(&status),
        [
            r#"  teams acme/app talk.custody in config.json is not read: the org's definition says ["hardware"]; take it out of config.json"#
        ]
    );
}

// The route.

async fn call(running: &Running, path: &str, email: &str, body: Option<Value>) -> (u16, Value) {
    let method = if body.is_some() {
        reqwest::Method::POST
    } else {
        reqwest::Method::GET
    };
    let mut request = reqwest::Client::new()
        .request(method, format!("{}{path}", running.url()))
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1")
        .header("cf-access-jwt-assertion", access_token(email, |_| {}))
        .header("x-agency-token", TOKEN);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

const ROUTE: &str = "/api/orgs/acme/teams/app/talk-custody";

#[tokio::test]
async fn the_owner_asks_over_the_route_and_sees_the_held_change_on_the_desk() {
    let (alice, _, _) = ready().await;
    let (status, answer) = call(
        &alice,
        ROUTE,
        OWNER,
        Some(json!({ "custody": ["hardware", "browser"] })),
    )
    .await;
    assert_eq!(status, 202, "{answer}");
    let handle = answer["pending"].as_str().unwrap().to_owned();
    let (status, me) = call(&alice, "/api/me", OWNER, None).await;
    assert_eq!(status, 200, "{me}");
    let change = &me["rootChanges"][0];
    assert_eq!(change["id"], handle.as_str());
    assert_eq!(change["kind"], "setTalkCustody");
    assert_eq!(change["team"], "app");
    assert_eq!(change["custody"], json!(["hardware", "browser"]));
    assert_eq!(
        change["what"],
        r#"let browsers write to the agents of team "app""#
    );
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let held = pending_root::waiting(&alice.node).unwrap();
    assert_eq!(
        held[0].named(&doc.body),
        r#"let browsers write to the agents of team "App""#,
        "the prompt names the team by its label"
    );
    let (status, answer) = call(
        &alice,
        ROUTE,
        OWNER,
        Some(json!({ "custody": ["hardware"] })),
    )
    .await;
    assert_eq!(status, 200, "narrowing is signed at once: {answer}");
    assert_eq!(answer["team"], "app");
}

#[tokio::test]
async fn the_route_is_the_owners_alone_and_refuses_what_the_request_refuses() {
    let (alice, _, _) = ready().await;
    let browsers = json!({ "custody": ["hardware", "browser"] });
    let (status, answer) = call(&alice, ROUTE, CAROL, Some(browsers.clone())).await;
    assert_eq!(status, 403, "a guest: {answer}");
    assert!(!answer.to_string().contains("app"), "{answer}");
    let post = |path: &'static str, body: Value| call(&alice, path, OWNER, Some(body));
    assert_eq!(
        post(ROUTE, json!({ "custody": ["hardware", "file"] }))
            .await
            .0,
        400
    );
    assert_eq!(
        post(ROUTE, json!({ "custody": ["hardware"], "other": 1 }))
            .await
            .0,
        400
    );
    assert_eq!(post(ROUTE, json!({ "custody": ["key"] })).await.0, 400);
    assert_eq!(
        post("/api/orgs/acme/teams/nope/talk-custody", browsers)
            .await
            .0,
        404
    );
    assert!(held_ids(&alice).is_empty());
}

/// An org written with departments and teams has no place for the setting: its teams keep their node's own.
#[tokio::test]
async fn an_org_written_with_departments_has_no_talk_setting_to_ask_for() {
    let (alice, _, _) = with_guest_and_runtime().await;
    let error = set(&alice, &BROWSERS).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
    assert!(
        error.message.contains("written with departments"),
        "{}",
        error.message
    );
    assert!(held_ids(&alice).is_empty());
}
