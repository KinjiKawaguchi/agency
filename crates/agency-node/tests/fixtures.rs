//! The Client API's answers as JSON files for clients' tests (`testdata/client/`). Two seeded nodes answer real
//! requests; the files must equal what they answer, so a client that decodes
//! them decodes what the node sends. `AGENCY_WRITE_FIXTURES=1` writes the files instead of comparing.
mod common;

use agency_adapters::memory::MemoryRuntimeState;
use agency_core::config::FundingConfig;
use agency_core::views::refresh;
use agency_proto::client::FundingKind;
use agency_proto::{
    AccountKey, Device, DeviceChange, DeviceOp, EnvelopeId, Kind, Payload, PublicKey, Signed,
    Timestamp,
};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use common::{
    alice_on, body, decide_as, get, id, joined, memory_runtime, post, seeded_node_known_as,
    seeded_node_reaching, sign_answer_as, Running, ENVELOPES, T0, TOKEN,
};
use reqwest::StatusCode;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const SAMPLE_USAGE: &str = include_str!("../../../testdata/tokenusage.sample.json");
const SAMPLE_PARTICIPANTS: &str = include_str!("../../../testdata/participantmetrics.sample.json");
const SAMPLE_ACTIVITY: &str = include_str!("../../../testdata/activity.sample.json");
const SAMPLE_TICKETS: &str = include_str!("../../../testdata/tickets.sample.json");
/// The nodes' URLs, the same on every run, so the answers (and the signed documents and node ids that come from
/// them) repeat. The nodes listen on ports the system hands out, so that runs at once do not take each other's.
const ALICE_URL: &str = "http://127.0.0.1:7701";
const BOB_URL: &str = "http://127.0.0.1:7702";
/// A comment with characters a client's JSON must carry unchanged.
/// The application server key and a browser's key from RFC 8291, appendix A.
const SAMPLE_VAPID_KEY: &str =
    "BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8";
const SAMPLE_BROWSER_KEY: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
const COMMENT: &str = "リリースは来週にしてください 🚀 \"quoted\" \\ /";

type Answers = Vec<(&'static str, Value)>;

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/client")
}

async fn read(running: &Running, path: &str) -> Value {
    let (status, answer) = body(get(running, path).send().await.unwrap()).await;
    assert_eq!(status, StatusCode::OK, "{path}: {answer}");
    answer
}

async fn write(running: &Running, path: &str, input: &Value) -> Value {
    write_answered(running, path, input, StatusCode::OK).await
}

async fn write_answered(
    running: &Running,
    path: &str,
    input: &Value,
    expected: StatusCode,
) -> Value {
    let request = post(running, path, input).header("x-agency-token", TOKEN);
    let (status, answer) = body(request.send().await.unwrap()).await;
    assert_eq!(status, expected, "{path}: {answer}");
    answer
}

fn waiting_person(id: &str, on: &str) -> Value {
    json!({ "id": id, "label": id, "kind": "agent", "role": "member", "state": "idle",
            "waitingOn": { "kind": "person", "person": on }, "status": format!("Waiting on {on}"), "holding": ["app#7"] })
}

/// The public key of a P-256 device whose private scalar is `byte` repeated, as an iPhone's hardware key
/// is written (`p256:` and the uncompressed point).
fn p256_public(byte: u8) -> PublicKey {
    let key = p256::ecdsa::SigningKey::from_slice(&[byte; 32]).unwrap();
    let point = key.verifying_key().to_sec1_point(false);
    PublicKey::try_from(format!("p256:{}", STANDARD.encode(point.as_bytes()))).unwrap()
}

/// A device change that adds `key` to `account`'s devices, signed by the device `signer`.
fn signed_add(account: &str, label: &str, key: &PublicKey, signer: &AccountKey) -> Value {
    let at = Timestamp::parse(T0).unwrap();
    let device = Device::new(key.device_id(), label.into(), key.clone(), at.clone());
    let change = DeviceChange {
        org: id("acme"),
        account: id(account),
        op: DeviceOp::Add {
            device: Box::new(device),
        },
        at,
    };
    let signer_id = signer.public().device_id();
    json!(Signed::sign(Kind::Device, change, signer_id, signer).unwrap())
}

/// alice's `/api/me` with two funding sources: a subscription whose usage file holds both windows, and
/// an API key, which has none. The usage file is written at a fixed time, so `readAt` repeats.
/// alice's `/api/me` as her node's owner reads it with two other home nodes configured: one behind
/// https and one on this machine.
async fn me_with_home_nodes(alice: &Running) -> Value {
    let entries = vec![
        agency_core::config::HomeNodeConfig::new("Work", "https://work.example.com"),
        agency_core::config::HomeNodeConfig::new("Lab", "http://127.0.0.1:4500"),
    ];
    alice
        .node
        .update_config(|config| config.home_nodes = entries)
        .unwrap();
    let me = read(alice, "/api/me").await;
    alice
        .node
        .update_config(|config| config.home_nodes = vec![])
        .unwrap();
    me
}

/// alice's `/api/me` as her node's owner reads it when her team delivers from one repository.
async fn me_with_repository(alice: &Running) -> Value {
    let before = alice.node.config().teams;
    alice
        .node
        .update_config(|config| {
            config.teams[0] = config.teams[0]
                .clone()
                .with_delivery(vec!["acme/app".into()]);
        })
        .unwrap();
    let me = read(alice, "/api/me").await;
    alice
        .node
        .update_config(|config| config.teams = before)
        .unwrap();
    me
}

async fn me_with_funding(alice: &Running) -> Value {
    let dir = tempfile::TempDir::new().unwrap();
    let usage_file = dir.path().join("max.json");
    let usage = r#"{"five_hour":{"utilization":41.6,"resets_at":"2026-11-24T15:00:00Z"},"seven_day":{"utilization":63.2,"resets_at":"2026-11-30T00:00:00Z"}}"#;
    std::fs::write(&usage_file, usage).unwrap();
    let written = agency_proto::clock::parse("2026-11-24T11:57:00Z").unwrap();
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&usage_file)
        .unwrap();
    file.set_modified(written.into()).unwrap();
    let source = |name: &str, label: &str, kind, usage_file| FundingConfig {
        id: id(name),
        label: label.into(),
        kind,
        usage_file,
        collector: None,
        seven_day_threshold: None,
    };
    let sources = vec![
        source("max", "Max", FundingKind::Subscription, Some(usage_file)),
        source("api", "API", FundingKind::ApiKey, None),
    ];
    alice
        .node
        .update_config(|config| config.funding = sources)
        .unwrap();
    let me = read(alice, "/api/me").await;
    alice
        .node
        .update_config(|config| config.funding = vec![])
        .unwrap();
    me
}

/// alice's `/api/me` when her node keeps titles off notifications: `hidesTitles` is there, `true`.
async fn me_hiding_titles(alice: &Running) -> Value {
    alice
        .node
        .update_config(|config| config.hide_titles = true)
        .unwrap();
    let me = read(alice, "/api/me").await;
    alice
        .node
        .update_config(|config| config.hide_titles = false)
        .unwrap();
    me
}

/// Bob's node reads alice's newest org definition. It takes only the next version of the one it has, so
/// this runs after each change of alice's, and a second after the clock moved on: a node accepts a
/// signed read once, and a manual clock repeats the time of the last one.
async fn catch_up(bob: &Running) {
    bob.clock.advance(agency_proto::clock::Duration::seconds(1));
    refresh(&bob.node).await.unwrap();
}

/// What alice's node answers to device changes signed by her laptop: the phone that asked is added
/// (`applied`, since her node holds the root key), then a P-256 device is added, and a P-256 key asks.
async fn alice_device_changes(alice: &Running, bob: &Running, laptop: &AccountKey) -> Answers {
    catch_up(bob).await;
    let phone = AccountKey::from_seed([10; 32]).public();
    let added = write(
        alice,
        "/api/devices/changes",
        &signed_add("alice", "iPhone", &phone, laptop),
    )
    .await;
    catch_up(bob).await;
    let hardware = signed_add("alice", "iPad", &p256_public(0x0b), laptop);
    write(alice, "/api/devices/changes", &hardware).await;
    catch_up(bob).await;
    bob.clock.set(T0);
    let tablet = json!({ "label": "Tablet", "publicKey": p256_public(0x0c) });
    write(alice, "/api/devices/requests", &tablet).await;
    vec![
        ("device-change-result", added),
        ("device-list-p256", read(alice, "/api/devices").await),
    ]
}

/// alice's node hosts acme/app with two requests, two people waiting (one on the owner, one on the
/// reviewer), and token usage; bob's node is a member that reads it as the reviewer.
async fn nodes() -> (Running, Running, Arc<Mutex<MemoryRuntimeState>>) {
    let (runtime, memory) = memory_runtime();
    let alice = alice_on(
        seeded_node_known_as("alice", runtime, 1, ALICE_URL).await,
        &memory,
    );
    alice
        .node
        .update_config(|config| {
            config.teams[0].people.insert("reviewer".into(), id("bob"));
        })
        .unwrap();
    {
        let mut state = memory.lock().unwrap();
        state.requests.push(("r-2".into(), "Ship it?".into()));
        state.usage = Some(serde_json::from_str(SAMPLE_USAGE).unwrap());
        let mut participants: agency_proto::participant_metrics::ParticipantMetrics =
            serde_json::from_str(SAMPLE_PARTICIPANTS).unwrap();
        participants.utc_offset_minutes = 0; // the node's time zone is UTC
        state.participants = Some(participants);
        let activity: agency_proto::activity::Activity =
            serde_json::from_str(SAMPLE_ACTIVITY).unwrap();
        state.activity = Some(activity.events);
        state.tickets = Some(Ok(serde_json::from_str(SAMPLE_TICKETS).unwrap()));
        state.people = [("backend", "owner"), ("frontend", "reviewer")]
            .map(|(id, on)| serde_json::from_value(waiting_person(id, on)).unwrap())
            .into();
    }
    let bob = seeded_node_reaching("bob", memory_runtime().0, 2, BOB_URL, &[&alice]).await;
    let bob = joined(&alice, bob).await;
    (alice, bob, memory)
}

/// What alice's node answers after an answer and a comment from her laptop, a decision sent through the
/// Client API, a device request, and a push token.
async fn alice_answers(alice: &Running, bob: &Running) -> Answers {
    let key = AccountKey::from_seed([9; 32]);
    // The comment is an answer in words, which the team takes only from a key the hardware keeps (agency#3526).
    common::hardware_device_with(alice, "Laptop", &key.public()).await;
    decide_as(alice, &key, "r-1", common::answer("a"))
        .await
        .unwrap();
    let comment = Payload {
        text: COMMENT.into(),
        choice: None,
        seen: None,
    };
    decide_as(alice, &key, "r-2", comment).await.unwrap();
    let envelope = sign_answer_as(
        alice,
        &key,
        "r-2",
        common::answer("b"),
        EnvelopeId::from_bytes([1; 16]),
    );
    let envelope_id = envelope.body.id.as_str().to_owned();
    let input = json!({ "envelope": envelope });
    let kept = write_answered(alice, ENVELOPES, &input, StatusCode::ACCEPTED).await;
    assert_eq!(kept, json!({ "outcome": "queued" }));
    agency_core::outbox::deliver_due(&alice.node).await.unwrap();
    let decided = write(alice, ENVELOPES, &input).await;
    let entry = read(alice, &format!("/api/decisions/{}", envelope_id)).await;
    let phone = AccountKey::from_seed([10; 32]).public();
    let request = json!({ "label": "iPhone", "publicKey": phone });
    let asking = post(alice, "/api/devices/requests", &request)
        .header("x-agency-token", TOKEN)
        .header("x-agency-client", "ios/0.3.0 (12)");
    let (status, requested) = body(asking.send().await.unwrap()).await;
    assert_eq!(status, StatusCode::OK, "{requested}");
    let token =
        json!({ "token": "ab12".repeat(16), "environment": "production", "label": "iPhone" });
    let registered = write(alice, "/api/push/tokens", &token).await;
    alice.notifier.0.lock().unwrap().web_key = Some(agency_proto::client::VapidKey {
        public_key: SAMPLE_VAPID_KEY.into(),
        key_id: "a1b2c3d4e5f6".into(),
    });
    let subscription = json!({
        "endpoint": "https://updates.push.services.mozilla.com/wpush/v2/gAAAAABk-example",
        "p256dh": SAMPLE_BROWSER_KEY,
        "auth": "BTBZMqHH6r4Tts7J_aSIgg",
        "label": "Firefox on a laptop",
    });
    let subscribed = write(alice, "/api/push/subscriptions", &subscription).await;
    let (status, error) = body(get(alice, "/api/orgs/other").send().await.unwrap()).await;
    assert_eq!(status, 404);
    let mut answers = vec![
        ("me", read(alice, "/api/me").await),
        ("push-vapid", read(alice, "/api/push/vapid").await),
        ("push-subscription", subscribed),
        (
            "push-subscription-list",
            read(alice, "/api/push/subscriptions").await,
        ),
        ("me-funding", me_with_funding(alice).await),
        ("me-hides-titles", me_hiding_titles(alice).await),
        ("me-home-nodes", me_with_home_nodes(alice).await),
        ("me-repository", me_with_repository(alice).await),
        ("session", read(alice, "/api/session").await),
        ("org", read(alice, "/api/orgs/acme").await),
        (
            "team-snapshot-local",
            read(alice, "/api/orgs/acme/teams/app/view").await,
        ),
        ("decision-log", read(alice, "/api/decisions").await),
        ("decision-result", decided),
        ("decision-entry", entry),
        ("device-list", read(alice, "/api/devices").await),
        ("device-request", requested),
        ("push-token", registered),
        ("push-token-list", read(alice, "/api/push/tokens").await),
        (
            "usage",
            read(alice, "/api/orgs/acme/teams/app/usage?days=7").await,
        ),
        (
            "activity",
            read(
                alice,
                "/api/orgs/acme/teams/app/activity?since=2026-11-24T11:00:00Z",
            )
            .await,
        ),
        ("tickets", read(alice, "/api/orgs/acme/tickets").await),
        ("error", error),
    ];
    answers.extend(alice_device_changes(alice, bob, &key).await);
    answers.push(("evaluation", evaluation_answer(alice).await));
    answers.push(("org-members", org_members_answer(alice).await));
    answers.push(("org-chart", read(alice, "/api/orgs/acme/chart").await));
    answers
}

/// alice's `/api/orgs/acme/members` once the org has a hosted member with a sign-in, an open seat, an external
/// party and a change that waits for the root key, besides the members and the devices the other answers made.
async fn org_members_answer(alice: &Running) -> Value {
    use agency_core::pending_root::{PendingRootChange, RootChange};
    use agency_proto::org::Person;
    use agency_proto::seat::{External, Seat};
    let laptop = AccountKey::from_seed([0x81; 32]);
    let device = Device::new(
        laptop.public().device_id(),
        "Laptop".into(),
        laptop.public(),
        Timestamp::parse(T0).unwrap(),
    );
    agency_core::orgs::amend(&alice.node, &id("acme"), |definition| {
        definition
            .people
            .push(Person::hosted(id("carol"), "Carol", vec![device]));
        definition.seats.push(
            Seat::new(id("dan"), "Dan (finance)")
                .with_ask_about(vec!["invoices".into()])
                .with_relays(vec![id("bob")]),
        );
        definition.externals.push(External {
            id: id("erin"),
            label: "Erin (outside counsel)".into(),
            ask_about: vec!["contracts".into()],
            relays: vec![id("alice")],
            added_by: None,
        });
        Ok(())
    })
    .unwrap();
    agency_core::guests::keep(
        &alice.node,
        &agency_core::guests::Guest::new("carol@example.com", id("acme"), id("carol")),
    )
    .unwrap();
    let removal = DeviceChange {
        org: id("acme"),
        account: id("carol"),
        op: DeviceOp::Remove {
            device: laptop.public().device_id(),
        },
        at: Timestamp::parse(T0).unwrap(),
    };
    let signed = Signed::sign(Kind::Device, removal, laptop.public().device_id(), &laptop).unwrap();
    let held = PendingRootChange {
        id: "held-device-removal".into(),
        org: id("acme"),
        received_at: T0.into(),
        order: 0,
        change: RootChange::Device {
            change: Box::new(signed),
        },
        signed_version: None,
        signing: None,
        approvals: vec![],
    };
    alice.node.store().put_pending_root(&held).unwrap();
    read(alice, "/api/orgs/acme/members").await
}

/// alice's `/api/orgs/acme/evaluation` for a team that reads two repositories: three pull requests
/// (a feature that closes an issue, a fix, and a revert) merged on the last two days of a week, and a
/// default branch that was red for an hour. The node's time is 2026-11-24T12:00Z and its time zone UTC.
async fn evaluation_answer(alice: &Running) -> Value {
    use agency_core::delivery::{DeliveryFacts, MainRun, MergedPullRequest, Verdict};
    let at = |raw: &str| agency_proto::clock::parse(raw).unwrap();
    let pull_request =
        |number: u64, title: &str, opened: &str, merged: &str, started: Option<&str>| {
            MergedPullRequest {
                repo: "acme/app".into(),
                number,
                title: title.into(),
                body: String::new(),
                opened_at: at(opened),
                merged_at: at(merged),
                first_commit_at: Some(at(opened)),
                has_issue: started.is_some(),
                issue_started_at: started.map(at),
                closes_incident: false,
                work_type: None,
                board: vec![],
            }
        };
    let run = |commit: &str, finished: &str, verdict| MainRun {
        repo: "acme/app".into(),
        commit: commit.into(),
        finished_at: at(finished),
        verdict,
    };
    let facts = DeliveryFacts {
        pull_requests: vec![
            pull_request(
                101,
                "feat(web): add a screen",
                "2026-11-23T08:00:00Z",
                "2026-11-23T10:00:00Z",
                Some("2026-11-23T06:00:00Z"),
            ),
            pull_request(
                102,
                "fix(core): refuse it",
                "2026-11-24T08:30:00Z",
                "2026-11-24T09:00:00Z",
                None,
            ),
            pull_request(
                103,
                "Revert \"fix(core): refuse it\"",
                "2026-11-24T10:00:00Z",
                "2026-11-24T10:10:00Z",
                None,
            ),
        ],
        runs: vec![
            run("a1", "2026-11-23T15:00:00Z", Verdict::Failed),
            run("a2", "2026-11-23T16:00:00Z", Verdict::Passed),
        ],
        age: None,
    };
    alice.delivery.0.lock().unwrap().facts = Some(Ok(facts));
    alice
        .node
        .update_config(|config| {
            let at = config
                .teams
                .iter()
                .position(|team| team.team == id("app"))
                .unwrap();
            let team = config.teams.remove(at);
            config
                .teams
                .insert(at, team.with_delivery(vec!["acme/app".into()]));
        })
        .unwrap();
    read(alice, "/api/orgs/acme/evaluation?days=7").await
}

/// What bob's node answers: its replica of acme/app, and a decision queued while alice's node is down.
async fn bob_answers(alice: &mut Running, bob: &Running) -> Answers {
    refresh(&bob.node).await.unwrap();
    let replica = read(bob, "/api/orgs/acme/teams/app/view").await;
    let me = read(bob, "/api/me").await;
    let key = AccountKey::from_seed([11; 32]);
    let added = agency_core::devices::add_device(&bob.node, "Laptop", &key.public(), None)
        .await
        .unwrap();
    assert_eq!(added.len(), 1, "{added:?}");
    alice.stop().await;
    let input = json!({ "envelope": sign_answer_as(bob, &key, "r-1", common::answer("b"), EnvelopeId::from_bytes([2; 16])) });
    let kept = write_answered(bob, ENVELOPES, &input, StatusCode::ACCEPTED).await;
    assert_eq!(kept, json!({ "outcome": "queued" }));
    agency_core::outbox::deliver_due(&bob.node).await.unwrap();
    let queued = write_answered(bob, ENVELOPES, &input, StatusCode::ACCEPTED).await;
    assert_eq!(queued["outcome"], "queued", "{queued}");
    // Two passes that get no answer, later than every answer: the log then says which part of the way is silent.
    for _ in 0..2 {
        bob.clock
            .advance(agency_proto::clock::Duration::seconds(60));
        refresh(&bob.node).await.unwrap();
    }
    let phone = AccountKey::from_seed([13; 32]).public();
    let change = signed_add("bob", "iPhone", &phone, &key);
    let change_queued = write(bob, "/api/devices/changes", &change).await;
    assert_eq!(change_queued["outcome"], "queued", "{change_queued}");
    vec![
        ("device-change-result-queued", change_queued),
        ("team-snapshot-replica", replica),
        ("me-member", me),
        ("decision-result-kept", kept),
        ("decision-result-queued", queued),
        ("decision-log-member", read(bob, "/api/decisions").await),
    ]
}

/// What the nodes answer, by fixture name.
async fn answered() -> Answers {
    let (mut alice, bob, _memory) = nodes().await;
    let mut answers = alice_answers(&alice, &bob).await;
    answers.extend(bob_answers(&mut alice, &bob).await);
    // Last, since it moves the org to units, which the other nodes do not take yet: what a client that reads only
    // departments and teams is served of it, and the chart it gives.
    alice.start().await; // bob's answers stopped it, to see what a node that is down gives
    let team = alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
        .teams()
        .next()
        .unwrap();
    // An account that only hosts teams: put_org_in_units marks a member whose id ends in `-node` as one.
    let host = AccountKey::from_seed([0x21; 32]).public();
    agency_core::orgs::amend(&alice.node, &id("acme"), |body| {
        let host = agency_proto::Person::new(id("host-node"), "Host", id("host-node"), host);
        body.people.push(host);
        Ok(())
    })
    .unwrap();
    common::put_org_in_units(
        &alice,
        json!([
            { "id": "product", "label": "Product", "head": "alice" },
            { "id": "app", "label": team.label, "parent": "product", "head": "app-lead",
              "team": { "node": team.node } },
            { "id": "studio", "label": "Studio", "parent": "product" },
        ]),
        json!([{ "id": "app-lead", "label": "App lead", "unit": "app" }]),
        &[("alice", "product"), ("bob", "app")],
        "studio",
    );
    answers.push(("org-in-units", read(&alice, "/api/orgs/acme").await));
    answers.push((
        "org-members-in-units",
        read(&alice, "/api/orgs/acme/members").await,
    ));
    answers.push((
        "org-chart-in-units",
        read(&alice, "/api/orgs/acme/chart").await,
    ));
    answers
}

#[tokio::test]
async fn the_client_fixtures_are_what_the_node_answers() {
    let answers = answered().await;
    let dir = fixture_dir();
    let is_writing = std::env::var("AGENCY_WRITE_FIXTURES").is_ok_and(|value| value == "1");
    if is_writing {
        std::fs::create_dir_all(&dir).unwrap();
    }
    let mut stale = vec![];
    for (name, answer) in &answers {
        let path = dir.join(format!("{name}.json"));
        let text = serde_json::to_string_pretty(answer).unwrap() + "\n";
        if is_writing {
            std::fs::write(&path, &text).unwrap();
        } else if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
            stale.push(*name);
        }
    }
    assert!(
        stale.is_empty(),
        "testdata/client is out of date for {stale:?}; run AGENCY_WRITE_FIXTURES=1 cargo test -p agency-node --test fixtures and commit the files"
    );
}

/// Each run's nodes listen on ports of their own, so runs at once (CI's, next to each other on one machine) both
/// pass, and they answer the same.
#[tokio::test]
async fn two_runs_at_once_answer_the_same() {
    let (one, two) = tokio::join!(answered(), answered());
    assert_eq!(one.len(), two.len());
    for ((name, first), (_, second)) in one.iter().zip(&two) {
        assert_eq!(first, second, "{name}");
    }
}
