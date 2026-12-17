//! Who reads one decision (`GET /api/decisions/{id}`): a guest reads its own and no one else's, the owner's or
//! another guest's, which it is told of as of an id the node never logged.
mod common;

use agency_core::guests::{self, Guest};
use agency_core::orgs;
use agency_proto::org::{Device, Person};
use agency_proto::{AccountKey, Envelope, EnvelopeId, EnvelopeKind, Kind, Signed, Timestamp};
use common::guests::{call, with_guest_and_runtime, Runtime, CAROL};
use common::{answer, hardware_device, id, sign_answer, Running, ENVELOPES};
use reqwest::Method;
use serde_json::{json, Value};

const OWNER: &str = "alice@example.com";
const DAVE: &str = "dave@example.com";

/// An id no decision on the node has.
const UNKNOWN: &str = "/api/decisions/ffffffffffffffffffffffffffffffff";

/// A decision of hosted member `account` on request `target`, signed by its device `key`.
fn signed_as(alice: &Running, key: &AccountKey, account: &str, target: &str, byte: u8) -> Value {
    let body = Envelope {
        id: EnvelopeId::from_bytes([byte; 16]),
        org: id("acme"),
        team: id("app"),
        kind: EnvelopeKind::Answer,
        target: target.into(),
        payload: answer("ok"),
        account: id(account),
        at: alice.node.now_text(),
    };
    let signed = Signed::sign(Kind::Envelope, body, key.public().device_id(), key).unwrap();
    json!({ "envelope": signed })
}

/// The guest signed in as `email` decides, and the node applies it. Returns the decision's id.
async fn guest_decides(alice: &Running, email: &str, envelope: Value) -> String {
    let id = envelope["envelope"]["body"]["id"].as_str().unwrap().to_owned();
    let (status, answer) = call(alice, Method::POST, ENVELOPES, email, Some(envelope)).await;
    assert_eq!(status, 202, "{answer}");
    agency_core::outbox::deliver_due(&alice.node).await.unwrap();
    id
}

/// The owner decides r-1 from a device of the account, and the node applies it. Returns the decision's id.
async fn owner_decides(alice: &Running) -> String {
    let key = hardware_device(alice).await;
    let signed = sign_answer(alice, &key, "r-1", answer("a"));
    let id = signed.body.id.as_str().to_owned();
    let envelope = json!({ "envelope": signed });
    let (status, answer) = call(alice, Method::POST, ENVELOPES, OWNER, Some(envelope)).await;
    assert_eq!(status, 202, "{answer}");
    agency_core::outbox::deliver_due(&alice.node).await.unwrap();
    id
}

/// dave, a second hosted member of acme with a guest record, whom the team addresses as `ops` with request r-3.
/// Returns his device key.
fn add_dave(alice: &Running, memory: &Runtime) -> AccountKey {
    {
        let mut state = memory.lock().unwrap();
        state.requests.push(("r-3".into(), "Ship it?".into()));
        state.to.insert("r-3".into(), "ops".into());
    }
    let node = &alice.node;
    let key = AccountKey::from_seed([0x91; 32]);
    let device = Device::new(
        key.public().device_id(),
        "Laptop".into(),
        key.public(),
        Timestamp::parse(&node.now_text()).unwrap(),
    );
    orgs::amend(node, &id("acme"), |body| {
        body.people.push(Person::hosted(id("dave"), "Dave", vec![device]));
        Ok(())
    })
    .unwrap();
    node.update_config(|config| {
        for team in config.teams.iter_mut().filter(|team| team.team == id("app")) {
            team.people.insert("ops".to_owned(), id("dave"));
        }
    })
    .unwrap();
    guests::keep(node, &Guest::new(DAVE, id("acme"), id("dave"))).unwrap();
    key
}

async fn read_as(alice: &Running, email: &str, decision: &str) -> (u16, Value) {
    call(alice, Method::GET, &format!("/api/decisions/{decision}"), email, None).await
}

#[tokio::test]
async fn a_guest_reads_its_own_decision_with_the_request_it_answered() {
    let (alice, laptop, _) = with_guest_and_runtime().await;
    let mine = guest_decides(&alice, CAROL, signed_as(&alice, &laptop, "carol", "r-2", 0x82)).await;

    let (status, entry) = read_as(&alice, CAROL, &mine).await;

    assert_eq!(status, 200, "{entry}");
    assert_eq!(
        (
            entry["id"].as_str(),
            entry["org"].as_str(),
            entry["team"].as_str(),
            entry["target"].as_str(),
            entry["choice"].as_str(),
        ),
        (Some(mine.as_str()), Some("acme"), Some("app"), Some("r-2"), Some("ok")),
        "{entry}"
    );
    assert_eq!(entry["state"], json!({ "kind": "applied" }), "{entry}");
    assert_eq!(
        (
            entry["request"]["id"].as_str(),
            entry["request"]["title"].as_str()
        ),
        (Some("r-2"), Some("Approve the invoice?")),
        "{entry}"
    );
}

#[tokio::test]
async fn a_guest_asking_for_the_owners_decision_is_answered_as_for_an_unknown_id() {
    let (alice, _, _) = with_guest_and_runtime().await;
    let owners = owner_decides(&alice).await;
    let (status, entry) = read_as(&alice, OWNER, &owners).await;
    assert_eq!((status, &entry["target"]), (200, &json!("r-1")), "the owner reads it: {entry}");

    let (status, answer) = read_as(&alice, CAROL, &owners).await;
    let unknown = call(&alice, Method::GET, UNKNOWN, CAROL, None).await;

    assert_eq!(status, 404, "{answer}");
    assert_eq!((status, answer), unknown, "nothing tells the owner's decision from no decision");
}

#[tokio::test]
async fn a_guest_asking_for_another_guests_decision_is_answered_as_for_an_unknown_id() {
    let (alice, _, memory) = with_guest_and_runtime().await;
    let daves_key = add_dave(&alice, &memory);
    let daves = guest_decides(&alice, DAVE, signed_as(&alice, &daves_key, "dave", "r-3", 0x92)).await;
    let (status, entry) = read_as(&alice, DAVE, &daves).await;
    assert_eq!((status, &entry["target"]), (200, &json!("r-3")), "dave reads it: {entry}");

    let (status, answer) = read_as(&alice, CAROL, &daves).await;
    let unknown = call(&alice, Method::GET, UNKNOWN, CAROL, None).await;

    assert_eq!(status, 404, "{answer}");
    assert_eq!((status, answer), unknown, "nothing tells dave's decision from no decision");
}

#[tokio::test]
async fn a_guest_whose_member_left_the_org_no_longer_reads_its_own_decision() {
    let (alice, laptop, _) = with_guest_and_runtime().await;
    let mine = guest_decides(&alice, CAROL, signed_as(&alice, &laptop, "carol", "r-2", 0x82)).await;
    assert_eq!(read_as(&alice, CAROL, &mine).await.0, 200);
    orgs::amend(&alice.node, &id("acme"), |body| {
        body.people.retain(|person| person.id != id("carol"));
        Ok(())
    })
    .unwrap();

    let (status, answer) = read_as(&alice, CAROL, &mine).await;

    assert_eq!(
        (status, answer),
        (
            403,
            json!({ "error": "this sign-in is not the node's owner or a guest of it" })
        ),
        "refused at sign-in, before the route reads the log"
    );
    assert_eq!(
        alice.node.store().recent_decisions(10).unwrap().len(),
        1,
        "the log still holds it"
    );
}
