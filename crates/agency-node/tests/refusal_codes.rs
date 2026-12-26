//! A 400 or a 409 of the Client API names why in a code of the protocol's closed list beside its sentence
//! (docs/protocol.md, "Refusals"), whichever route and whichever code of the node refuses.
mod common;

use agency_proto::envelope::Payload;
use agency_proto::refusal::Refusal;
use agency_proto::{Envelope, EnvelopeId, EnvelopeKind, Kind, Signed};
use common::{alice, body, device, id, post, ENVELOPES, TOKEN};
use reqwest::{redirect::Policy, Client, Method};
use serde_json::{json, Value};

const BODIES: [&str; 5] = ["", "{}", "[]", "\"x\"", "{\"x\": 1"];
const QUERIES: [&str; 3] = [
    "",
    "?days=x&limit=x&since=x&kind=x&hourBuckets=x&kpi=!&state=x",
    "?days=0&limit=0&since=2020&kind=&hourBuckets=2",
];

/// What a route's `{name}` stands for in a request: an id the node's test org has, or one it has not.
fn filled(template: &str) -> String {
    let mut path = String::new();
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        let (name, tail) = after.split_once('}').unwrap();
        path.push_str(before);
        path.push_str(match name {
            "org" => "acme",
            "team" => "app",
            "unit" => "web",
            _ => "nonesuch",
        });
        rest = tail;
    }
    path.push_str(rest);
    path
}

fn routes() -> Vec<(Method, String)> {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/route-templates.json"
    );
    let table: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    table["routes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|route| {
            let (method, template) = route.as_str().unwrap().split_once(' ').unwrap();
            (method.parse().unwrap(), filled(template))
        })
        .collect()
}

/// Whether a refusal body names a code of its status: the one every 400 and 409 must carry.
fn assert_carries_a_code_of_its_status(status: u16, answer: &str, what: &str) {
    let refusal: Refusal = serde_json::from_str(answer)
        .unwrap_or_else(|_| panic!("{what}: a {status} whose body is no refusal: {answer}"));
    let code = refusal
        .known_code()
        .unwrap_or_else(|| panic!("{what}: a {status} with no listed code: {answer}"));
    assert_eq!(code.status(), status, "{what}: {answer}");
}

#[tokio::test]
async fn every_400_and_409_of_every_route_carries_a_code_of_its_status() {
    let (alice, _) = alice().await;
    let client = Client::builder().redirect(Policy::none()).build().unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for (method, path) in routes() {
        for query in QUERIES {
            for text in BODIES {
                let url = format!("{}{path}{query}", alice.url());
                let response = client
                    .request(method.clone(), url)
                    .header("x-agency-token", TOKEN)
                    .header("content-type", "application/json")
                    .body(text.to_owned())
                    .send()
                    .await
                    .unwrap();
                let status = response.status().as_u16();
                if status == 400 || status == 409 {
                    let answer = response.text().await.unwrap();
                    assert_carries_a_code_of_its_status(
                        status,
                        &answer,
                        &format!("{method} {path}{query} {text}"),
                    );
                    seen.insert(status);
                }
            }
        }
    }
    assert!(seen.contains(&400));
}

fn envelope_at(
    alice: &common::Running,
    key: &agency_proto::AccountKey,
    kind: EnvelopeKind,
    team: &str,
    payload: Payload,
    at: &str,
) -> Signed<Envelope> {
    let body = Envelope {
        id: EnvelopeId::from_bytes([9; 16]),
        kind,
        org: id("acme"),
        team: id(team),
        target: "app#12".into(),
        payload,
        account: alice.node.account(),
        at: at.into(),
    };
    Signed::sign(Kind::Envelope, body, key.public().device_id(), key).unwrap()
}

async fn refusal_of(alice: &common::Running, signed: &Signed<Envelope>) -> (u16, Value) {
    let sent = post(alice, ENVELOPES, &json!({ "envelope": signed }))
        .header("x-agency-token", TOKEN)
        .send()
        .await
        .unwrap();
    let (status, answer) = body(sent).await;
    (status.as_u16(), answer)
}

#[tokio::test]
async fn a_refused_decision_names_why_in_its_code() {
    let (alice, _) = alice().await;
    let key = device(&alice).await;
    let now = alice.node.now_text();
    let answer = Payload {
        text: String::new(),
        choice: Some("yes".into()),
        seen: None,
    };
    let elsewhere = envelope_at(
        &alice,
        &key,
        EnvelopeKind::Answer,
        "other",
        answer.clone(),
        &now,
    );
    let (status, said) = refusal_of(&alice, &elsewhere).await;
    assert_eq!(
        (status, &said["code"]),
        (400, &json!("envelopeElsewhere")),
        "{said}"
    );

    let stale = envelope_at(
        &alice,
        &key,
        EnvelopeKind::Answer,
        "app",
        answer,
        "2020-01-01T00:00:00Z",
    );
    let (status, said) = refusal_of(&alice, &stale).await;
    assert_eq!(
        (status, &said["code"]),
        (400, &json!("envelopeExpired")),
        "{said}"
    );
}
