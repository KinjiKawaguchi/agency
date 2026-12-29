//! An org KPI added from the owner's app (docs/protocol.md, "A KPI, from the owner's client"): the root's node holds it
//! for `agency root-sign` as it holds a target, the owner alone may ask, and what the definition would refuse is refused
//! at the request.
mod common;

use agency_core::peer_about::PeerAbout;
use agency_core::{kpi_changes, kpis, pending_root, ErrorKind};
use agency_proto::about::{About, Capability};
use agency_proto::outcome::{GoodWhen, Kpi, KpiKind, KpiUnit};
use agency_proto::refusal::RefusalCode;
use agency_proto::OrgDefinition;
use common::access::{access_token, PUBLIC_HOST};
use common::guests::{with_guest, CAROL};
use common::{id, put_org_in_units, Running, TOKEN};
use serde_json::{json, Value};

const OWNER: &str = "alice@example.com";
const ROUTE: &str = "/api/orgs/acme/kpis";

fn kpi(name: &str) -> Kpi {
    Kpi {
        id: id(name),
        label: name.to_owned(),
        kind: KpiKind::Product,
        unit: KpiUnit::Count,
        good_when: GoodWhen::Higher,
        shown_to_teams: false,
    }
}

/// Alice's org in units, carol a guest of her node.
async fn alice_in_units() -> Running {
    let (alice, _) = with_guest().await;
    put_org_in_units(
        &alice,
        json!([
            { "id": "top", "label": "Acme", "head": "alice" },
            { "id": "app", "label": "App", "parent": "top", "team": { "node": alice.url() } },
        ]),
        json!([]),
        &[("alice", "top")],
        "top",
    );
    alice
}

fn body(alice: &Running) -> OrgDefinition {
    alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
}

fn held_ids(alice: &Running) -> Vec<String> {
    pending_root::waiting(&alice.node)
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect()
}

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

fn signups() -> Value {
    json!({ "id": "signups", "label": "Sign-ups", "kind": "product", "unit": "count", "goodWhen": "higher" })
}

#[tokio::test]
async fn a_kpi_the_owner_adds_waits_for_root_sign_and_is_stated_by_it() {
    let alice = alice_in_units().await;
    alice.root_keys.ask_presence(true);
    let before = body(&alice).version;
    let (status, answer) = call(&alice, ROUTE, OWNER, Some(signups())).await;
    assert_eq!(status, 202, "{answer}");
    let handle = answer["pending"].as_str().unwrap().to_owned();
    assert_eq!(
        body(&alice).version,
        before,
        "nothing is signed before root-sign"
    );
    assert!(body(&alice).kpis.is_empty());
    let (status, again) = call(&alice, ROUTE, OWNER, Some(signups())).await;
    assert_eq!(
        (status, again["pending"].as_str()),
        (202, Some(handle.as_str())),
        "one change, not two"
    );

    let (status, me) = call(&alice, "/api/me", OWNER, None).await;
    assert_eq!(status, 200, "{me}");
    let change = &me["rootChanges"][0];
    assert_eq!(change["kind"], "addKpi");
    assert_eq!(change["newKpi"], signups());
    assert_eq!(
        change["what"],
        r#"add the product KPI "Sign-ups" (signups), measured as a count, higher is better"#
    );

    let run = pending_root::sign_held(&alice.node, &id("acme"), &held_ids(&alice))
        .await
        .unwrap();
    assert_eq!(run.signed.len(), 1, "{run:?}");
    let stated = body(&alice).kpis;
    assert_eq!(serde_json::to_value(&stated).unwrap(), json!([signups()]));
}

#[tokio::test]
async fn a_root_key_that_asks_nothing_signs_the_kpi_at_once() {
    let alice = alice_in_units().await;
    let money = json!({
        "id": "revenue", "label": "Revenue", "kind": "business",
        "unit": "money", "currency": "JPY", "goodWhen": "higher",
    });
    let (status, answer) = call(&alice, ROUTE, OWNER, Some(money.clone())).await;
    assert_eq!(status, 200, "{answer}");
    let version = body(&alice).version;
    assert_eq!(
        answer,
        json!({ "org": "acme", "kpi": "revenue", "version": version })
    );
    assert_eq!(
        serde_json::to_value(body(&alice).kpis).unwrap(),
        json!([money])
    );
}

#[tokio::test]
async fn nobody_but_the_owner_adds_a_kpi() {
    let alice = alice_in_units().await;
    let before = body(&alice).version;
    let (status, answer) = call(&alice, ROUTE, CAROL, Some(signups())).await;
    assert_eq!(status, 403, "a guest: {answer}");
    let (status, answer) = call(&alice, ROUTE, "dave@example.com", Some(signups())).await;
    assert_eq!(status, 403, "a stranger: {answer}");
    assert_eq!(body(&alice).version, before);
    assert!(held_ids(&alice).is_empty());
}

#[tokio::test]
async fn what_the_org_cannot_state_is_refused_at_the_request() {
    let alice = alice_in_units().await;
    kpis::add(&alice.node, &id("acme"), kpi("activation")).unwrap();
    alice.root_keys.ask_presence(true);
    let with = |field: &str, value: Value| {
        let mut input = signups();
        input[field] = value;
        input
    };
    let cases = [
        (with("id", json!("activation")), 409),
        (with("label", json!("")), 400),
        (with("label", json!("a".repeat(81))), 400),
        (with("label", json!("Sign\u{202e}ups")), 400),
        (with("unit", json!("money")), 400),
        (with("currency", json!("USD")), 400),
        (with("shownToTeams", json!(true)), 400),
        (with("kind", json!("sales")), 400),
    ];
    for (input, expected) in cases {
        let (status, answer) = call(&alice, ROUTE, OWNER, Some(input.clone())).await;
        assert_eq!(status, expected, "{input}: {answer}");
    }
    let (_, answer) = call(&alice, ROUTE, OWNER, Some(with("id", json!("activation")))).await;
    assert_eq!(answer["code"], RefusalCode::KpiExists.as_str(), "{answer}");
    let (status, answer) = call(&alice, "/api/orgs/nowhere/kpis", OWNER, Some(signups())).await;
    assert_eq!(status, 404, "{answer}");
    assert!(held_ids(&alice).is_empty());
}

#[tokio::test]
async fn an_org_that_states_a_hundred_kpis_takes_no_more() {
    let alice = alice_in_units().await;
    for n in 0..100 {
        kpis::add(&alice.node, &id("acme"), kpi(&format!("kpi-{n}"))).unwrap();
    }
    alice.root_keys.ask_presence(true);
    let error = kpi_changes::request(&alice.node, &id("acme"), kpi("one-more")).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
    assert!(
        held_ids(&alice).is_empty(),
        "the owner is not asked to sign what the node would refuse"
    );
}

/// Alice's org gains a unit on a node that does not list `orgKpis`, so it could not read a version that states one.
fn with_a_node_that_cannot_read_kpis(alice: &Running) {
    let url = "http://ext.example";
    let mut about = About::of_release("0.2.0");
    about
        .capabilities
        .retain(|name| name != Capability::OrgKpis.name());
    let at = agency_proto::clock::format(alice.node.now());
    let entry = PeerAbout {
        about: Some(about),
        read_at: Some(at.clone()),
        tried_at: at,
        ..PeerAbout::default()
    };
    let abouts = std::collections::BTreeMap::from([(url.to_owned(), entry)]);
    let store = alice.node.store();
    store.save_peer_abouts(&id("acme"), &abouts).unwrap();
    let units = json!([
        { "id": "top", "label": "Acme", "head": "alice" },
        { "id": "app", "label": "App", "parent": "top", "team": { "node": alice.url() } },
        { "id": "ext", "label": "Ext", "parent": "top", "team": { "node": url } },
    ]);
    put_org_in_units(alice, units, json!([]), &[("alice", "top")], "top");
}

#[tokio::test]
async fn a_kpi_is_refused_while_a_node_of_the_org_cannot_read_kpis() {
    let alice = alice_in_units().await;
    with_a_node_that_cannot_read_kpis(&alice);
    alice.root_keys.ask_presence(true);
    let (status, answer) = call(&alice, ROUTE, OWNER, Some(signups())).await;
    assert_eq!(status, 409, "{answer}");
    assert!(answer.to_string().contains("orgKpis"), "{answer}");
    assert!(held_ids(&alice).is_empty());
}
