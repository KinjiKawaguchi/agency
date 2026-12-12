//! `GET /api/orgs/<org>/progress/projects` (docs/protocol.md, "Progress by project"): the owner reads how far each
//! project moved in the last 24 hours; a guest, a sign-in that is not the owner's, and an agent's key are refused before
//! any team is read, in fixed words that name no project. The route's own refusal for anyone else who gets past the
//! sign-in is in the guard's tests (`client_api::owners`).
mod common;

use agency_proto::activity::{ActivityEvent, Happened};
use agency_proto::clock::{self, Duration};
use agency_proto::view::WorkStatus;
use agency_proto::Timestamp;
use common::access::PUBLIC_HOST;
use common::agent_keys::{grant_in, key, send_with, sign};
use common::guests::{call, with_guest_and_runtime, Runtime, CAROL};
use common::Running;
use reqwest::Method;
use serde_json::{json, Value};

const OWNER: &str = "alice@example.com";
const ROUTE: &str = "/api/orgs/acme/progress/projects";
/// The projects and titles the runtime reports: none of them may appear in a refusal.
const NAMES: [&str; 4] = ["app#1", "app#2", "Sign in with a passkey", "Pay by invoice"];

fn ago(alice: &Running, seconds: i64) -> Timestamp {
    Timestamp::parse(&clock::format(
        alice.node.now() - Duration::seconds(seconds),
    ))
    .unwrap()
}

fn merged(alice: &Running, id: &str, seconds: i64, epic: &str, title: &str) -> ActivityEvent {
    ActivityEvent {
        id: id.into(),
        at: ago(alice, seconds),
        happened: Happened::PrMerged {
            reference: "acme/app#90".into(),
            title: title.into(),
            by: None,
            issue: None,
            epic: Some(epic.into()),
            lead_seconds: None,
        },
    }
}

fn moved(alice: &Running, id: &str, seconds: i64, epic: &str, to: WorkStatus) -> ActivityEvent {
    ActivityEvent {
        id: id.into(),
        at: ago(alice, seconds),
        happened: Happened::StatusChanged {
            reference: "app#20".into(),
            title: "Pay by invoice".into(),
            from: WorkStatus::Next,
            to,
            epic: Some(epic.into()),
        },
    }
}

/// alice's node, behind a sign-in, with carol as a guest and team acme/app reporting `events`.
async fn reporting(events: impl FnOnce(&Running) -> Vec<ActivityEvent>) -> (Running, Runtime) {
    let (alice, _, memory) = with_guest_and_runtime().await;
    memory.lock().unwrap().activity = Some(events(&alice));
    (alice, memory)
}

fn sample(alice: &Running) -> Vec<ActivityEvent> {
    vec![
        merged(alice, "a", 25 * 3600, "app#1", "Sign in with a passkey"),
        merged(alice, "b", 4 * 3600, "app#1", "Sign in with a passkey"),
        moved(alice, "c", 2 * 3600, "app#2", WorkStatus::InProgress),
        merged(alice, "d", 600, "app#1", "Sign in with a passkey"),
        moved(alice, "e", 300, "app#2", WorkStatus::Backlog),
    ]
}

#[tokio::test]
async fn the_owner_reads_each_project_that_moved_in_five_windows_the_most_recent_first() {
    let (alice, _) = reporting(sample).await;
    let (status, answer) = call(&alice, Method::GET, ROUTE, OWNER, None).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["org"], "acme");
    assert_eq!(answer["windowHours"], json!([1, 3, 5, 12, 24]));
    assert_eq!(
        answer["projects"],
        json!([
            { "team": "app", "project": "app#1", "counts": [1, 0, 1, 0, 0], "lastAt": ago(&alice, 600).as_str(), "doneIn24Hours": 0, "doneCounts": [0, 0, 0, 0, 0] },
            { "team": "app", "project": "app#2", "counts": [0, 1, 0, 0, 0], "lastAt": ago(&alice, 2 * 3600).as_str(), "doneIn24Hours": 0, "doneCounts": [0, 0, 0, 0, 0] },
        ])
    );
    assert_eq!(answer["unavailable"], json!([]));
    assert!(answer.get("cut").is_none(), "{answer}");
}

#[tokio::test]
async fn a_task_that_became_done_counts_for_the_project_of_its_last_move_in_the_answer() {
    let (alice, _) = reporting(|alice| {
        vec![
            moved(alice, "x", 3 * 3600, "app#3", WorkStatus::Done),
            moved(alice, "y", 600, "app#4", WorkStatus::Done),
        ]
    })
    .await;
    let (status, answer) = call(&alice, Method::GET, ROUTE, OWNER, None).await;
    assert_eq!(status, 200, "{answer}");
    let done: Vec<(&str, u64)> = answer["projects"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| (one["project"].as_str().unwrap(), one["doneIn24Hours"].as_u64().unwrap()))
        .collect();
    // Both moves are of one task (`app#20`): only its last, the one for `app#4`, counts as done; `app#3` still moved.
    assert_eq!(done, vec![("app#4", 1), ("app#3", 0)]);
    // The task became done 10 minutes ago: in the first window, and in no other.
    let by_window: Vec<(&str, Value)> = answer["projects"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| (one["project"].as_str().unwrap(), one["doneCounts"].clone()))
        .collect();
    assert_eq!(by_window, vec![("app#4", json!([1, 0, 0, 0, 0])), ("app#3", json!([0, 0, 0, 0, 0]))]);
}

/// A refusal in exactly `words`: the guard's, before any team is read, so it can name no project.
fn says_only(status: u16, answer: &Value, words: &str, who: &str) {
    assert_eq!(status, 403, "{who}: {answer}");
    assert_eq!(answer, &json!({ "error": words }), "{who}");
    let text = answer.to_string();
    for name in NAMES {
        assert!(!text.contains(name), "{who}: {name} in {text}");
    }
}

#[tokio::test]
async fn a_guest_and_someone_who_is_not_the_owner_are_refused_in_words_that_name_no_project() {
    let (alice, memory) = reporting(sample).await;
    let asked_before = memory.lock().unwrap().activity_asked.len();
    let (status, answer) = call(&alice, Method::GET, ROUTE, CAROL, None).await;
    says_only(status, &answer, "a guest may not do this", CAROL);
    let (status, answer) = call(&alice, Method::GET, ROUTE, "dave@example.com", None).await;
    says_only(
        status,
        &answer,
        "this sign-in is not the node's owner or a guest of it",
        "dave",
    );
    assert_eq!(
        memory.lock().unwrap().activity_asked.len(),
        asked_before,
        "a refused read asks no team for its activity"
    );
}

/// An agent's key is for an agent that does not use loopback (docs/protocol.md, "Agent keys"); on the node's machine
/// every loopback client is the owner (`localClients`), so the call comes as one from elsewhere does, through the
/// public host behind the sign-in.
#[tokio::test]
async fn an_agents_key_from_elsewhere_does_not_read_it() {
    let (alice, memory) = reporting(sample).await;
    grant_in(&alice, "app", 7, "backend");
    let asked_before = memory.lock().unwrap().activity_asked.len();
    let signed = sign(&alice, &key(7), "GET", ROUTE, &[]);
    let (status, answer) = send_with(
        &alice,
        "GET",
        ROUTE,
        &[],
        &signed,
        &[("host", PUBLIC_HOST), ("cf-ray", "1")],
    )
    .await;
    assert!(status.is_client_error(), "{status}: {answer}");
    let text = answer.to_string();
    for name in NAMES {
        assert!(!text.contains(name), "{name} in {text}");
    }
    assert_eq!(memory.lock().unwrap().activity_asked.len(), asked_before);
}

#[tokio::test]
async fn a_team_that_does_more_than_one_read_holds_is_read_in_pages_and_counted_once() {
    let (alice, memory) = reporting(|alice| {
        (0..1200)
            .map(|index| {
                merged(
                    alice,
                    &format!("m-{index}"),
                    3 * 3600 - index * 5,
                    "app#1",
                    "Sign in with a passkey",
                )
            })
            .collect()
    })
    .await;
    let (status, answer) = call(&alice, Method::GET, ROUTE, OWNER, None).await;
    assert_eq!(status, 200, "{answer}");
    let counts: Vec<u64> = answer["projects"][0]["counts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|count| count.as_u64().unwrap())
        .collect();
    assert_eq!(counts.iter().sum::<u64>(), 1200, "{counts:?}");
    assert!(answer.get("cut").is_none(), "{answer}");
    let asked = memory.lock().unwrap().activity_asked.clone();
    assert_eq!(asked.len(), 3, "{asked:?}");
    assert!(asked.iter().all(|(_, limit)| *limit == 500));
}

#[tokio::test]
async fn a_team_with_more_than_ten_reads_hold_is_named_cut() {
    let (alice, _) = reporting(|alice| {
        (0..5100)
            .map(|index| {
                merged(
                    alice,
                    &format!("m-{index}"),
                    20 * 3600 - index * 10,
                    "app#1",
                    "Sign in with a passkey",
                )
            })
            .collect()
    })
    .await;
    let (status, answer) = call(&alice, Method::GET, ROUTE, OWNER, None).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["cut"], json!(["app"]));
    let total: u64 = answer["projects"][0]["counts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|count| count.as_u64().unwrap())
        .sum();
    // Ten reads of 500; each read after the first starts a second before the last event of the one before, so it
    // reads that event again, which is kept once.
    assert_eq!(total, 10 * 500 - 9);
}

#[tokio::test]
async fn a_team_whose_activity_cannot_be_read_is_unavailable_and_not_still() {
    let (alice, memory) = reporting(sample).await;
    memory.lock().unwrap().activity = None;
    let (status, answer) = call(&alice, Method::GET, ROUTE, OWNER, None).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["projects"], json!([]));
    assert_eq!(answer["unavailable"][0]["team"], "app");
    assert_eq!(
        answer["unavailable"][0]["reason"],
        "the memory runtime does not report activity"
    );
}

/// A team whose next page gives back only events it already gave, and still says there are more (here 600 events in
/// one second: each next read starts a second before the last, so it reads the same 500 again), is cut, not complete.
#[tokio::test]
async fn a_team_that_answers_more_with_pages_it_already_gave_is_named_cut() {
    let (alice, memory) = reporting(|alice| {
        (0..600)
            .map(|index| {
                merged(
                    alice,
                    &format!("s-{index}"),
                    2 * 3600,
                    "app#1",
                    "Sign in with a passkey",
                )
            })
            .collect()
    })
    .await;
    let (status, answer) = call(&alice, Method::GET, ROUTE, OWNER, None).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["cut"], json!(["app"]), "{answer}");
    assert_eq!(answer["projects"][0]["counts"], json!([0, 500, 0, 0, 0]));
    assert_eq!(memory.lock().unwrap().activity_asked.len(), 2);
}
