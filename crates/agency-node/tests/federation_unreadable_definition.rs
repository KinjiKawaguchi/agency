//! A non-member gets the same answer on every federation route whatever the stored state of the org (agency#5055): a
//! stored definition that does not parse, or that this node may not read, is answered as an org the node does not have,
//! and the node's log keeps the cause. One row for each route and state, each compared with the same request for an org
//! the node does not have.
mod common;

use agency_proto::org::{OrgDefinition, Root};
use agency_proto::{AccountKey, Kind, Signed};
use common::{alice, answer as choose, id, Running};
use reqwest::{Client, Method, StatusCode};
use serde_json::Value;

const ID: &str = "0123456789abcdef0123456789abcdef";

/// Every federation route, with `{org}` for the org, and whether it takes a body.
fn routes() -> Vec<(Method, String)> {
    let get = |path: &str| (Method::GET, path.to_owned());
    let post = |path: &str| (Method::POST, path.to_owned());
    let team = "/fed/v1/teams/{org}/app";
    let agent = format!("{team}/agents/dev");
    vec![
        get("/fed/v1/orgs/{org}/definition"),
        post("/fed/v1/orgs/{org}/definition"),
        post("/fed/v1/orgs/{org}/unit-versions"),
        get("/fed/v1/orgs/{org}/about"),
        get("/fed/v1/orgs/{org}/funding"),
        get("/fed/v1/orgs/{org}/convergence"),
        get("/fed/v1/orgs/{org}/versions?after=1"),
        post("/fed/v1/orgs/{org}/join"),
        get(&format!("/fed/v1/orgs/{{org}}/joins/{ID}")),
        post("/fed/v1/orgs/{org}/devices"),
        get(&format!("{team}/view")),
        get(&format!("{team}/usage?days=7")),
        get(&format!("{team}/activity")),
        get(&format!("{team}/evaluation?days=7")),
        get(&format!("{team}/effort?days=7")),
        get(&format!("{team}/tickets")),
        post(&format!("{team}/envelopes")),
        post(&format!("{team}/messages")),
        post(&format!("{team}/agent-notices/web/{ID}")),
        get(&format!("{team}/agent-messages/{ID}")),
        get(&format!("{team}/agent-message-copies")),
        get(&format!("{team}/conversations")),
        post(&format!("{agent}/ask")),
        post(&format!("{agent}/move-ticket")),
        get(&format!("{agent}/requests")),
        post(&format!("{agent}/reply")),
        post(&format!("{agent}/close")),
        post(&format!("{agent}/talk-reply")),
        get(&format!("{agent}/directory")),
        get(&format!("{agent}/org-version")),
        get(&format!("{agent}/agent-messages")),
        post(&format!("{agent}/agent-messages")),
    ]
}

/// A key no member of any org has.
fn strangers_key() -> AccountKey {
    AccountKey::from_seed([0x77; 32])
}

/// A body well formed for `path` in `org`, signed by a stranger's key, so that the request gets past its parsing to the
/// org it names; `{}` for a route whose body is checked only after the org.
fn body(path: &str, org: &str, at: &str) -> Value {
    let key = strangers_key();
    if path.ends_with("/envelopes") {
        let envelope = agency_proto::Envelope {
            id: agency_proto::EnvelopeId::from_bytes([9; 16]),
            kind: agency_proto::EnvelopeKind::Answer,
            org: id(org),
            team: id("app"),
            target: "r-1".into(),
            payload: choose("yes"),
            account: id("mallory"),
            at: at.to_owned(),
        };
        let signed =
            Signed::sign(Kind::Envelope, envelope, key.public().device_id(), &key).unwrap();
        return serde_json::to_value(signed).unwrap();
    }
    if path.ends_with("/definition") || path.ends_with("/unit-versions") {
        let body = OrgDefinition::new(
            id(org),
            "Org".into(),
            Root::new(id("mallory"), key.public()),
            at.to_owned(),
        );
        let signed = Signed::sign(Kind::Org, body, id("mallory"), &key).unwrap();
        return serde_json::to_value(signed).unwrap();
    }
    let signed_as = |kind: Kind, value: Value| -> Value {
        let signer = key.public().device_id();
        let signed = match kind {
            Kind::Message => serde_json::to_value(
                Signed::sign(
                    kind,
                    serde_json::from_value::<agency_proto::message::Message>(value).unwrap(),
                    signer,
                    &key,
                )
                .unwrap(),
            ),
            Kind::Device => serde_json::to_value(
                Signed::sign(
                    kind,
                    serde_json::from_value::<agency_proto::device::DeviceChange>(value).unwrap(),
                    signer,
                    &key,
                )
                .unwrap(),
            ),
            _ => serde_json::to_value(
                Signed::sign(
                    kind,
                    serde_json::from_value::<agency_proto::invite::JoinRequest>(value).unwrap(),
                    id("mallory"),
                    &key,
                )
                .unwrap(),
            ),
        };
        signed.unwrap()
    };
    if path.ends_with("/messages") {
        return signed_as(
            Kind::Message,
            serde_json::json!({ "id": ID, "org": org, "team": "app", "to": "dev", "text": "Hello",
                                "account": "mallory", "at": at }),
        );
    }
    if path.ends_with("/devices") {
        return signed_as(
            Kind::Device,
            serde_json::json!({ "org": org, "account": "mallory", "op": "remove", "device": "phone", "at": at }),
        );
    }
    if path.ends_with("/join") {
        return signed_as(
            Kind::Join,
            serde_json::json!({ "org": org, "code": "a".repeat(32), "account": "mallory", "label": "Mallory",
                                "publicKey": key.public(), "at": at }),
        );
    }
    serde_json::json!({})
}

/// The answer to an unsigned request on `path` for `org`, with a well-formed body for a POST.
async fn answer(alice: &Running, method: &Method, path: &str, org: &str) -> (StatusCode, String) {
    let url = format!("{}{}", alice.url(), path.replace("{org}", org));
    let mut request = Client::new().request(method.clone(), url);
    if method == Method::POST {
        request = request.json(&body(path, org, &alice.node.now_text()));
    }
    let response = request.send().await.unwrap();
    (response.status(), response.text().await.unwrap())
}

/// A stored state of the org's definition that the node cannot use.
#[derive(Clone, Copy, Debug)]
enum Stored {
    /// Bytes that do not parse.
    NotParsing,
    /// A file this node may not read (mode 000).
    NotReadable,
}

fn put(alice: &Running, stored: Stored) {
    let file = alice.data_dir().join("orgs").join("acme.json");
    match stored {
        Stored::NotParsing => std::fs::write(&file, b"{ not a definition").unwrap(),
        Stored::NotReadable => {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
            assert!(
                std::fs::read(&file).is_err(),
                "the test runs as a user that mode 000 keeps out"
            );
        }
    }
}

/// How many times the node's log says it answered a request in acme as for an org it does not have.
fn times_said(alice: &Running) -> usize {
    std::fs::read_to_string(alice.data_dir().join("logs/node.jsonl"))
        .unwrap_or_default()
        .matches("a federation request in acme is answered as for an org this node does not have")
        .count()
}

#[tokio::test]
async fn a_stored_definition_the_node_cannot_use_is_answered_as_an_org_the_node_does_not_have() {
    let mut differ = vec![];
    for stored in [Stored::NotParsing, Stored::NotReadable] {
        let (alice, _) = alice().await;
        let said_before = times_said(&alice);
        put(&alice, stored);
        for (method, path) in routes() {
            let broken = answer(&alice, &method, &path, "acme").await;
            let unknown = answer(&alice, &method, &path, "nobody").await;
            if broken != unknown {
                differ.push(format!(
                    "{stored:?}: {method} {path}: {broken:?} where an unknown org gets {unknown:?}"
                ));
            }
        }
        // The answers came from the state put in place, not from a copy the node read before: a change of a file's mode
        // leaves its device, inode, length and time as they were, which is all a kept copy is checked by. The line is
        // counted before and after this state, so each state has to write it anew.
        let said_after = times_said(&alice);
        assert!(
            said_after > said_before,
            "{stored:?}: the node did not say it could not read the stored definition ({said_before} times before, {said_after} after), so it answered from a kept copy"
        );
    }
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}
