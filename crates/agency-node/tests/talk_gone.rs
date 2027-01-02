//! What a node says of a message that sending again would not change (docs/protocol.md, "Refusals" and "Gone from the
//! org"): `messageNotAllowed` for whoever may not send it, `teamGone` and `agentGone` only where the versions of the org
//! the node keeps show that the team or the agent has left, and no code wherever it cannot tell.
mod common;

use agency_core::conversations::refusal::{CUSTODY, NO_AGENT};
use agency_core::conversations::{
    store, ConversationRecord, MessageState, RecordEntry, MOST_VERSIONS_READ,
};
use agency_proto::{AccountKey, EnvelopeId, Kind, Message, Signed};
use common::talk::{agent, ready, send, with_people, written, MESSAGES};
use common::{body, get, id, post, put_org_in_units, Running, TOKEN};
use reqwest::StatusCode;
use serde_json::{json, Value};

async fn read(alice: &Running, team: &str, name: &str) -> (StatusCode, Value) {
    let path = format!("/api/orgs/acme/teams/{team}/conversations/{name}");
    body(
        get(alice, &path)
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await
}

fn keep_refused(alice: &Running, name: &str, reasons: &[&str]) {
    let now = alice.node.now_text();
    let records = reasons
        .iter()
        .zip(1u8..)
        .map(|(reason, n)| ConversationRecord {
            member: id("alice"),
            participant: name.into(),
            at: now.clone(),
            taken_at: now.clone(),
            entry: RecordEntry::Message {
                id: EnvelopeId::from_bytes([n; 16]),
                text: "Are you there?".into(),
                state: MessageState::Refused,
                reason: Some((*reason).to_owned()),
                is_unconfirmed: false,
            },
            seq: 0,
            handed: None,
        })
        .collect();
    store(&alice.node, &id("acme"), &id("app"), records).unwrap();
}

/// The codes of the entries of the conversation with `name`, in order.
async fn codes(alice: &Running, name: &str) -> Vec<Option<String>> {
    let (status, conversation) = read(alice, "app", name).await;
    assert_eq!(status, StatusCode::OK, "{conversation}");
    conversation["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["code"].as_str().map(str::to_owned))
        .collect()
}

/// A version of the org in units: the team `app` on alice's node with these participants, and a team `web`.
fn describe(alice: &Running, participants: Value, agents: Value) {
    let units = json!([
        { "id": "product", "label": "Product", "head": "alice" },
        { "id": "app", "label": "App", "parent": "product",
          "team": { "node": alice.url(), "owner": "alice", "participants": participants } },
        { "id": "web", "label": "Web", "parent": "product",
          "team": { "node": alice.url(), "owner": "alice" } }
    ]);
    put_org_in_units(alice, units, agents, &[("alice", "product")], "product");
}

fn one(who: &str, unit: &str) -> Value {
    json!({ "id": who, "label": who, "unit": unit })
}

fn gone() -> Option<String> {
    Some("agentGone".to_owned())
}

#[tokio::test]
async fn a_message_refused_for_an_agent_that_left_with_its_name_says_so_and_one_refused_for_its_key_does_not(
) {
    let (alice, _, _) = ready().await;
    describe(
        &alice,
        json!({ "writer": "w-1", "other": "o-1" }),
        json!([one("w-1", "app"), one("o-1", "app")]),
    );
    keep_refused(&alice, "writer", &[CUSTODY, NO_AGENT]);
    assert_eq!(codes(&alice, "writer").await, [None, None], "still there");
    describe(
        &alice,
        json!({ "other": "o-1" }),
        json!([one("o-1", "app")]),
    );
    assert_eq!(codes(&alice, "writer").await, [None, gone()]);
    describe(&alice, json!({}), json!([]));
    assert_eq!(
        codes(&alice, "writer").await,
        [None, gone()],
        "the newest version that named it counts, however many came after"
    );
    describe(
        &alice,
        json!({ "writer": "w-1" }),
        json!([one("w-1", "app")]),
    );
    assert_eq!(codes(&alice, "writer").await, [None, None], "it is back");
}

#[tokio::test]
async fn a_name_the_runtime_still_offers_or_that_could_not_be_asked_is_not_gone() {
    let (alice, memory, _) = ready().await;
    describe(
        &alice,
        json!({ "writer": "w-1" }),
        json!([one("w-1", "app")]),
    );
    describe(&alice, json!({}), json!([]));
    keep_refused(&alice, "writer", &[NO_AGENT]);
    assert_eq!(codes(&alice, "writer").await, [gone()]);
    memory.lock().unwrap().people = vec![agent("writer")];
    assert_eq!(codes(&alice, "writer").await, [None], "it takes messages");
    memory.lock().unwrap().people = vec![];
    memory.lock().unwrap().views_fail = true;
    assert_eq!(codes(&alice, "writer").await, [None], "nobody could say");
}

#[tokio::test]
async fn a_name_that_stands_for_someone_else_now_and_an_agent_in_another_team_are_not_gone() {
    let (alice, _, _) = ready().await;
    describe(
        &alice,
        json!({ "writer": "w-1" }),
        json!([one("w-1", "app")]),
    );
    keep_refused(&alice, "writer", &[NO_AGENT]);
    for (participants, agents, why) in [
        (
            json!({ "writer": "w-2" }),
            json!([one("w-2", "app")]),
            "a new agent under the name",
        ),
        (
            json!({ "writer": "alice" }),
            json!([]),
            "a person under the name",
        ),
    ] {
        describe(&alice, participants, agents);
        assert_eq!(codes(&alice, "writer").await, [None], "{why}");
    }
    describe(
        &alice,
        json!({ "writer": "w-1" }),
        json!([one("w-1", "app")]),
    );
    describe(&alice, json!({}), json!([one("w-1", "web")]));
    assert_eq!(
        codes(&alice, "writer").await,
        [None],
        "it moved to another team"
    );
    describe(&alice, json!({ "writer": "alice" }), json!([]));
    describe(&alice, json!({}), json!([]));
    assert_eq!(
        codes(&alice, "writer").await,
        [None],
        "the last to have the name was a person"
    );
}

#[tokio::test]
async fn an_org_that_leaves_participants_to_the_team_does_not_say_an_agent_is_gone() {
    let (alice, _, _) = ready().await;
    describe(
        &alice,
        json!({ "writer": "w-1" }),
        json!([one("w-1", "app")]),
    );
    keep_refused(&alice, "writer", &[NO_AGENT]);
    let units = json!([
        { "id": "product", "label": "Product", "head": "alice" },
        { "id": "app", "label": "App", "parent": "product", "team": { "node": alice.url() } }
    ]);
    put_org_in_units(&alice, units, json!([]), &[("alice", "product")], "product");
    assert_eq!(codes(&alice, "writer").await, [None]);
    describe(&alice, json!({}), json!([]));
    assert_eq!(codes(&alice, "writer").await, [gone()]);
}

#[tokio::test]
async fn a_name_reassigned_on_another_node_is_not_gone() {
    let (alice, bob, _, _) = common::talk::remote().await;
    agency_core::views::refresh(&alice.node).await.unwrap();
    let name = |participants: Value, agents: Value| {
        let units = json!([
            { "id": "product", "label": "Product", "head": "alice" },
            { "id": "web", "label": "Web", "parent": "product",
              "team": { "node": bob.url(), "owner": "alice", "participants": participants } }
        ]);
        put_org_in_units(&alice, units, agents, &[], "product");
    };
    name(json!({ "writer": "w-1" }), json!([one("w-1", "web")]));
    name(json!({ "writer": "w-2" }), json!([one("w-2", "web")]));
    let (status, answer) = read(&alice, "web", "writer").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(answer.get("code").is_none(), "{answer}");
    name(json!({}), json!([]));
    assert_eq!(read(&alice, "web", "writer").await.1["code"], "agentGone");
}

fn set_members(alice: &Running, members: Vec<agency_proto::org::Person>) {
    let current = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let body = agency_proto::OrgDefinition::successor_of(&current, alice.node.now_text())
        .with_people(members);
    let signed =
        agency_proto::Signed::sign(Kind::Org, body, id("alice"), alice.node.key()).unwrap();
    alice.node.store().save_org(&signed).unwrap();
}

#[tokio::test]
async fn a_member_who_left_and_an_agent_whose_id_now_names_a_member_are_not_departed_agents() {
    let (alice, _, _, _) = common::talk::remote().await;
    describe(&alice, json!({ "writer": "bob" }), json!([]));
    keep_refused(&alice, "writer", &[NO_AGENT]);
    describe(&alice, json!({}), json!([]));
    let members = alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
        .people;
    let remaining = members
        .iter()
        .filter(|one| one.id != id("bob"))
        .cloned()
        .collect();
    set_members(&alice, remaining);
    assert_eq!(codes(&alice, "writer").await, [None], "a member left");
    describe(
        &alice,
        json!({ "writer": "bob" }),
        json!([one("bob", "app")]),
    );
    describe(&alice, json!({}), json!([]));
    assert_eq!(codes(&alice, "writer").await, [gone()], "an agent left");
    set_members(&alice, members);
    assert_eq!(codes(&alice, "writer").await, [None], "a member has the id");
}

#[tokio::test]
async fn the_versions_are_read_back_to_a_missing_one_and_no_further_than_the_most() {
    let (alice, _, _) = ready().await;
    describe(
        &alice,
        json!({ "writer": "w-1" }),
        json!([one("w-1", "app")]),
    );
    keep_refused(&alice, "writer", &[NO_AGENT]);
    for _ in 0..MOST_VERSIONS_READ {
        describe(&alice, json!({}), json!([]));
    }
    assert_eq!(
        codes(&alice, "writer").await,
        [gone()],
        "the last one that is read"
    );
    describe(&alice, json!({}), json!([]));
    assert_eq!(codes(&alice, "writer").await, [None], "one too far back");

    describe(
        &alice,
        json!({ "writer": "w-1" }),
        json!([one("w-1", "app")]),
    );
    describe(&alice, json!({}), json!([]));
    let current = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let between = format!("orgs/acme.history/{:06}.json", current.body.version);
    describe(&alice, json!({}), json!([]));
    assert_eq!(codes(&alice, "writer").await, [gone()]);
    std::fs::remove_file(alice.data_dir().join(between)).unwrap();
    assert_eq!(
        codes(&alice, "writer").await,
        [None],
        "a version between is not there: it may have named someone else"
    );
}

#[tokio::test]
async fn a_name_of_the_nodes_own_map_is_gone_when_the_org_had_the_agent_and_never_on_a_wrong_id() {
    let (alice, memory, _) = ready().await;
    common::talk::in_units(&alice, None);
    with_people(
        &alice,
        "app",
        &[("AppLead", "app-lead"), ("Typo", "ap-lead")],
    );
    keep_refused(&alice, "AppLead", &[NO_AGENT]);
    assert_eq!(codes(&alice, "AppLead").await, [None], "still there");
    put_org_in_units(
        &alice,
        json!([
            { "id": "product", "label": "Product", "head": "alice" },
            { "id": "app", "label": "App", "parent": "product", "team": { "node": alice.url() } }
        ]),
        json!([]),
        &[("alice", "product")],
        "product",
    );
    assert_eq!(codes(&alice, "AppLead").await, [gone()]);
    memory.lock().unwrap().people = vec![agent("AppLead")];
    assert_eq!(
        codes(&alice, "AppLead").await,
        [gone()],
        "a message to it is refused whatever the runtime offers"
    );
    keep_refused(&alice, "Typo", &[NO_AGENT]);
    assert_eq!(
        codes(&alice, "Typo").await,
        [None],
        "the org never had that id"
    );
}

#[tokio::test]
async fn a_conversation_that_is_not_there_says_which_of_the_agent_and_the_team_is_gone() {
    let (alice, _, _) = ready().await;
    describe(
        &alice,
        json!({ "writer": "w-1" }),
        json!([one("w-1", "app")]),
    );
    describe(&alice, json!({}), json!([]));
    let said = |(status, answer): (StatusCode, Value)| {
        assert_eq!(status, StatusCode::NOT_FOUND, "{answer}");
        assert_eq!(answer["error"], "no such conversation");
        answer["code"].as_str().map(str::to_owned)
    };
    assert_eq!(said(read(&alice, "app", "writer").await), gone());
    assert_eq!(said(read(&alice, "app", "nobody").await), None);
    assert_eq!(said(read(&alice, "nope", "writer").await), None);
    let units = json!([
        { "id": "product", "label": "Product", "head": "alice" },
        { "id": "app", "label": "App", "parent": "product", "team": { "node": alice.url(), "owner": "alice" } }
    ]);
    put_org_in_units(&alice, units, json!([]), &[("alice", "product")], "product");
    assert_eq!(
        said(read(&alice, "web", "lead").await).as_deref(),
        Some("teamGone")
    );
}

fn signed_for(
    alice: &Running,
    key: &AccountKey,
    team: &str,
    change: impl Fn(&mut Message),
) -> Signed<Message> {
    let mut message = written(alice, key, team, "Are you there?").body;
    change(&mut message);
    Signed::sign(Kind::Message, message, key.public().device_id(), key).unwrap()
}

const WEB: &str = "/api/orgs/acme/teams/web/messages";
const NOPE: &str = "/api/orgs/acme/teams/nope/messages";

#[tokio::test]
async fn a_message_for_a_team_that_left_the_org_says_so_and_one_for_a_team_it_never_had_does_not() {
    let (alice, _, phone) = ready().await;
    describe(&alice, json!({}), json!([]));
    common::talk::in_units(&alice, None);
    let (status, answer) = send(&alice, WEB, &signed_for(&alice, &phone, "web", |_| ())).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{answer}");
    assert_eq!(answer["code"], "teamGone", "{answer}");
    let (status, answer) = send(&alice, NOPE, &signed_for(&alice, &phone, "nope", |_| ())).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{answer}");
    assert!(answer.get("code").is_none(), "{answer}");
    let elsewhere = signed_for(&alice, &phone, "app", |message| message.org = id("gone"));
    let (status, answer) = send(&alice, "/api/orgs/gone/teams/app/messages", &elsewhere).await;
    assert_eq!(
        (status, answer["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("teamGone")),
        "{answer}"
    );
}

#[tokio::test]
async fn an_org_that_cannot_be_read_is_the_nodes_failure_and_never_gone() {
    let (alice, _, phone) = ready().await;
    let signed = written(&alice, &phone, "app", "Are you there?");
    std::fs::write(alice.data_dir().join("orgs/acme.json"), "{ no definition").unwrap();
    for (status, answer) in [
        send(&alice, MESSAGES, &signed).await,
        read(&alice, "app", "lead").await,
    ] {
        assert!(status.is_server_error(), "{status}: {answer}");
        assert!(answer.get("code").is_none(), "{answer}");
    }
}

#[tokio::test]
async fn a_message_of_another_account_is_not_allowed_before_anything_is_said_of_the_team() {
    let (alice, _, phone) = ready().await;
    for (path, team) in [(MESSAGES, "app"), (NOPE, "nope")] {
        let theirs = signed_for(&alice, &phone, team, |message| message.account = id("bob"));
        let (status, answer) = send(&alice, path, &theirs).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{answer}");
        assert_eq!(answer["code"], "messageNotAllowed", "{path}: {answer}");
    }
}

#[tokio::test]
async fn a_guests_message_is_not_allowed_alike_for_a_team_that_is_there_and_one_that_is_not() {
    use common::guests::{call, with_guest, CAROL};
    let (alice, laptop) = with_guest().await;
    let mut answers = vec![];
    for (path, team) in [(MESSAGES, "app"), (NOPE, "nope")] {
        let signed = signed_for(&alice, &laptop, team, |message| {
            message.account = id("carol")
        });
        let sent = Some(json!({ "message": signed }));
        let (status, answer) = call(&alice, reqwest::Method::POST, path, CAROL, sent).await;
        assert_eq!(
            (status, answer["code"].as_str()),
            (403, Some("messageNotAllowed")),
            "{answer}"
        );
        answers.push(answer);
    }
    assert_eq!(answers[0], answers[1]);
    let read = "/api/orgs/acme/teams/app/conversations/lead/read";
    let mark = Some(json!({ "through": "r-1" }));
    let (status, answer) = call(&alice, reqwest::Method::POST, read, CAROL, mark).await;
    assert_eq!(status, 403);
    assert!(answer.get("code").is_none(), "another write: {answer}");
}

#[tokio::test]
async fn behind_a_sign_in_the_owner_without_the_token_and_a_loopback_write_have_no_code() {
    use common::access::{access_token, PUBLIC_HOST};
    let (alice, laptop) = common::guests::with_guest().await;
    let signed = signed_for(&alice, &laptop, "app", |_| ());
    let (status, answer) = send(&alice, MESSAGES, &signed).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{answer}");
    assert!(answer.get("code").is_none(), "nobody signed in: {answer}");
    let owner = access_token("alice@example.com", |_| {});
    let request = post(&alice, MESSAGES, &json!({ "message": signed }))
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1")
        .header("cf-access-jwt-assertion", owner);
    let (status, answer) = body(request.send().await.unwrap()).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{answer}");
    assert!(answer.get("code").is_none(), "a new page: {answer}");
}

#[tokio::test]
async fn a_message_without_the_write_token_has_no_code_since_a_new_page_sends_it() {
    let (alice, _, phone) = ready().await;
    let signed = written(&alice, &phone, "app", "Are you there?");
    let request = post(&alice, MESSAGES, &json!({ "message": signed }));
    let (status, answer) = body(request.send().await.unwrap()).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{answer}");
    assert!(answer.get("code").is_none(), "{answer}");
}
