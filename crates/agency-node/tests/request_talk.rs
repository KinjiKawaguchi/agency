//! A person asks back about a request ("Requests in talk" in docs/protocol.md): a client that asks reads it apart from
//! what waits for them, on either turn, with whether the team's reply is unread, until somebody picks an option.
mod common;

use agency_core::{members, seats, teams};
use agency_proto::seat::Seat;
use agency_proto::view::{RequestTurn, ThreadMessage};
use agency_proto::{Payload, Timestamp};
use common::claims::OWNER;
use common::guests::{call, with_guest, with_guest_and_runtime, CAROL};
use common::talk::{agent, ready};
use common::{answer, body, decide_as, get, id, post, Running, TOKEN};
use reqwest::{Method, StatusCode};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

type Memory = Arc<Mutex<agency_adapters::memory::MemoryRuntimeState>>;

const VIEW: &str = "/api/orgs/acme/teams/app/view";
const APART: &str = "/api/orgs/acme/teams/app/view?talk=apart";
const BOTH: &str = "/api/orgs/acme/teams/app/view?holds=apart&talk=apart";
const AGENT: &str = "/api/orgs/acme/teams/app/agents/backend";
const AT: &str = "2026-01-01T00:00:00Z";

async fn as_agent(running: &Running, op: &str, input: Value) -> Value {
    let call = post(running, &format!("{AGENT}/{op}"), &input).header("x-agency-token", TOKEN);
    let (status, answer) = body(call.send().await.unwrap()).await;
    assert_eq!(status, 200, "{answer}");
    answer
}

async fn seen(running: &Running, request: &str, up_to: &str) -> (StatusCode, Value) {
    let path = format!("/api/orgs/acme/teams/app/requests/{request}/seen");
    let call = post(running, &path, &json!({ "upTo": up_to })).header("x-agency-token", TOKEN);
    body(call.send().await.unwrap()).await
}

async fn read(running: &Running, path: &str) -> Value {
    let (status, snapshot) = body(get(running, path).send().await.unwrap()).await;
    assert_eq!(status, 200, "{snapshot}");
    snapshot
}

fn listed(snapshot: &Value) -> Vec<String> {
    let requests = snapshot["view"]["requests"].as_array().unwrap();
    let mut ids: Vec<String> = requests
        .iter()
        .map(|one| one["id"].as_str().unwrap().to_owned())
        .collect();
    ids.sort();
    ids
}

fn comment() -> Payload {
    Payload {
        text: "Why this one?".into(),
        choice: None,
        seen: None,
    }
}

/// Alice's node, with `r-1` that has no options and `a-1`, a proposal of the agent with one.
async fn with_proposal() -> (Running, Memory, agency_proto::AccountKey) {
    let (alice, memory, key) = ready().await;
    memory.lock().unwrap().people = vec![agent("backend")];
    let proposal = json!({
        "kind": "proposal",
        "title": "Make a key?",
        "context": "Why it matters.",
        "options": [{ "key": "a", "text": "Make it", "isRecommended": true }, { "key": "b", "text": "Leave it" }],
    });
    assert_eq!(as_agent(&alice, "ask", proposal).await["id"], "a-1");
    (alice, memory, key)
}

async fn reply(running: &Running) {
    as_agent(
        running,
        "reply",
        json!({ "request": "a-1", "text": "Because." }),
    )
    .await;
}

fn kept(running: &Running) -> Value {
    let path = running.data_dir().join("request-seen.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

#[tokio::test]
async fn a_commented_request_is_read_apart_on_either_turn_only_by_a_client_that_asks() {
    let (alice, _memory, key) = with_proposal().await;
    let before = read(&alice, APART).await;
    assert_eq!(before.get("inTalk"), None);
    assert_eq!(before["mine"], json!(["r-1", "a-1"]));

    decide_as(&alice, &key, "a-1", comment()).await.unwrap();

    let whole = read(&alice, VIEW).await;
    assert_eq!(listed(&whole), ["r-1"], "the team's turn");
    assert_eq!(whole.get("inTalk"), None);
    let apart = read(&alice, APART).await;
    assert_eq!(listed(&apart), ["a-1", "r-1"]);
    assert_eq!(apart["mine"], json!(["r-1"]));
    assert_eq!(apart["inTalk"], json!({ "a-1": { "isUnread": false } }));

    reply(&alice).await;

    let whole = read(&alice, VIEW).await;
    assert_eq!(
        whole["mine"],
        json!(["r-1", "a-1"]),
        "a client without talk"
    );
    let apart = read(&alice, APART).await;
    assert_eq!(listed(&apart), ["a-1", "r-1"]);
    assert_eq!(apart["mine"], json!(["r-1"]));
    let unread = json!({ "a-1": { "repliedAt": AT, "isUnread": true } });
    assert_eq!(apart["inTalk"], unread);
}

/// On the team's turn the view does not list the request, so whom it is for comes with the talk alone.
#[tokio::test]
async fn a_request_in_talk_on_the_teams_turn_says_whom_it_is_answered_for() {
    let (alice, memory, key) = ready().await;
    memory.lock().unwrap().people = vec![agent("backend")];
    let dan = Seat::new(id("dan"), "Dan (tax)");
    seats::add_seat(&alice.node, &id("acme"), dan).unwrap();
    alice
        .node
        .update_config(|config| {
            config.teams[0].people.insert("tax".into(), id("dan"));
        })
        .unwrap();
    let proposal = json!({
        "kind": "proposal",
        "title": "File it now?",
        "context": "Why it matters.",
        "to": "tax",
        "options": [{ "key": "a", "text": "File", "isRecommended": true }, { "key": "b", "text": "Wait" }],
    });
    assert_eq!(as_agent(&alice, "ask", proposal).await["id"], "a-1");

    decide_as(&alice, &key, "a-1", comment()).await.unwrap();

    let apart = read(&alice, APART).await;
    assert_eq!(apart["inTalk"], json!({ "a-1": { "isUnread": false } }));
    assert_eq!(
        apart["relayedFor"],
        json!({ "a-1": "Dan (tax)" }),
        "{apart}"
    );
}

#[tokio::test]
async fn a_reply_the_person_has_seen_is_read_and_the_record_never_goes_back() {
    let (alice, _memory, key) = with_proposal().await;
    decide_as(&alice, &key, "a-1", comment()).await.unwrap();
    reply(&alice).await;

    let answered = seen(&alice, "a-1", "2030-01-01T00:00:00Z").await;

    assert_eq!(answered, (StatusCode::OK, json!({})));
    let apart = read(&alice, APART).await;
    let read_reply = json!({ "a-1": { "repliedAt": AT, "isUnread": false } });
    assert_eq!(apart["inTalk"], read_reply);
    let record = json!({ "teams": { "alice/acme/app": { "a-1": AT } } });
    assert_eq!(kept(&alice), record, "no later than the newest message");

    let earlier = seen(&alice, "a-1", "2025-01-01T00:00:00Z").await;
    assert_eq!(earlier, (StatusCode::OK, json!({})));
    assert_eq!(kept(&alice), record);
}

#[tokio::test]
async fn every_request_that_is_not_in_talk_is_refused_alike() {
    let (alice, _memory, _key) = with_proposal().await;

    let waiting = seen(&alice, "a-1", AT).await;
    let without_options = seen(&alice, "r-1", AT).await;
    let absent = seen(&alice, "r-9", AT).await;

    assert_eq!(waiting.0, StatusCode::NOT_FOUND, "{waiting:?}");
    assert_eq!(without_options, waiting);
    assert_eq!(absent, waiting);
    assert!(!alice.data_dir().join("request-seen.json").exists());
    let other = get(&alice, &format!("{VIEW}?talk=gone")).send().await;
    assert_eq!(other.unwrap().status(), 400);
}

#[tokio::test]
async fn a_picked_option_ends_the_talk_and_a_closed_request_leaves_no_record() {
    let (alice, memory, key) = with_proposal().await;
    decide_as(&alice, &key, "a-1", comment()).await.unwrap();
    reply(&alice).await;
    assert_eq!(seen(&alice, "a-1", AT).await.0, StatusCode::OK);

    decide_as(&alice, &key, "a-1", answer("a")).await.unwrap();

    let apart = read(&alice, APART).await;
    assert_eq!(apart.get("inTalk"), None);
    assert_eq!(
        seen(&alice, "a-1", AT).await.0,
        StatusCode::NOT_FOUND,
        "decided"
    );
    assert_eq!(kept(&alice)["teams"]["alice/acme/app"]["a-1"], AT, "open");

    memory.lock().unwrap().asked.clear();
    read(&alice, APART).await;

    assert_eq!(kept(&alice), json!({ "teams": {} }));
}

#[tokio::test]
async fn a_held_request_is_in_the_held_list_alone() {
    let (alice, _memory, key) = with_proposal().await;
    decide_as(&alice, &key, "a-1", comment()).await.unwrap();
    reply(&alice).await;
    let path = "/api/orgs/acme/teams/app/requests/a-1/hold";
    let call = post(&alice, path, &json!({})).header("x-agency-token", TOKEN);
    assert_eq!(call.send().await.unwrap().status(), 200);

    let both = read(&alice, BOTH).await;

    assert!(both["held"].get("a-1").is_some(), "{both}");
    assert_eq!(both.get("inTalk"), None);
    assert_eq!(both["mine"], json!(["r-1"]));
}

/// Alice has commented on `a-1`, has its reply, and has put it off; then someone else's comment puts it on the team's
/// turn, which leaves her hold.
async fn held_then_on_the_teams_turn() -> Running {
    let (alice, memory, key) = with_proposal().await;
    decide_as(&alice, &key, "a-1", comment()).await.unwrap();
    reply(&alice).await;
    let path = "/api/orgs/acme/teams/app/requests/a-1/hold";
    let until = json!({ "until": "2027-01-01T00:00:00Z" });
    let call = post(&alice, path, &until).header("x-agency-token", TOKEN);
    assert_eq!(call.send().await.unwrap().status(), 200);
    {
        let mut state = memory.lock().unwrap();
        let request = &mut state.asked[0];
        request.thread.as_mut().unwrap().push(ThreadMessage {
            from: "bob".into(),
            text: "And the other one?".into(),
            choice: None,
            by: Some(id("bob")),
            at: Timestamp::parse(AT).unwrap(),
        });
        request.waiting = Some(RequestTurn::Team);
    }
    alice
}

#[tokio::test]
async fn a_held_request_on_the_teams_turn_is_in_talk_only_for_a_client_that_lists_no_holds() {
    let alice = held_then_on_the_teams_turn().await;

    let both = read(&alice, BOTH).await;
    let talk = read(&alice, APART).await;

    assert_eq!(both.get("inTalk"), None);
    assert_eq!(both.get("held"), None);
    assert_eq!(listed(&both), ["r-1"]);
    assert!(talk["inTalk"].get("a-1").is_some(), "{talk}");
}

#[tokio::test]
async fn a_hold_whose_time_has_passed_keeps_nothing_out_of_talk() {
    let alice = held_then_on_the_teams_turn().await;
    let path = alice.data_dir().join("request-holds.json");
    let record = std::fs::read_to_string(&path).unwrap();
    assert!(record.contains("2027-01-01T00:00:00Z"), "{record}");
    let passed = record.replace("2027-01-01T00:00:00Z", "2000-01-01T00:00:00Z");
    std::fs::write(&path, passed).unwrap();

    let both = read(&alice, BOTH).await;

    assert!(both["inTalk"].get("a-1").is_some(), "{both}");
}

/// Alice's node with carol a guest, and `a-1`, a proposal to `finance`, which is carol's to decide, with a
/// message of each of `writers` on it and the turn with the team.
async fn with_finance_talk(writers: &[&str]) -> (Running, Memory) {
    let (alice, _laptop, memory) = with_guest_and_runtime().await;
    memory.lock().unwrap().people = vec![agent("backend")];
    let proposal = json!({
        "kind": "proposal",
        "title": "Pay it now?",
        "context": "Why it matters.",
        "to": "finance",
        "options": [{ "key": "a", "text": "Pay", "isRecommended": true }, { "key": "b", "text": "Wait" }],
    });
    assert_eq!(as_agent(&alice, "ask", proposal).await["id"], "a-1");
    // As the runtime has it once they have commented from another program.
    {
        let mut state = memory.lock().unwrap();
        let request = &mut state.asked[0];
        let comment = |writer: &&str| ThreadMessage {
            from: (*writer).into(),
            text: "Which invoice?".into(),
            choice: None,
            by: Some(id(writer)),
            at: Timestamp::parse(AT).unwrap(),
        };
        request.thread = Some(writers.iter().map(comment).collect());
        request.waiting = Some(RequestTurn::Team);
    }
    (alice, memory)
}

#[tokio::test]
async fn a_request_a_person_wrote_on_but_does_not_decide_is_not_in_their_talk() {
    let (alice, _memory) = with_finance_talk(&["alice", "carol"]).await;

    // Behind Access, alice writes signed in, through the public host.
    let own = read(&alice, APART).await;
    let path = "/api/orgs/acme/teams/app/requests/a-1/seen";
    let body = Some(json!({ "upTo": AT }));
    let marked = call(&alice, Method::POST, path, OWNER, body).await;

    assert_eq!(own.get("inTalk"), None);
    assert_eq!(marked.0, 404, "{marked:?}");
}

#[tokio::test]
async fn a_guest_reads_and_marks_the_talk_of_its_own_request_alone() {
    let (alice, _memory) = with_finance_talk(&["carol"]).await;

    let (status, team) = call(&alice, Method::GET, APART, CAROL, None).await;
    assert_eq!(status, 200, "{team}");
    assert_eq!(team["inTalk"], json!({ "a-1": { "isUnread": false } }));
    assert_eq!(listed(&team), ["a-1", "r-2"], "nothing but carol's own");

    let up_to = Some(json!({ "upTo": AT }));
    let path = "/api/orgs/acme/teams/app/requests/a-1/seen";
    let (status, answer) = call(&alice, Method::POST, path, CAROL, up_to.clone()).await;
    assert_eq!((status, answer), (200, json!({})));
    let record = json!({ "teams": { "carol/acme/app": { "a-1": AT } } });
    assert_eq!(kept(&alice), record);

    let path = "/api/orgs/acme/teams/app/requests/r-1/seen";
    assert_eq!(call(&alice, Method::POST, path, CAROL, up_to).await.0, 404);
}

#[tokio::test]
async fn a_guest_the_team_does_not_address_is_refused_as_a_read_of_it_is() {
    let (alice, _laptop) = with_guest().await;
    alice
        .node
        .update_config(|config| config.teams.iter_mut().for_each(|team| team.people.clear()))
        .unwrap();

    let read = call(&alice, Method::GET, APART, CAROL, None).await;
    let path = "/api/orgs/acme/teams/app/requests/r-2/seen";
    let body = Some(json!({ "upTo": AT }));
    let marked = call(&alice, Method::POST, path, CAROL, body).await;

    assert_eq!(read.0, 404, "{read:?}");
    assert_eq!(marked, read);
}

/// Carol's node record beside alice's own, as if both had seen a reply.
async fn both_saw() -> (Running, Value) {
    let (alice, _laptop) = with_guest().await;
    let record = json!({ "teams": {
        "alice/acme/app": { "a-1": AT },
        "carol/acme/app": { "a-1": AT },
    } });
    std::fs::write(
        alice.data_dir().join("request-seen.json"),
        record.to_string(),
    )
    .unwrap();
    alice
        .node
        .update_config(|config| config.teams.iter_mut().for_each(|team| team.people.clear()))
        .unwrap();
    (alice, record)
}

#[tokio::test]
async fn a_removed_member_leaves_no_record_of_what_they_saw() {
    let (alice, _record) = both_saw().await;

    members::remove_member(&alice.node, &id("acme"), &id("carol")).unwrap();

    let left = json!({ "teams": { "alice/acme/app": { "a-1": AT } } });
    assert_eq!(kept(&alice), left);
}

#[tokio::test]
async fn a_node_that_cannot_read_what_was_seen_removes_no_member_and_no_team() {
    let (alice, _record) = both_saw().await;
    std::fs::write(alice.data_dir().join("request-seen.json"), b"{ not json").unwrap();
    let version = || {
        let kept = alice.node.store().load_org(&id("acme")).unwrap();
        kept.unwrap().body.version
    };
    let before = version();

    assert!(members::remove_member(&alice.node, &id("acme"), &id("carol")).is_err());
    assert!(teams::remove(&alice.node, &id("acme"), &id("app")).is_err());

    assert_eq!(version(), before, "no version is signed");
}

async fn put_off(running: &Running, input: Value) {
    let path = "/api/orgs/acme/teams/app/requests/a-1/hold";
    let call = post(running, path, &input)
        .header("x-agency-token", TOKEN)
        .header("x-agency-client", "linux/1.0.0");
    let (status, answer) = body(call.send().await.unwrap()).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["claimedClient"], "linux 1.0.0");
}

async fn authored(running: &Running, agent: &str) -> Value {
    let path = format!("/api/orgs/acme/teams/app/agents/{agent}/requests");
    let call = get(running, &path).header("x-agency-token", TOKEN);
    let (status, answer) = body(call.send().await.unwrap()).await;
    assert_eq!(status, 200, "{answer}");
    answer
}

#[tokio::test]
async fn only_the_author_gets_the_time_and_nothing_else_of_a_hold() {
    let (home, memory, _) = with_proposal().await;
    memory.lock().unwrap().people.push(agent("frontend"));
    let before = authored(&home, "backend").await;
    put_off(&home, json!({})).await;
    let mut expected = before;
    expected["heldUntil"] = json!({"a-1": null});
    assert_eq!(authored(&home, "backend").await, expected);
    let until = "2027-01-01T00:00:00Z";
    put_off(&home, json!({"until": until})).await;
    expected["heldUntil"] = json!({"a-1": until});
    assert_eq!(authored(&home, "backend").await, expected);
    assert!(authored(&home, "frontend").await.get("heldUntil").is_none());
}

#[tokio::test]
async fn changing_what_was_held_returns_it_to_the_inbox_once() {
    let (home, memory, _) = with_proposal().await;
    put_off(&home, json!({})).await;
    let before = read(&home, BOTH).await;
    assert!(before.get("changed").is_none());
    memory.lock().unwrap().asked[0].document = Some("A new proposal.".into());
    let after = read(&home, BOTH).await;
    assert_eq!(after["changed"], json!(["a-1"]));
    assert_eq!(after["mine"], json!(["r-1", "a-1"]));
    assert!(after.get("held").is_none());
    assert!(after.get("inTalk").is_none());
    assert!(authored(&home, "backend").await.get("heldUntil").is_none());
    put_off(&home, json!({})).await;
    assert!(read(&home, BOTH).await.get("changed").is_none());
}

#[tokio::test]
async fn a_reply_stays_in_talk_but_a_changed_option_returns_and_notifies_once() {
    use agency_core::push::notify_waiting;
    let (home, memory, key) = with_proposal().await;
    let input = json!({"token": "ab12".repeat(16), "environment": "sandbox", "label": "Phone"});
    let call = post(&home, "/api/push/tokens", &input).header("x-agency-token", TOKEN);
    assert_eq!(call.send().await.unwrap().status(), 200);
    notify_waiting(&home.node).await.unwrap();
    decide_as(&home, &key, "a-1", comment()).await.unwrap();
    reply(&home).await;
    notify_waiting(&home.node).await.unwrap();
    assert!(home.notifier.0.lock().unwrap().sent.is_empty());
    assert_eq!(read(&home, BOTH).await["mine"], json!(["r-1"]));
    memory
        .lock()
        .unwrap()
        .requests
        .push(("r-2".into(), "Another question?".into()));
    notify_waiting(&home.node).await.unwrap();
    let waiting = home.notifier.0.lock().unwrap().sent.clone();
    assert_eq!(waiting.len(), 1);
    assert_eq!(
        waiting[0].1.badge, 2,
        "a reply alone leaves its request out of the badge"
    );
    memory.lock().unwrap().asked[0].options[0].text = "Another option".into();
    let changed = read(&home, BOTH).await;
    assert_eq!(changed["mine"], json!(["r-1", "r-2", "a-1"]));
    assert!(changed.get("inTalk").is_none());
    assert_eq!(changed["changed"], json!(["a-1"]));
    notify_waiting(&home.node).await.unwrap();
    notify_waiting(&home.node).await.unwrap();
    let sent = home.notifier.0.lock().unwrap().sent.clone();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[1].1.badge, 3);
}

#[tokio::test]
async fn removing_all_options_also_changes_a_commented_proposal() {
    let (home, memory, key) = with_proposal().await;
    decide_as(&home, &key, "a-1", comment()).await.unwrap();
    reply(&home).await;
    memory.lock().unwrap().asked[0].options.clear();
    let changed = read(&home, BOTH).await;
    assert_eq!(changed["changed"], json!(["a-1"]));
    assert!(changed.get("inTalk").is_none());
}

#[tokio::test]
async fn an_expired_hold_reminds_the_reader_once_after_the_revision_notice() {
    use agency_core::push::notify_waiting;
    let (home, memory, key) = with_proposal().await;
    let input = json!({"token": "ab12".repeat(16), "environment": "sandbox", "label": "Phone"});
    let call = post(&home, "/api/push/tokens", &input).header("x-agency-token", TOKEN);
    assert_eq!(call.send().await.unwrap().status(), 200);
    notify_waiting(&home.node).await.unwrap();
    decide_as(&home, &key, "a-1", comment()).await.unwrap();
    reply(&home).await;
    memory.lock().unwrap().asked[0].options[0].text = "Another option".into();
    notify_waiting(&home.node).await.unwrap();
    assert_eq!(home.notifier.0.lock().unwrap().sent.len(), 1);
    let until =
        agency_proto::clock::format(home.node.now() + agency_proto::clock::Duration::hours(1));
    put_off(&home, json!({ "until": until })).await;
    notify_waiting(&home.node).await.unwrap();
    assert_eq!(home.notifier.0.lock().unwrap().sent.len(), 1);
    home.clock.advance(agency_proto::clock::Duration::hours(1));
    notify_waiting(&home.node).await.unwrap();
    notify_waiting(&home.node).await.unwrap();
    assert_eq!(home.notifier.0.lock().unwrap().sent.len(), 2);
}

#[tokio::test]
async fn a_timed_hold_reminds_the_reader_of_a_request_in_talk() {
    use agency_core::push::notify_waiting;
    let (home, _, key) = with_proposal().await;
    let input = json!({"token": "ab12".repeat(16), "environment": "sandbox", "label": "Phone"});
    let call = post(&home, "/api/push/tokens", &input).header("x-agency-token", TOKEN);
    assert_eq!(call.send().await.unwrap().status(), 200);
    notify_waiting(&home.node).await.unwrap();
    decide_as(&home, &key, "a-1", comment()).await.unwrap();
    reply(&home).await;
    let until =
        agency_proto::clock::format(home.node.now() + agency_proto::clock::Duration::hours(1));
    put_off(&home, json!({ "until": until })).await;
    notify_waiting(&home.node).await.unwrap();
    assert!(home.notifier.0.lock().unwrap().sent.is_empty());
    home.clock.advance(agency_proto::clock::Duration::hours(1));
    notify_waiting(&home.node).await.unwrap();
    notify_waiting(&home.node).await.unwrap();
    let sent = &home.notifier.0.lock().unwrap().sent;
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0].1.badge, 1,
        "only the ordinary waiting request counts"
    );
}

#[tokio::test]
async fn a_timed_hold_reminds_a_guest_of_their_request_in_talk() {
    use agency_core::push::{notify_waiting, NoticeKind};
    let (home, _) = with_finance_talk(&["carol"]).await;
    let token = "ab12".repeat(16);
    let input = json!({ "token": token, "environment": "sandbox", "label": "Phone" });
    assert_eq!(
        call(&home, Method::POST, "/api/push/tokens", CAROL, Some(input))
            .await
            .0,
        200
    );
    reply(&home).await;
    notify_waiting(&home.node).await.unwrap();
    let until =
        agency_proto::clock::format(home.node.now() + agency_proto::clock::Duration::minutes(5));
    let hold = "/api/orgs/acme/teams/app/requests/a-1/hold";
    assert_eq!(
        call(
            &home,
            Method::POST,
            hold,
            CAROL,
            Some(json!({ "until": until }))
        )
        .await
        .0,
        200
    );
    notify_waiting(&home.node).await.unwrap();
    assert!(home.notifier.0.lock().unwrap().sent.is_empty());
    home.clock
        .advance(agency_proto::clock::Duration::minutes(5));
    notify_waiting(&home.node).await.unwrap();
    notify_waiting(&home.node).await.unwrap();
    let sent = &home.notifier.0.lock().unwrap().sent;
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].0, token);
    assert_eq!(
        sent[0].1.badge, 1,
        "only the guest's ordinary waiting request counts"
    );
    assert!(matches!(&sent[0].1.kind, NoticeKind::Request { request, .. } if request == "a-1"));
}

#[tokio::test]
async fn an_upgrade_records_the_owners_existing_proposal_revision() {
    use agency_core::push::notify_waiting;
    let (home, memory, key) = with_proposal().await;
    let input = json!({ "token": "ab12".repeat(16), "environment": "sandbox", "label": "Phone" });
    let call = post(&home, "/api/push/tokens", &input).header("x-agency-token", TOKEN);
    assert_eq!(call.send().await.unwrap().status(), 200);
    decide_as(&home, &key, "a-1", comment()).await.unwrap();
    reply(&home).await;
    memory.lock().unwrap().asked[0].options[0].text = "An existing revision".into();
    home.node
        .store()
        .save_notified(&["acme/app/r-1".into()])
        .unwrap();
    assert_eq!(notify_waiting(&home.node).await.unwrap().sent, 0);
    memory.lock().unwrap().asked[0].options[0].text = "A later revision".into();
    assert_eq!(notify_waiting(&home.node).await.unwrap().sent, 1);
}

#[tokio::test]
async fn an_upgrade_records_the_guests_existing_proposal_revision() {
    use agency_core::push::notify_waiting;
    let (home, memory) = with_finance_talk(&[]).await;
    reply(&home).await;
    let hold = "/api/orgs/acme/teams/app/requests/a-1/hold";
    assert_eq!(
        call(&home, Method::POST, hold, CAROL, Some(json!({})))
            .await
            .0,
        200
    );
    let input = json!({ "token": "ab12".repeat(16), "environment": "sandbox", "label": "Phone" });
    assert_eq!(
        call(&home, Method::POST, "/api/push/tokens", CAROL, Some(input))
            .await
            .0,
        200
    );
    memory.lock().unwrap().asked[0].options[0].text = "An existing revision".into();
    let guest = agency_proto::client::GuestRef {
        org: id("acme"),
        member: id("carol"),
    };
    home.node
        .store()
        .save_guest_notified(&guest, &["acme/app/r-2".into()])
        .unwrap();
    assert_eq!(notify_waiting(&home.node).await.unwrap().sent, 0);
    memory.lock().unwrap().asked[0].options[0].text = "A later revision".into();
    assert_eq!(notify_waiting(&home.node).await.unwrap().sent, 1);
}

#[tokio::test]
async fn a_revision_is_told_after_a_reminder_from_an_older_hold_record() {
    use agency_core::push::notify_waiting;
    let (home, memory, key) = with_proposal().await;
    let input = json!({ "token": "ab12".repeat(16), "environment": "sandbox", "label": "Phone" });
    let call = post(&home, "/api/push/tokens", &input).header("x-agency-token", TOKEN);
    assert_eq!(call.send().await.unwrap().status(), 200);
    notify_waiting(&home.node).await.unwrap();
    decide_as(&home, &key, "a-1", comment()).await.unwrap();
    reply(&home).await;
    let until =
        agency_proto::clock::format(home.node.now() + agency_proto::clock::Duration::hours(1));
    put_off(&home, json!({ "until": until })).await;
    let mut holds = home.node.store().request_holds().unwrap();
    holds
        .teams
        .get_mut("alice/acme/app")
        .unwrap()
        .get_mut("a-1")
        .unwrap()
        .proposal = None;
    home.node.store().save_request_holds(&holds).unwrap();
    home.clock.advance(agency_proto::clock::Duration::hours(1));
    assert_eq!(notify_waiting(&home.node).await.unwrap().sent, 1);
    memory.lock().unwrap().asked[0].options[0].text = "A later revision".into();
    assert_eq!(notify_waiting(&home.node).await.unwrap().sent, 1);
}

#[tokio::test]
async fn only_the_hosted_member_gets_the_group_capability_with_their_account() {
    let (home, _) = with_guest().await;
    let (status, owner) = call(&home, Method::GET, "/api/me", OWNER, None).await;
    assert_eq!(status, 200);
    assert!(owner.get("supportsRequestGroups").is_none());
    let parsed: agency_proto::client::Me = serde_json::from_value(owner).unwrap();
    assert!(!parsed.supports_request_groups);
    let (status, guest) = call(&home, Method::GET, "/api/me", CAROL, None).await;
    assert_eq!(status, 200);
    assert_eq!(guest["supportsRequestGroups"], true);
}
