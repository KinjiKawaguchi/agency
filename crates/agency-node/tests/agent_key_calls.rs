//! Calls with an agent key (agency#1167, step 2; docs/protocol.md, "Agent keys"): the holder of a key the node's owner
//! granted to `backend` of acme/app uses `backend`'s own tools on `/fed/v1/teams/acme/app/agents/backend/…`, and
//! nothing else. Each failed check gets the answer an unauthenticated federation request gets (404); the rate and a key's
//! share of signatures kept are 429.
mod common;

use agency_adapters::files::DataDir;
use agency_core::agent_keys::{
    self, admit, Call, CallAuth, AHEAD_SECONDS, CALLS_A_MINUTE, SIGNATURES_A_KEY,
};
use agency_core::ports::AgentKeyStore;
use agency_proto::agent_call::AgentCall;
use agency_proto::clock::{self, Duration};
use common::agent_keys::{
    answer_to, audience, call, grant_from, grant_in, key, send, send_with, sign, Signed,
};
use common::talk::{agent, Memory};
use common::{alice, id, Running};
use reqwest::StatusCode;
use serde_json::{json, Value};

const BACKEND: &str = "/fed/v1/teams/acme/app/agents/backend";

/// alice's node, whose team acme/app has the agents `backend` and `frontend`, a participant `carol` the runtime says
/// is a person, and the member bob as `reviewer`, whom the runtime lists as an agent.
async fn team() -> (Running, Memory) {
    let (alice, memory) = alice().await;
    let mut carol = agent("carol");
    carol.kind = agency_proto::view::PersonKind::Human;
    memory.lock().unwrap().people = vec![
        agent("backend"),
        agent("frontend"),
        carol,
        agent("reviewer"),
    ];
    // Past the start: a node takes no call signed less than `AHEAD_SECONDS` after it started.
    alice.clock.advance(Duration::seconds(AHEAD_SECONDS));
    (alice, memory)
}

fn grant(alice: &Running, seed: u8, name: &str) {
    grant_in(alice, "app", seed, name);
}

fn question(title: &str) -> Value {
    json!({ "kind": "question", "title": title, "context": "Why it matters." })
}

fn grants(alice: &Running) -> Vec<agent_keys::AgentKeyGrant> {
    DataDir::new(alice.data_dir()).agent_keys().unwrap()
}

#[tokio::test]
async fn a_granted_key_uses_its_agents_own_tools_and_the_node_notes_its_last_use() {
    let (alice, memory) = team().await;
    grant(&alice, 1, "backend");
    let (status, asked) = call(
        &alice,
        1,
        "POST",
        &format!("{BACKEND}/ask"),
        &question("May I merge?"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{asked}");
    let filed = asked["id"].as_str().unwrap().to_owned();
    let view = reqwest::get(format!("{}/api/orgs/acme/teams/app/view", alice.url()))
        .await
        .unwrap()
        .json::<Value>()
        .await
        .unwrap();
    let ours = view["view"]["requests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["id"] == filed.as_str())
        .expect("in the owner's inbox");
    assert_eq!(ours["from"], "backend");
    assert_eq!(memory.lock().unwrap().asked.len(), 1);
    let (status, inbox) = call(
        &alice,
        1,
        "GET",
        &format!("{BACKEND}/requests"),
        &Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{inbox}");
    assert!(inbox["requests"]
        .as_array()
        .unwrap()
        .iter()
        .any(|request| request["id"] == filed.as_str()));
    let (status, directory) = call(
        &alice,
        1,
        "GET",
        &format!("{BACKEND}/directory"),
        &Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{directory}");
    let (status, log) = call(
        &alice,
        1,
        "GET",
        &format!("{BACKEND}/agent-messages"),
        &Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{log}");

    let first = clock::format(alice.node.now());
    let kept = &grants(&alice)[0];
    assert_eq!(kept.last_used_at.as_deref(), Some(first.as_str()));
    assert_eq!(kept.last_caller.as_deref(), Some("127.0.0.1"));

    // Written at most once a minute while the caller stays the same.
    alice.clock.advance(Duration::seconds(59));
    let (status, _) = call(
        &alice,
        1,
        "GET",
        &format!("{BACKEND}/directory"),
        &Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        grants(&alice)[0].last_used_at.as_deref(),
        Some(first.as_str())
    );
    alice.clock.advance(Duration::seconds(1));
    let (status, _) = call(
        &alice,
        1,
        "GET",
        &format!("{BACKEND}/directory"),
        &Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let later = clock::format(alice.node.now());
    assert_eq!(
        grants(&alice)[0].last_used_at.as_deref(),
        Some(later.as_str())
    );

    // Through the tunnel on this machine, the caller is the one Cloudflare names.
    let target = format!("{BACKEND}/directory");
    let signed = sign(&alice, &key(1), "GET", &target, b"");
    let tunnel = [("cf-connecting-ip", "203.0.113.7")];
    let (status, _) = send_with(&alice, "GET", &target, b"", &signed, &tunnel).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        grants(&alice)[0].last_caller.as_deref(),
        Some("203.0.113.7")
    );
}

#[tokio::test]
async fn a_key_never_acts_as_another_agent_another_team_a_member_or_a_person() {
    let (alice, _) = team().await;
    grant(&alice, 1, "backend");
    for target in [
        "/fed/v1/teams/acme/app/agents/frontend/requests",
        "/fed/v1/teams/acme/web/agents/backend/requests",
        "/fed/v1/teams/other/app/agents/backend/requests",
    ] {
        let (status, said) = call(&alice, 1, "GET", target, &Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{target}: {said}");
        assert_eq!(said, json!({ "error": "not found" }), "{target}");
    }

    grant(&alice, 2, "carol");
    let (status, _) = call(
        &alice,
        2,
        "GET",
        "/fed/v1/teams/acme/app/agents/carol/requests",
        &Value::Null,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "a participant the runtime says is a person"
    );

    grant(&alice, 3, "reviewer");
    let (status, _) = call(
        &alice,
        3,
        "GET",
        "/fed/v1/teams/acme/app/agents/reviewer/requests",
        &Value::Null,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "an agent until it is a member's name"
    );
    alice
        .node
        .update_config(|config| {
            config.teams[0].people.insert("reviewer".into(), id("bob"));
        })
        .unwrap();
    let (status, _) = call(
        &alice,
        3,
        "GET",
        "/fed/v1/teams/acme/app/agents/reviewer/requests",
        &Value::Null,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "a member's runtime name, whatever the runtime says of it"
    );
}

#[tokio::test]
async fn each_failed_check_is_answered_as_an_unauthenticated_request() {
    let (alice, _) = team().await;
    grant(&alice, 1, "backend");
    let target = format!("{BACKEND}/ask");
    let words = serde_json::to_vec(&question("May I merge?")).unwrap();
    let good = || sign(&alice, &key(1), "POST", &target, &words);
    let refused = |what: &'static str| {
        move |(status, said): (StatusCode, Value)| {
            assert_eq!(status, StatusCode::NOT_FOUND, "{what}: {said}");
            assert_eq!(said, json!({ "error": "not found" }), "{what}");
        }
    };

    let no_key = Signed {
        key: String::new(),
        ..good()
    };
    refused("no key")(send(&alice, "POST", &target, &words, &no_key).await);
    let no_signature = Signed {
        signature: String::new(),
        ..good()
    };
    refused("no signature")(send(&alice, "POST", &target, &words, &no_signature).await);
    let bad_date = Signed {
        date: "yesterday".into(),
        ..good()
    };
    refused("a time that does not parse")(send(&alice, "POST", &target, &words, &bad_date).await);
    let stranger = sign(&alice, &key(9), "POST", &target, &words);
    refused("a key no grant holds")(send(&alice, "POST", &target, &words, &stranger).await);
    let other_words = serde_json::to_vec(&question("May I deploy?")).unwrap();
    refused("other words than were signed")(
        send(&alice, "POST", &target, &other_words, &good()).await,
    );
    let elsewhere = {
        let date = clock::format_millis(alice.node.now());
        let other = "0881dc11d90faa5bd241e84dd481c251";
        Signed {
            key: String::from(key(1).public()),
            signature: AgentCall::new("POST", &target, &words, &date, other).sign(&key(1)),
            date,
            audience: other.into(),
        }
    };
    refused("made for another node")(send(&alice, "POST", &target, &words, &elsewhere).await);
    // Ten minutes after the node started, so that only the skew refuses these.
    alice.clock.advance(Duration::minutes(10));
    let dated = |off: Duration| {
        let date = clock::format_millis(alice.node.now() + off);
        Signed {
            key: String::from(key(1).public()),
            signature: AgentCall::new("POST", &target, &words, &date, &audience(&alice))
                .sign(&key(1)),
            date,
            audience: audience(&alice),
        }
    };
    let stale = dated(-Duration::minutes(6));
    refused("signed six minutes ago")(send(&alice, "POST", &target, &words, &stale).await);
    let ahead = dated(Duration::minutes(6));
    refused("signed six minutes ahead")(send(&alice, "POST", &target, &words, &ahead).await);

    let read = format!("{BACKEND}/requests?limit=5");
    let signed = sign(&alice, &key(1), "GET", &read, b"");
    let (status, _) = send(
        &alice,
        "GET",
        &format!("{BACKEND}/requests?limit=6"),
        b"",
        &signed,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "a signed read sent with another query"
    );
    let (status, said) = send(&alice, "GET", &read, b"", &signed).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    refused("the same call again")(send(&alice, "GET", &read, b"", &signed).await);

    let once = good();
    let (status, said) = send(&alice, "POST", &target, &words, &once).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    refused("a write sent again")(send(&alice, "POST", &target, &words, &once).await);
}

#[tokio::test]
async fn a_grant_that_names_addresses_takes_calls_from_them_only() {
    let (alice, _) = team().await;
    grant_from(
        &alice,
        "app",
        1,
        "backend",
        &["203.0.113.0/24", "2001:db8::/48"],
    );
    grant(&alice, 2, "frontend");
    let directory = |name: &str| format!("/fed/v1/teams/acme/app/agents/{name}/directory");
    let from = |seed: u8, name: &'static str, caller: Option<&'static str>| {
        let target = directory(name);
        let signed = sign(&alice, &key(seed), "GET", &target, b"");
        let alice = &alice;
        async move {
            let tunnel: Vec<(&str, &str)> = caller
                .map(|ip| ("cf-connecting-ip", ip))
                .into_iter()
                .collect();
            send_with(alice, "GET", &target, b"", &signed, &tunnel).await
        }
    };

    for inside in ["203.0.113.7", "203.0.113.254", "2001:db8:0:1::9"] {
        let (status, said) = from(1, "backend", Some(inside)).await;
        assert_eq!(status, StatusCode::OK, "{inside}: {said}");
    }
    assert_eq!(
        grants(&alice)[0].last_caller.as_deref(),
        Some("2001:db8:0:1::9")
    );
    for outside in [
        Some("198.51.100.7"),
        Some("203.0.114.7"),
        Some("2001:db9::1"),
        None,
    ] {
        let (status, said) = from(1, "backend", outside).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{outside:?}: {said}");
        assert_eq!(
            said,
            json!({ "error": "not found" }),
            "answered as an unauthenticated request"
        );
    }
    assert_eq!(
        grants(&alice)[0].last_caller.as_deref(),
        Some("2001:db8:0:1::9"),
        "a refused call is not noted as the key's last use"
    );
    // A grant that names no address takes calls from anywhere, the node's own machine included.
    for anywhere in [Some("198.51.100.7"), None] {
        let (status, said) = from(2, "frontend", anywhere).await;
        assert_eq!(status, StatusCode::OK, "{anywhere:?}: {said}");
    }
}

#[tokio::test]
async fn a_revoke_by_the_cli_stops_the_key_at_its_next_call_and_an_expired_grant_holds_nothing() {
    let (alice, _) = team().await;
    grant(&alice, 1, "backend");
    let (status, _) = call(
        &alice,
        1,
        "GET",
        &format!("{BACKEND}/requests"),
        &Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    agent_keys::revoke_grant(
        &DataDir::new(alice.data_dir()),
        &key(1).public().fingerprint(),
        alice.node.now(),
    )
    .unwrap();
    let (status, _) = call(
        &alice,
        1,
        "GET",
        &format!("{BACKEND}/requests"),
        &Value::Null,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "revoked while the node runs, with no restart"
    );

    grant(&alice, 2, "backend");
    let (status, _) = call(
        &alice,
        2,
        "GET",
        &format!("{BACKEND}/requests"),
        &Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    alice.clock.advance(Duration::days(30));
    let (status, _) = call(
        &alice,
        2,
        "GET",
        &format!("{BACKEND}/requests"),
        &Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "expired");
}

#[tokio::test]
async fn a_key_makes_at_most_sixty_calls_a_minute() {
    let (alice, _) = team().await;
    grant(&alice, 1, "backend");
    for n in 0..CALLS_A_MINUTE {
        let (status, said) = call(
            &alice,
            1,
            "GET",
            &format!("{BACKEND}/directory"),
            &Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "call {n}: {said}");
    }
    let (status, said) = call(
        &alice,
        1,
        "GET",
        &format!("{BACKEND}/directory"),
        &Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{said}");
    alice.clock.advance(Duration::minutes(1));
    let (status, _) = call(
        &alice,
        1,
        "GET",
        &format!("{BACKEND}/directory"),
        &Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "a minute later");
}

#[tokio::test]
async fn a_get_with_a_body_and_a_body_over_the_limit_are_refused() {
    let (alice, _) = team().await;
    grant(&alice, 1, "backend");
    let (status, _) = call(&alice, 1, "GET", &format!("{BACKEND}/requests"), &json!({})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "a GET has no body");
    let big = json!({ "kind": "question", "title": "Big", "context": "x".repeat(300 * 1024) });
    let (status, said) = call(&alice, 1, "POST", &format!("{BACKEND}/ask"), &big).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "over 256 KiB");
    assert!(
        said["error"]
            .as_str()
            .unwrap_or("")
            .contains("a body is at most 262144 bytes"),
        "refused for its size before it is read: {said}"
    );
}

/// The node of `running` as it is after a restart: opened again on its data directory, on the same clock.
fn started_again(running: &Running) -> std::sync::Arc<agency_core::Node> {
    use agency_adapters::memory::{MemoryDelivery, MemoryRootKeys, MemoryRuntime};
    use agency_node::Overrides;
    use std::sync::Arc;
    agency_node::open(
        DataDir::new(running.data_dir()),
        Overrides {
            runtime: Some(Arc::new(MemoryRuntime::default())),
            clock: Some(Arc::new(running.clock.clone())),
            delivery: Some(Arc::new(MemoryDelivery::default())),
            root_keys: Some(Arc::new(MemoryRootKeys::default())),
            ..Overrides::default()
        },
    )
    .expect("the data directory opens")
    .node
}

/// A node that starts again forgets the signatures it took: a call signed less than `AHEAD_SECONDS` after it started is
/// refused instead, so a copy taken before a restart is no good after it. The node's log names the key by its
/// fingerprint only.
#[tokio::test]
async fn a_call_taken_before_a_restart_is_refused_after_it() {
    let (alice, _) = team().await;
    grant(&alice, 1, "backend");
    let target = format!("{BACKEND}/requests");
    let signed = sign(&alice, &key(1), "GET", &target, b"");
    let (status, _) = send(&alice, "GET", &target, b"", &signed).await;
    assert_eq!(status, StatusCode::OK);

    alice.clock.advance(Duration::seconds(1));
    let restarted = started_again(&alice);
    let auth = CallAuth {
        key: signed.key.clone(),
        date: signed.date.clone(),
        audience: signed.audience.clone(),
        signature: signed.signature.clone(),
    };
    let (acme, app) = (id("acme"), id("app"));
    let call = Call {
        method: "GET",
        target: &target,
        body: b"",
        org: &acme,
        team: &app,
        name: "backend",
        caller: None,
    };
    let refused = admit(&restarted, &auth, &call).unwrap_err();
    let reason = refused.reason.expect("a reason for the log").text;
    assert!(reason.contains(&key(1).public().fingerprint()), "{reason}");
    assert!(
        !reason.contains(&signed.key) && !reason.contains(&signed.signature),
        "{reason}"
    );

    let auth_of = |signed: Signed| CallAuth {
        key: signed.key,
        date: signed.date,
        audience: signed.audience,
        signature: signed.signature,
    };
    let early = auth_of(sign(&alice, &key(1), "GET", &target, b""));
    assert!(
        admit(&restarted, &early, &call).is_err(),
        "a call signed just after the start may be one taken before it"
    );
    alice.clock.advance(Duration::seconds(AHEAD_SECONDS));
    let fresh = auth_of(sign(&alice, &key(1), "GET", &target, b""));
    assert!(
        admit(&restarted, &fresh, &call).is_ok(),
        "a call signed long enough after the start"
    );
}

/// The call of `seed`'s key, signed `ahead` of alice's clock.
fn signed_ahead(alice: &Running, seed: u8, target: &str, ahead: Duration) -> Signed {
    let date = clock::format_millis(alice.node.now() + ahead);
    let audience = audience(alice);
    Signed {
        key: String::from(key(seed).public()),
        signature: AgentCall::new("GET", target, b"", &date, &audience).sign(&key(seed)),
        date,
        audience,
    }
}

#[tokio::test]
async fn a_call_signed_ahead_of_the_node_is_refused_past_the_bound_and_after_a_restart() {
    let (alice, _) = team().await;
    grant(&alice, 1, "backend");
    let target = format!("{BACKEND}/requests");
    let too_far = Duration::seconds(AHEAD_SECONDS) + Duration::milliseconds(1);
    let (status, _) = send(
        &alice,
        "GET",
        &target,
        b"",
        &signed_ahead(&alice, 1, &target, too_far),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "signed too far ahead");

    let ahead = signed_ahead(&alice, 1, &target, Duration::seconds(AHEAD_SECONDS));
    let (status, said) = send(&alice, "GET", &target, b"", &ahead).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    alice.clock.advance(Duration::seconds(1));
    let restarted = started_again(&alice);
    let auth = CallAuth {
        key: ahead.key.clone(),
        date: ahead.date.clone(),
        audience: ahead.audience.clone(),
        signature: ahead.signature.clone(),
    };
    let (acme, app) = (id("acme"), id("app"));
    let call = Call {
        method: "GET",
        target: &target,
        body: b"",
        org: &acme,
        team: &app,
        name: "backend",
        caller: None,
    };
    assert!(
        admit(&restarted, &auth, &call).is_err(),
        "a copy signed ahead, taken before the restart, after it"
    );
}

#[tokio::test]
async fn a_call_refused_for_the_rate_is_taken_when_sent_again_a_minute_later() {
    let (alice, _) = team().await;
    grant(&alice, 1, "backend");
    let target = format!("{BACKEND}/directory");
    for n in 0..CALLS_A_MINUTE {
        let (status, said) = call(&alice, 1, "GET", &target, &Value::Null).await;
        assert_eq!(status, StatusCode::OK, "call {n}: {said}");
    }
    let signed = sign(&alice, &key(1), "GET", &target, b"");
    let refused = answer_to(&alice, "GET", &target, b"", &signed, &[]).await;
    assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(
        refused.headers()["retry-after"],
        "60",
        "a minute after the first of the sixty"
    );
    alice.clock.advance(Duration::minutes(1));
    let (status, said) = send(&alice, "GET", &target, b"", &signed).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "sent again after the minute the answer said to wait: {said}"
    );
    let (status, _) = send(&alice, "GET", &target, b"", &signed).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "and taken once then");
}

#[tokio::test]
async fn a_key_at_its_share_of_signatures_is_refused_with_a_wait_and_another_keys_calls_go_on() {
    let (alice, _) = team().await;
    grant(&alice, 1, "backend");
    grant(&alice, 2, "frontend");
    let backend = format!("{BACKEND}/directory");
    let frontend = "/fed/v1/teams/acme/app/agents/frontend/directory";
    for minute in 0..SIGNATURES_A_KEY / CALLS_A_MINUTE {
        for n in 0..CALLS_A_MINUTE {
            let (status, said) = call(&alice, 1, "GET", &backend, &Value::Null).await;
            assert_eq!(status, StatusCode::OK, "minute {minute}, call {n}: {said}");
        }
        alice.clock.advance(Duration::minutes(1));
    }
    // 300 s after the first calls, none of the last minute's: the rate allows the call, the key's share does not.
    let signed = sign(&alice, &key(1), "GET", &backend, b"");
    let refused = answer_to(&alice, "GET", &backend, b"", &signed, &[]).await;
    assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(
        refused.headers()["retry-after"],
        "1",
        "until the first signature the key keeps is more than 300 s old"
    );
    let (status, said) = call(&alice, 2, "GET", frontend, &Value::Null).await;
    assert_eq!(status, StatusCode::OK, "another key: {said}");
    alice.clock.advance(Duration::seconds(1));
    let (status, said) = send(&alice, "GET", &backend, b"", &signed).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "sent again after the wait the answer gave: {said}"
    );
}

#[tokio::test]
async fn a_copy_is_refused_for_as_long_as_its_time_is_taken() {
    let (alice, _) = team().await;
    grant(&alice, 1, "backend");
    alice.clock.advance(Duration::minutes(10));
    let target = format!("{BACKEND}/ask");
    let words = serde_json::to_vec(&question("Which port?")).unwrap();
    let date = clock::format_millis(alice.node.now());
    let once = Signed {
        key: String::from(key(1).public()),
        signature: AgentCall::new("POST", &target, &words, &date, &audience(&alice)).sign(&key(1)),
        date,
        audience: audience(&alice),
    };
    let (status, said) = send(&alice, "POST", &target, &words, &once).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    // 300.5 seconds on, the copy is refused: the time check and the record of taken signatures share one exact bound.
    alice.clock.advance(Duration::milliseconds(300_500));
    let (status, said) = send(&alice, "POST", &target, &words, &once).await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "a copy sent 300.5 seconds after it was signed was taken again: {said}"
    );
}
