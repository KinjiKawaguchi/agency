//! A client's decision is kept and answered at once (202 `queued`) and applied to the team's runtime in the
//! background, with retries; sending it again is safe; where it ended is in the decision log.
mod common;
#[path = "decision_queue/order.rs"]
mod order;

use agency_adapters::memory::MemoryRuntimeState;
use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::orgs;
use agency_core::outbox::{deliver_due, Parcel, ParcelBody};
use agency_core::ports::{PartialRuntime, TeamRuntime};
use agency_core::ErrorKind;
use agency_proto::clock::Duration;
use agency_proto::org::TeamPlace;
use agency_proto::runtime::RuntimeError;
use agency_proto::RuntimeDecision;
use agency_proto::{AccountKey, Envelope, EnvelopeId, Kind, Payload, Signed};
use async_trait::async_trait;
use common::{alice_on, body, get, id, memory_runtime, node, post, Running, ENVELOPES, TOKEN};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// A runtime that counts the decisions it is asked to apply and fails them as the test says.
struct Scripted {
    inner: Arc<dyn TeamRuntime>,
    decides: AtomicUsize,
    next: Mutex<VecDeque<RuntimeError>>,
    always: Mutex<Option<RuntimeError>>,
    hangs: Mutex<bool>,
    /// A team whose every decision fails as unavailable.
    down: Mutex<Option<agency_proto::Id>>,
    /// The file of applied ids to read at the moment a decision is handed over, and what it held each time.
    watch: Mutex<Option<std::path::PathBuf>>,
    seen: Mutex<Vec<String>>,
}

fn failure(status: u16, message: &str) -> RuntimeError {
    RuntimeError {
        status,
        message: message.into(),
    }
}

#[async_trait]
impl PartialRuntime for Scripted {
    async fn view(&self, team: &HostedTeam) -> Result<agency_proto::TeamView, RuntimeError> {
        self.inner.view(team).await
    }

    async fn talk_setup(
        &self,
        team: &HostedTeam,
    ) -> Result<agency_core::talk_check::TalkSetup, RuntimeError> {
        self.inner.talk_setup(team).await
    }

    async fn decide(
        &self,
        team: &HostedTeam,
        decision: RuntimeDecision,
    ) -> Result<(), RuntimeError> {
        self.decides.fetch_add(1, Ordering::SeqCst);
        if let Some(path) = self.watch.lock().unwrap().clone() {
            let held = std::fs::read_to_string(path).unwrap_or_default();
            self.seen.lock().unwrap().push(held);
        }
        if *self.hangs.lock().unwrap() {
            std::future::pending::<()>().await;
        }
        if let Some(error) = self.next.lock().unwrap().pop_front() {
            return Err(error);
        }
        if let Some(error) = self.always.lock().unwrap().clone() {
            return Err(error);
        }
        if self.down.lock().unwrap().as_ref() == Some(&team.team) {
            return Err(failure(503, "this team's runtime is down"));
        }
        self.inner.decide(team, decision).await
    }

    async fn token_usage(
        &self,
        team: &HostedTeam,
        days: u32,
    ) -> Result<agency_proto::TokenUsage, RuntimeError> {
        self.inner.token_usage(team, days).await
    }

    async fn activity(
        &self,
        team: &HostedTeam,
        since: &agency_proto::Timestamp,
        limit: u32,
    ) -> Result<agency_proto::activity::Activity, RuntimeError> {
        self.inner.activity(team, since, limit).await
    }
}

impl Scripted {
    fn decides(&self) -> usize {
        self.decides.load(Ordering::SeqCst)
    }
}

/// alice's node with her device, whose team runtime is `Scripted` over the in-memory one.
async fn with_runtime() -> (
    Running,
    Arc<Scripted>,
    Arc<Mutex<MemoryRuntimeState>>,
    AccountKey,
) {
    let (inner, memory) = memory_runtime();
    let runtime = Arc::new(Scripted {
        inner,
        decides: AtomicUsize::new(0),
        next: Mutex::new(VecDeque::new()),
        always: Mutex::new(None),
        hangs: Mutex::new(false),
        down: Mutex::new(None),
        watch: Mutex::new(None),
        seen: Mutex::new(vec![]),
    });
    let alice = alice_on(node("alice", runtime.clone()).await, &memory);
    let key = common::hardware_device(&alice).await;
    (alice, runtime, memory, key)
}

/// An answer to `target` with a fixed envelope id, signed by `key`.
fn answer_with_id(
    alice: &Running,
    key: &AccountKey,
    id_byte: u8,
    target: &str,
    text: &str,
) -> Value {
    answer_in(alice, key, "app", id_byte, target, text)
}

/// An answer to `target` in `team`, with a fixed envelope id, signed by `key`.
fn answer_in(
    alice: &Running,
    key: &AccountKey,
    team: &str,
    id_byte: u8,
    target: &str,
    text: &str,
) -> Value {
    let envelope = Envelope {
        id: EnvelopeId::from_bytes([id_byte; 16]),
        kind: agency_proto::EnvelopeKind::Answer,
        org: id("acme"),
        team: id(team),
        target: target.into(),
        payload: Payload {
            text: text.into(),
            choice: None,
            seen: None,
        },
        account: alice.node.account(),
        at: alice.node.now_text(),
    };
    let signed = Signed::sign(Kind::Envelope, envelope, key.public().device_id(), key).unwrap();
    json!({ "envelope": signed })
}

/// A decision of `kind` on `target`, with a fixed envelope id, signed by `key`.
fn decision_with_id(
    alice: &Running,
    key: &AccountKey,
    kind: agency_proto::EnvelopeKind,
    id_byte: u8,
    target: &str,
) -> Value {
    let mut input = answer_with_id(alice, key, id_byte, target, "go");
    let mut envelope: Envelope = serde_json::from_value(input["envelope"]["body"].clone()).unwrap();
    envelope.kind = kind;
    let signed = Signed::sign(Kind::Envelope, envelope, key.public().device_id(), key).unwrap();
    input["envelope"] = serde_json::to_value(signed).unwrap();
    input
}

async fn send(alice: &Running, input: &Value) -> (u16, Value) {
    send_to(alice, ENVELOPES, input).await
}

async fn send_to(alice: &Running, path: &str, input: &Value) -> (u16, Value) {
    let (status, answer) = body(
        post(alice, path, input)
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await;
    (status.as_u16(), answer)
}

async fn entry(alice: &Running, id: u8) -> (u16, Value) {
    let id = EnvelopeId::from_bytes([id; 16]);
    let (status, answer) = body(
        get(alice, &format!("/api/decisions/{}", id.as_str()))
            .send()
            .await
            .unwrap(),
    )
    .await;
    (status.as_u16(), answer)
}

async fn state(alice: &Running, id: u8) -> Value {
    entry(alice, id).await.1["state"].clone()
}

async fn log_len(alice: &Running) -> usize {
    let (_, log) = body(get(alice, "/api/decisions").send().await.unwrap()).await;
    log["entries"].as_array().unwrap().len()
}

#[tokio::test]
async fn answers_queued_at_once_and_never_waits_for_the_runtime() {
    let (alice, runtime, memory, key) = with_runtime().await;
    *runtime.hangs.lock().unwrap() = true;
    let input = answer_with_id(&alice, &key, 0x41, "r-1", "go");
    let sent = tokio::time::timeout(std::time::Duration::from_secs(5), send(&alice, &input))
        .await
        .expect("the node answers while the runtime does not");
    assert_eq!(sent, (202, json!({ "outcome": "queued" })));
    assert_eq!(runtime.decides(), 0, "the runtime was not asked yet");
    assert_eq!(state(&alice, 0x41).await["kind"], "queued");
    assert_eq!(alice.node.store().pending_parcels().unwrap().len(), 1);
    assert!(memory.lock().unwrap().applied.is_empty());

    *runtime.hangs.lock().unwrap() = false;
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(runtime.decides(), 1);
    assert_eq!(state(&alice, 0x41).await, json!({ "kind": "applied" }));
    assert_eq!(memory.lock().unwrap().applied.len(), 1);
    assert!(alice.node.store().pending_parcels().unwrap().is_empty());
}

#[tokio::test]
async fn tries_again_after_the_runtime_times_out() {
    let (alice, runtime, memory, key) = with_runtime().await;
    runtime.next.lock().unwrap().push_back(failure(
        503,
        "the team runtime did not answer within 20 seconds",
    ));
    let input = answer_with_id(&alice, &key, 0x42, "r-1", "go");
    assert_eq!(send(&alice, &input).await.0, 202);

    deliver_due(&alice.node).await.unwrap();
    let queued = state(&alice, 0x42).await;
    assert_eq!(queued["kind"], "queued");
    assert_eq!(queued["attempts"], 1);
    assert!(queued["lastError"].as_str().unwrap().contains("20 seconds"));
    assert_eq!(runtime.decides(), 1);

    alice.clock.advance(Duration::seconds(1));
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(runtime.decides(), 1, "not before its time");

    alice.clock.advance(Duration::seconds(1));
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(runtime.decides(), 2);
    assert_eq!(state(&alice, 0x42).await, json!({ "kind": "applied" }));
    assert_eq!(memory.lock().unwrap().applied.len(), 1);
}

#[tokio::test]
async fn gives_up_on_a_runtime_that_never_answers_and_says_why() {
    let (alice, runtime, memory, key) = with_runtime().await;
    *runtime.always.lock().unwrap() = Some(failure(503, "the runtime is down"));
    assert_eq!(
        send(&alice, &answer_with_id(&alice, &key, 0x43, "r-1", "go"))
            .await
            .0,
        202
    );
    for _ in 0..7 {
        deliver_due(&alice.node).await.unwrap();
        alice.clock.advance(Duration::seconds(130));
    }
    assert_eq!(runtime.decides(), 7);
    let refused = state(&alice, 0x43).await;
    assert_eq!(refused["kind"], "refused");
    let message = refused["message"].as_str().unwrap();
    assert!(
        message.contains("7 tries") && message.contains("the runtime is down"),
        "{message}"
    );
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(runtime.decides(), 7, "it is not tried again");
    assert!(memory.lock().unwrap().applied.is_empty());
}

#[tokio::test]
async fn a_resend_is_kept_once_and_never_changes_when_it_was_decided() {
    let (alice, runtime, memory, key) = with_runtime().await;
    let input = answer_with_id(&alice, &key, 0x44, "r-1", "go");
    assert_eq!(send(&alice, &input).await.0, 202);
    let decided_at = entry(&alice, 0x44).await.1["decidedAt"].clone();

    alice.clock.advance(Duration::seconds(60));
    assert_eq!(
        send(&alice, &input).await,
        (202, json!({ "outcome": "queued" })),
        "still waiting"
    );
    assert_eq!(alice.node.store().pending_parcels().unwrap().len(), 1);
    assert_eq!(log_len(&alice).await, 1);

    deliver_due(&alice.node).await.unwrap();
    assert_eq!(
        send(&alice, &input).await,
        (200, json!({ "outcome": "applied" })),
        "taken now"
    );
    assert_eq!(runtime.decides(), 1, "the runtime is asked once");
    assert_eq!(memory.lock().unwrap().applied.len(), 1);
    assert_eq!(log_len(&alice).await, 1);
    assert_eq!(entry(&alice, 0x44).await.1["decidedAt"], decided_at);
    assert!(alice.node.store().pending_parcels().unwrap().is_empty());
}

#[tokio::test]
async fn another_decision_under_the_same_id_is_a_conflict_and_changes_nothing() {
    let (alice, runtime, _, key) = with_runtime().await;
    assert_eq!(
        send(&alice, &answer_with_id(&alice, &key, 0x45, "r-1", "go"))
            .await
            .0,
        202
    );
    let other = answer_with_id(&alice, &key, 0x45, "r-1", "stop");
    assert_eq!(send(&alice, &other).await.0, 409, "while it waits");
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(send(&alice, &other).await.0, 409, "after it was applied");
    assert_eq!(runtime.decides(), 1);
    assert_eq!(log_len(&alice).await, 1);
}

#[tokio::test]
async fn a_refusal_is_in_the_log_and_a_resend_of_it_is_409() {
    let (alice, runtime, memory, key) = with_runtime().await;
    let unknown = answer_with_id(&alice, &key, 0x46, "r-404", "go");
    assert_eq!(send(&alice, &unknown).await.0, 202, "checked when applied");
    deliver_due(&alice.node).await.unwrap();
    let refused = state(&alice, 0x46).await;
    assert_eq!(refused["kind"], "refused");
    assert!(!refused["message"].as_str().unwrap().is_empty());
    assert_eq!(send(&alice, &unknown).await.0, 409);

    runtime
        .next
        .lock()
        .unwrap()
        .push_back(failure(400, "the request is not waiting"));
    let bad = answer_with_id(&alice, &key, 0x47, "r-1", "go");
    assert_eq!(send(&alice, &bad).await.0, 202);
    deliver_due(&alice.node).await.unwrap();
    let refused = state(&alice, 0x47).await;
    assert_eq!(refused["kind"], "refused");
    assert!(refused["message"]
        .as_str()
        .unwrap()
        .contains("the request is not waiting"));
    assert_eq!(send(&alice, &bad).await.0, 409);

    alice.clock.advance(Duration::seconds(300));
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(runtime.decides(), 1, "a refusal is not tried again");
    assert!(memory.lock().unwrap().applied.is_empty());
    assert_eq!(log_len(&alice).await, 2);
}

/// A parcel in the outbox whose log record was never written, as after a crash between the two writes.
fn parcel_without_log_record(alice: &Running, input: &Value, to: &str) -> Parcel {
    let signed: Signed<Envelope> = serde_json::from_value(input["envelope"].clone()).unwrap();
    Parcel::new(
        to.into(),
        ParcelBody::Envelope(Box::new(signed)),
        &alice.node.now_text(),
    )
}

#[tokio::test]
async fn a_parcel_kept_without_its_log_record_still_decides_what_is_a_resend() {
    let (alice, _, _, key) = with_runtime().await;
    send(&alice, &answer_with_id(&alice, &key, 0x4a, "r-1", "go")).await;
    let to = alice.node.store().pending_parcels().unwrap()[0].to.clone();

    let kept = answer_with_id(&alice, &key, 0x4b, "r-1", "go");
    alice
        .node
        .store()
        .put_parcel(&parcel_without_log_record(&alice, &kept, &to))
        .unwrap();
    assert_eq!(entry(&alice, 0x4b).await.0, 404);
    let other = answer_with_id(&alice, &key, 0x4b, "r-1", "stop");
    assert_eq!(send(&alice, &other).await.0, 409, "not the kept one");
    assert_eq!(entry(&alice, 0x4b).await.0, 404, "and nothing was logged");
    assert_eq!(
        send(&alice, &kept).await,
        (202, json!({ "outcome": "queued" }))
    );
    assert_eq!(state(&alice, 0x4b).await["kind"], "queued", "now logged");
    assert_eq!(alice.node.store().pending_parcels().unwrap().len(), 2);
}

#[tokio::test]
async fn a_refused_parcel_without_its_log_record_still_decides_what_is_a_resend() {
    let (alice, _, _, key) = with_runtime().await;
    send(&alice, &answer_with_id(&alice, &key, 0x4c, "r-1", "go")).await;
    let to = alice.node.store().pending_parcels().unwrap()[0].to.clone();

    let refused = answer_with_id(&alice, &key, 0x4d, "r-1", "go");
    let mut parcel = parcel_without_log_record(&alice, &refused, &to);
    parcel.last_error = Some("the request is not waiting".into());
    alice.node.store().refuse_parcel(&parcel).unwrap();
    let other = answer_with_id(&alice, &key, 0x4d, "r-1", "stop");
    let (status, answer) = send(&alice, &other).await;
    assert_eq!(status, 409);
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("different decision"),
        "not the refused one: {answer}"
    );
    let (status, answer) = send(&alice, &refused).await;
    assert_eq!(status, 409);
    assert!(
        answer["error"].as_str().unwrap().contains("not waiting"),
        "the refused one, with its reason: {answer}"
    );
    assert_eq!(alice.node.store().pending_parcels().unwrap().len(), 1);
}

#[tokio::test]
async fn reads_one_decision_by_its_id() {
    let (alice, _, _, key) = with_runtime().await;
    assert_eq!(entry(&alice, 0x48).await.0, 404, "never kept");
    send(&alice, &answer_with_id(&alice, &key, 0x48, "r-1", "go")).await;
    let (status, found) = entry(&alice, 0x48).await;
    assert_eq!(status, 200);
    assert_eq!(
        (found["target"].as_str(), found["state"]["kind"].as_str()),
        (Some("r-1"), Some("queued"))
    );
}

#[tokio::test]
async fn a_kept_decision_says_which_device_signed_it_before_and_after_it_is_applied() {
    let (alice, _, _, key) = with_runtime().await;
    let device = json!(key.public().device_id().as_str());
    send(&alice, &answer_with_id(&alice, &key, 0x49, "r-1", "go")).await;
    assert_eq!(entry(&alice, 0x49).await.1["signer"], device, "queued");

    deliver_due(&alice.node).await.unwrap();

    assert_eq!(state(&alice, 0x49).await, json!({ "kind": "applied" }));
    assert_eq!(entry(&alice, 0x49).await.1["signer"], device, "applied");
}

#[tokio::test]
async fn says_503_and_when_to_retry_when_it_cannot_keep_the_decision() {
    let (alice, runtime, _, key) = with_runtime().await;
    let outbox = alice.data_dir().join("outbox");
    let _ = std::fs::remove_dir_all(&outbox);
    std::fs::write(&outbox, "not a directory").unwrap();
    let input = answer_with_id(&alice, &key, 0x49, "r-1", "go");
    let response = post(&alice, ENVELOPES, &input)
        .header("x-agency-token", TOKEN)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 503);
    assert_eq!(response.headers()["retry-after"], "5");
    // The decision log is not asked here: it reads the outbox, which is what cannot be read.
    assert!(
        alice.node.store().recent_decisions(10).unwrap().is_empty(),
        "a decision not kept is not logged"
    );
    assert_eq!(runtime.decides(), 0);
}

/// The decision log with `broken` as its bytes, and the bytes it had before.
fn break_the_log(alice: &Running) -> (std::path::PathBuf, String, &'static str) {
    let path = alice.data_dir().join("decisions.json");
    let good = std::fs::read_to_string(&path).unwrap();
    let broken = "{ not a log of decisions";
    std::fs::write(&path, broken).unwrap();
    (path, good, broken)
}

#[tokio::test]
async fn a_decision_log_that_cannot_be_read_is_never_written_over() {
    let (alice, runtime, _, key) = with_runtime().await;
    assert_eq!(
        send(&alice, &answer_with_id(&alice, &key, 0x49, "r-1", "go"))
            .await
            .0,
        202
    );
    let (path, good, broken) = break_the_log(&alice);
    let parcels = agency_core::outbox::pending(&alice.node).unwrap().len();

    let (status, _) = send(&alice, &answer_with_id(&alice, &key, 0x4a, "r-1", "again")).await;

    assert_eq!(status, 503, "the decision is not kept: send it again");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        broken,
        "the file is as it was"
    );
    assert_eq!(
        agency_core::outbox::pending(&alice.node).unwrap().len(),
        parcels,
        "nothing was queued for a decision that is not logged"
    );
    assert_eq!(runtime.decides(), 0);

    std::fs::write(&path, &good).unwrap();
    assert_eq!(
        send(&alice, &answer_with_id(&alice, &key, 0x4a, "r-1", "again"))
            .await
            .0,
        202
    );
    assert_eq!(
        alice.node.store().recent_decisions(10).unwrap().len(),
        2,
        "both are in the log"
    );
}

#[tokio::test]
async fn the_store_neither_appends_to_nor_replaces_in_a_log_it_cannot_read() {
    let (alice, _, _, key) = with_runtime().await;
    send(&alice, &answer_with_id(&alice, &key, 0x49, "r-1", "go")).await;
    let record = alice.node.store().recent_decisions(1).unwrap().remove(0);
    let (path, _, broken) = break_the_log(&alice);

    assert!(alice.node.store().append_decision(&record).is_err());
    assert!(alice.node.store().replace_decision(&record).is_err());
    assert!(
        alice.node.store().recent_decisions(10).is_err(),
        "not an empty log"
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        broken,
        "the file is as it was"
    );
    let error = alice
        .node
        .store()
        .recent_decisions(1)
        .unwrap_err()
        .to_string();
    assert!(error.contains("decisions.json"), "{error}");
    assert!(
        !error.contains(broken),
        "never what the file holds: {error}"
    );
}

#[tokio::test]
async fn status_says_which_file_cannot_be_read_and_what_to_do_with_it() {
    let (alice, _, _, key) = with_runtime().await;
    send(&alice, &answer_with_id(&alice, &key, 0x49, "r-1", "go")).await;
    assert!(agency_node::store_files::unreadable_lines(&alice.node).is_empty());
    let (path, _, broken) = break_the_log(&alice);

    let lines = agency_node::store_files::unreadable_lines(&alice.node);

    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("decision log") && lines[0].contains("decisions.json"),
        "{lines:?}"
    );
    assert!(
        lines[0].contains("move that file out of the data directory"),
        "{lines:?}"
    );
    assert!(!lines[0].contains(broken), "{lines:?}");
    assert!(!lines[0].contains(path.to_str().unwrap()), "{lines:?}");
}

#[tokio::test]
async fn status_names_each_record_a_decision_or_a_message_is_kept_through_that_cannot_be_read() {
    let (alice, _, _, _) = with_runtime().await;
    for (file, what) in [
        ("applied.json", "record of applied decisions"),
        ("messages-taken.json", "record of taken messages"),
        ("prioritized.json", "record of priorities"),
        ("task-changes.json", "record of task changes"),
    ] {
        std::fs::write(alice.data_dir().join(file), "{ not a record").unwrap();
        let lines = agency_node::store_files::unreadable_lines(&alice.node);
        assert_eq!(lines.len(), 1, "{file}: {lines:?}");
        assert!(
            lines[0].contains(what) && lines[0].contains(file),
            "{lines:?}"
        );
        std::fs::remove_file(alice.data_dir().join(file)).unwrap();
    }
    assert!(agency_node::store_files::unreadable_lines(&alice.node).is_empty());
}

/// The envelope of a client's input, taken by the team's node as a federation copy would be.
async fn accept_copy(
    alice: &Running,
    input: &Value,
) -> agency_core::Result<agency_core::decisions::Accepted> {
    let signed = serde_json::from_value(input["envelope"].clone()).unwrap();
    agency_core::decisions::accept_envelope(&alice.node, &id("acme"), &id("app"), signed).await
}

#[tokio::test]
async fn a_record_of_applied_decisions_that_cannot_be_read_applies_no_copy_and_is_not_written_over()
{
    let (alice, runtime, _, key) = with_runtime().await;
    let first = answer_with_id(&alice, &key, 0x49, "r-1", "go");
    assert_eq!(send(&alice, &first).await.0, 202);
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(runtime.decides(), 1);
    let path = alice.data_dir().join("applied.json");
    let good = std::fs::read_to_string(&path).unwrap();
    let broken = "{ not a record of ids";
    std::fs::write(&path, broken).unwrap();
    let copy = accept_copy(&alice, &first).await.unwrap_err();
    let other = accept_copy(&alice, &answer_with_id(&alice, &key, 0x4a, "r-1", "again"))
        .await
        .unwrap_err();

    assert_eq!(
        (copy.kind, other.kind),
        (ErrorKind::Unavailable, ErrorKind::Unavailable)
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        broken,
        "the file is as it was"
    );
    assert_eq!(runtime.decides(), 1, "the runtime was not asked again");
    std::fs::write(&path, good).unwrap();
    let again = accept_copy(&alice, &first).await.unwrap();
    assert!(matches!(again, agency_core::decisions::Accepted::Duplicate));
}

#[tokio::test]
async fn a_team_runtime_that_is_down_holds_back_no_other_team_on_the_node() {
    let (alice, runtime, memory, key) = with_runtime().await;
    orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id("web"), "web", alice.url()),
    )
    .unwrap();
    alice
        .node
        .update_config(|config| {
            let command = RuntimeCommand::of(vec!["/nonexistent".into()]);
            config
                .teams
                .push(HostedTeam::new(id("acme"), id("web"), id("alice"), command))
        })
        .unwrap();
    *runtime.down.lock().unwrap() = Some(id("app"));
    let first = answer_in(&alice, &key, "app", 0x51, "r-1", "go");
    let second = answer_in(&alice, &key, "web", 0x52, "r-1", "go");
    assert_eq!(send(&alice, &first).await.0, 202);
    let sent = send_to(&alice, "/api/orgs/acme/teams/web/envelopes", &second).await;
    assert_eq!(sent.0, 202, "{sent:?}");

    deliver_due(&alice.node).await.unwrap();
    assert_eq!(state(&alice, 0x51).await["kind"], "queued");
    assert_eq!(
        state(&alice, 0x52).await,
        json!({ "kind": "applied" }),
        "web's decision went in the same pass"
    );
    assert_eq!(memory.lock().unwrap().applied.len(), 1);
}

/// The second decision on a request the first one answered is refused by the team's node, which keeps no record of decided requests: the
/// request no longer waits for its decider once the runtime has taken the first answer, and `check_addressee` finds nothing waiting. The
/// runtime itself would take a second answer, so this check is the only guard (a client may decide again after an unexpected result).
async fn second_decision_is_refused(kind: agency_proto::EnvelopeKind, target: &str) {
    let (alice, runtime, memory, key) = with_runtime().await;
    {
        let mut state = memory.lock().unwrap();
        state.moves_turn_on_decide = true;
        state.pending.push(("app#7".into(), "Merge it?".into()));
    }
    let first = decision_with_id(&alice, &key, kind, 0x51, target);
    assert_eq!(send(&alice, &first).await.0, 202);
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(state(&alice, 0x51).await, json!({ "kind": "applied" }));
    assert_eq!(runtime.decides(), 1);

    // Another envelope: its own id, the same request.
    let second = decision_with_id(&alice, &key, kind, 0x52, target);
    assert_eq!(send(&alice, &second).await.0, 202, "checked when applied");
    deliver_due(&alice.node).await.unwrap();
    let refused = state(&alice, 0x52).await;
    assert_eq!(refused["kind"], "refused", "{refused}");
    assert!(
        refused["message"]
            .as_str()
            .unwrap()
            .contains(&format!("no request {target} waits")),
        "{refused}"
    );
    assert_eq!(runtime.decides(), 1, "the runtime was not asked again");
    assert_eq!(memory.lock().unwrap().applied.len(), 1);
    assert_eq!(log_len(&alice).await, 2);

    // The same envelope again is a resend of the first: still applied, not refused.
    assert_eq!(
        send(&alice, &first).await,
        (200, json!({ "outcome": "applied" }))
    );
    assert_eq!(runtime.decides(), 1);
    assert_eq!(log_len(&alice).await, 2);
}

#[tokio::test]
async fn a_second_answer_to_an_answered_request_is_refused_and_asked_once() {
    second_decision_is_refused(agency_proto::EnvelopeKind::Answer, "r-1").await;
}

#[tokio::test]
async fn a_second_judgement_of_a_judged_item_is_refused_and_asked_once() {
    second_decision_is_refused(agency_proto::EnvelopeKind::Judge, "app#7").await;
}

/// The id of an envelope as `accept_copy` takes it.
fn id_of(input: &Value) -> String {
    input["envelope"]["body"]["id"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn the_id_is_recorded_before_the_runtime_is_handed_the_decision() {
    let (alice, runtime, _, key) = with_runtime().await;
    *runtime.watch.lock().unwrap() = Some(alice.data_dir().join("applied.json"));
    let input = answer_with_id(&alice, &key, 0x61, "r-1", "go");

    let accepted = accept_copy(&alice, &input).await.unwrap();

    assert!(matches!(
        accepted,
        agency_core::decisions::Accepted::Applied
    ));
    let seen = runtime.seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 1);
    assert!(
        seen[0].contains(&id_of(&input)),
        "the runtime was handed it first: {seen:?}"
    );
}

#[tokio::test]
async fn a_decision_the_runtime_cannot_take_now_lets_its_id_go_and_a_copy_is_taken() {
    let (alice, runtime, _, key) = with_runtime().await;
    let input = answer_with_id(&alice, &key, 0x62, "r-1", "go");
    runtime.next.lock().unwrap().push_back(failure(503, "down"));

    let first = accept_copy(&alice, &input).await.unwrap_err();
    let again = accept_copy(&alice, &input).await.unwrap();

    assert_eq!(first.kind, ErrorKind::Unavailable);
    assert!(matches!(again, agency_core::decisions::Accepted::Applied));
    assert_eq!(runtime.decides(), 2);
    let third = accept_copy(&alice, &input).await.unwrap();
    assert!(matches!(third, agency_core::decisions::Accepted::Duplicate));
}

#[tokio::test]
async fn a_decision_the_runtime_refused_lets_its_id_go_as_well() {
    let (alice, runtime, _, key) = with_runtime().await;
    let input = answer_with_id(&alice, &key, 0x63, "r-1", "go");
    runtime.next.lock().unwrap().push_back(failure(400, "no"));

    let first = accept_copy(&alice, &input).await.unwrap_err();
    let again = accept_copy(&alice, &input).await.unwrap();

    assert_eq!(first.kind, ErrorKind::BadRequest);
    assert!(matches!(again, agency_core::decisions::Accepted::Applied));
    assert_eq!(runtime.decides(), 2);
}

#[tokio::test]
async fn a_record_that_cannot_be_written_is_refused_before_the_runtime_is_handed_the_decision() {
    let (alice, runtime, _, key) = with_runtime().await;
    let input = answer_with_id(&alice, &key, 0x64, "r-1", "go");
    let blocked = agency_adapters::files::temp_path(&alice.data_dir().join("applied.json"));
    std::fs::create_dir(&blocked).unwrap();

    let refused = accept_copy(&alice, &input).await.unwrap_err();

    assert_eq!(refused.kind, ErrorKind::Unavailable);
    assert_eq!(runtime.decides(), 0, "nothing was handed over");
}

/// A request that lists the options `yes` and `no`.
fn request_with_options(memory: &Arc<Mutex<MemoryRuntimeState>>) {
    let request = json!({
        "id": "o-1", "kind": "question", "title": "Which", "context": "", "from": "lead",
        "createdAt": "2026-01-01T00:00:00Z", "blocks": [],
        "options": [
            { "key": "yes", "text": "Yes", "isRecommended": true },
            { "key": "no", "text": "No", "isRecommended": false }
        ],
        "answerWith": { "kind": "answer", "target": "o-1" }
    });
    memory
        .lock()
        .unwrap()
        .asked
        .push(serde_json::from_value(request).unwrap());
}

/// An answer to `o-1` that picks `choice`, with a fixed envelope id, signed by `key`.
fn choice_with_id(alice: &Running, key: &AccountKey, id_byte: u8, choice: &str) -> Value {
    let input = answer_with_id(alice, key, id_byte, "o-1", "");
    let mut envelope: Envelope = serde_json::from_value(input["envelope"]["body"].clone()).unwrap();
    envelope.payload.choice = Some(choice.into());
    let signed = Signed::sign(Kind::Envelope, envelope, key.public().device_id(), key).unwrap();
    json!({ "envelope": signed })
}

#[tokio::test]
async fn a_choice_the_request_does_not_offer_is_refused_and_the_runtime_is_not_handed_it() {
    let (alice, runtime, memory, key) = with_runtime().await;
    request_with_options(&memory);

    let refused = accept_copy(&alice, &choice_with_id(&alice, &key, 0x65, "maybe"))
        .await
        .unwrap_err();

    assert_eq!(refused.kind, ErrorKind::BadRequest);
    assert_eq!(runtime.decides(), 0);
    let offered = accept_copy(&alice, &choice_with_id(&alice, &key, 0x66, "no"))
        .await
        .unwrap();
    assert!(matches!(offered, agency_core::decisions::Accepted::Applied));
    assert_eq!(runtime.decides(), 1);
}

#[tokio::test]
async fn a_text_alone_answers_a_request_that_lists_options() {
    let (alice, runtime, memory, key) = with_runtime().await;
    request_with_options(&memory);
    let input = answer_with_id(&alice, &key, 0x67, "o-1", "a comment");

    let accepted = accept_copy(&alice, &input).await.unwrap();

    assert!(matches!(
        accepted,
        agency_core::decisions::Accepted::Applied
    ));
    assert_eq!(runtime.decides(), 1);
}

#[tokio::test]
async fn a_choice_on_a_request_that_lists_no_options_is_left_to_the_runtime() {
    let (alice, runtime, _, key) = with_runtime().await;
    let input = decision_with_id(
        &alice,
        &key,
        agency_proto::EnvelopeKind::Answer,
        0x68,
        "r-1",
    );
    let mut envelope: Envelope = serde_json::from_value(input["envelope"]["body"].clone()).unwrap();
    envelope.payload.choice = Some("anything".into());
    let signed = Signed::sign(Kind::Envelope, envelope, key.public().device_id(), &key).unwrap();

    let accepted = accept_copy(&alice, &json!({ "envelope": signed }))
        .await
        .unwrap();

    assert!(matches!(
        accepted,
        agency_core::decisions::Accepted::Applied
    ));
    assert_eq!(runtime.decides(), 1);
}
