//! Taking an agent's timeline changes (agency#5614; docs/protocol.md, "Timeline", "Who writes it"): over loopback
//! and with the agent's key, within the agent's rate and the team's count of agents, with no secret kept, and dropped
//! once nothing of it is kept any more.
mod common;

use agency_adapters::files::DataDir;
use agency_core::agent_keys::AHEAD_SECONDS;
use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::orgs;
use agency_core::ports::TimelineStore;
use agency_core::timeline::intake::{self, AGENTS, BATCHES_A_MINUTE};
use agency_node::mcp::{send_timeline, LoopbackNode};
use agency_proto::clock::{self, Duration};
use agency_proto::org::TeamPlace;
use agency_proto::timeline::BATCH_BYTES;
use agency_proto::view::PersonKind;
use common::agent_keys::{call, grant_in};
use common::talk::{agent, Memory};
use common::{alice, body, id, post, Running, TOKEN};
use reqwest::StatusCode;
use serde_json::{json, Value};

const AGENTS_AT: &str = "/api/orgs/acme/teams/app/agents";

async fn team() -> (Running, Memory) {
    let (alice, memory) = alice().await;
    memory.lock().unwrap().people = vec![agent("backend"), agent("frontend")];
    alice.clock.advance(Duration::seconds(AHEAD_SECONDS));
    (alice, memory)
}

/// Puts `names` among the agents the team's runtime has.
fn has_agents(memory: &Memory, names: impl IntoIterator<Item = String>) {
    let mut memory = memory.lock().unwrap();
    memory
        .people
        .extend(names.into_iter().map(|name| agent(&name)));
}

/// A batch that adds one step titled `title`, said now.
fn adds(alice: &Running, seq: u64, title: &str) -> Value {
    let at = clock::format(alice.node.now());
    json!({"session": "s1", "changes": [
        {"seq": seq, "at": at, "op": "add", "step": {"id": format!("t{seq}"), "title": title}},
    ]})
}

async fn send(alice: &Running, name: &str, batch: &Value) -> (StatusCode, Value) {
    body(
        post(alice, &format!("{AGENTS_AT}/{name}/timeline"), batch)
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await
}

/// The titles of the steps the node keeps for `name`, as a reader is given them.
fn kept(alice: &Running, name: &str) -> Vec<String> {
    let store = DataDir::new(alice.data_dir());
    let record = store.timeline(&id("acme"), &id("app"), name).unwrap();
    record.map_or_else(Vec::new, |record| {
        let timeline = record.timeline(name, alice.node.now());
        timeline
            .steps
            .into_iter()
            .map(|step| step.title.unwrap_or_default())
            .collect()
    })
}

#[tokio::test]
async fn a_batch_is_kept_for_its_agent_only() {
    let (alice, _memory) = team().await;
    let (status, answer) = send(&alice, "backend", &adds(&alice, 1, "Read the code")).await;
    assert_eq!((status, answer), (StatusCode::OK, json!({})));
    assert_eq!(kept(&alice, "backend"), ["Read the code"]);
    assert!(kept(&alice, "frontend").is_empty());
}

#[tokio::test]
async fn a_text_that_looks_like_a_secret_is_left_out_before_anything_is_kept() {
    let (alice, _memory) = team().await;
    let secret = format!("token ghp_{}", "a1B2c3D4".repeat(5));
    let (status, _) = send(&alice, "backend", &adds(&alice, 1, &secret)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(kept(&alice, "backend"), [""]);
    let folder = alice.data_dir().join("timelines/acme/app");
    for file in std::fs::read_dir(folder).unwrap() {
        let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
        assert!(!text.contains("ghp_"), "{text}");
    }
}

#[tokio::test]
async fn a_batch_that_is_not_one_is_refused_without_quoting_it() {
    let (alice, _memory) = team().await;
    for batch in [
        json!({"session": "No Such private words", "changes": []}),
        json!({"session": "s1", "changes": vec![json!({"text": "private words"}); 101]}),
        json!({"changes": "private words"}),
    ] {
        let (status, answer) = send(&alice, "backend", &batch).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
        assert!(!answer.to_string().contains("private"), "{answer}");
    }
    let other = format!("{AGENTS_AT}/backend/timeline").replace("/app/", "/nothing/");
    let sent = post(&alice, &other, &adds(&alice, 1, "Read"))
        .header("x-agency-token", TOKEN)
        .send()
        .await
        .unwrap();
    assert_eq!(sent.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_minute_takes_so_many_batches_of_one_agent_and_the_next_takes_them_again() {
    let (alice, _memory) = team().await;
    let empty = json!({"session": "s1", "changes": []});
    for _ in 0..BATCHES_A_MINUTE {
        assert_eq!(send(&alice, "backend", &empty).await.0, StatusCode::OK);
    }
    let (status, answer) = send(&alice, "backend", &empty).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{answer}");
    assert_eq!(send(&alice, "frontend", &empty).await.0, StatusCode::OK);
    alice.clock.advance(Duration::seconds(60));
    assert_eq!(send(&alice, "backend", &empty).await.0, StatusCode::OK);
}

#[tokio::test]
async fn a_team_keeps_timelines_of_so_many_agents() {
    let (alice, memory) = team().await;
    has_agents(&memory, (0..AGENTS).map(|n| format!("agent{n}")));
    has_agents(&memory, ["one-more".into()]);
    let empty = json!({"session": "s1", "changes": []});
    for n in 0..AGENTS {
        let sent = send(&alice, &format!("agent{n}"), &empty).await;
        assert_eq!(sent.0, StatusCode::OK, "{}", sent.1);
    }
    let (status, answer) = send(&alice, "one-more", &empty).await;
    assert_eq!(status, StatusCode::CONFLICT, "{answer}");
    assert_eq!(send(&alice, "agent0", &empty).await.0, StatusCode::OK);
}

#[tokio::test]
async fn an_agents_key_sends_its_own_changes_and_no_others() {
    let (alice, _memory) = team().await;
    grant_in(&alice, "app", 1, "backend");
    let at = |name: &str| format!("/fed/v1/teams/acme/app/agents/{name}/timeline");
    let batch = adds(&alice, 1, "Run the tests");
    let (status, answer) = call(&alice, 1, "POST", &at("backend"), &batch).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(kept(&alice, "backend"), ["Run the tests"]);
    let (status, _) = call(&alice, 1, "POST", &at("frontend"), &batch).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(kept(&alice, "frontend").is_empty());
}

#[tokio::test]
async fn the_command_sends_over_loopback_to_an_agent_whose_name_needs_escaping() {
    let (alice, memory) = team().await;
    has_agents(&memory, ["web agent #1".into()]);
    let node = LoopbackNode::new(alice.url().to_string()).unwrap();
    let (org, team) = (id("acme"), id("app"));
    let batch = adds(&alice, 1, "Read the code");
    send_timeline(&node, &org, &team, "web agent #1", batch)
        .await
        .unwrap();
    assert_eq!(kept(&alice, "web agent #1"), ["Read the code"]);
    let refused = send_timeline(&node, &org, &id("nothing"), "backend", json!({}))
        .await
        .unwrap_err();
    assert!(
        refused.contains("400") || refused.contains("404"),
        "{refused}"
    );
}

#[tokio::test]
async fn a_batch_over_the_size_is_refused_and_nothing_of_it_is_kept() {
    let (alice, _memory) = team().await;
    let long = "x".repeat(BATCH_BYTES);
    let (status, _) = send(&alice, "backend", &adds(&alice, 1, &long)).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert!(kept(&alice, "backend").is_empty());
}

#[tokio::test]
async fn a_file_the_node_cannot_read_is_not_written_over() {
    let (alice, _memory) = team().await;
    send(&alice, "backend", &adds(&alice, 1, "Read the code")).await;
    let folder = alice.data_dir().join("timelines/acme/app");
    let file = std::fs::read_dir(folder).unwrap().next().unwrap().unwrap();
    std::fs::write(file.path(), "not a record").unwrap();
    let (status, _) = send(&alice, "backend", &adds(&alice, 2, "Run")).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    let left = std::fs::read_to_string(file.path()).unwrap();
    assert_eq!(left, "not a record");
}

#[tokio::test]
async fn a_sweep_removes_the_timelines_of_a_team_that_does_not_run_here() {
    let (alice, _memory) = team().await;
    send(&alice, "backend", &adds(&alice, 1, "Read the code")).await;
    let store = DataDir::new(alice.data_dir());
    let (org, app, old) = (id("acme"), id("app"), id("old"));
    let record = store.timeline(&org, &app, "backend").unwrap().unwrap();
    store.save_timeline(&org, &old, "backend", &record).unwrap();
    intake::sweep(&alice.node).await.unwrap();
    assert!(store.timeline_agents(&org, &old).unwrap().names.is_empty());
    assert_eq!(
        store.timeline_agents(&org, &app).unwrap().names,
        ["backend"]
    );
}

#[tokio::test]
async fn a_sweep_takes_what_is_past_its_time_out_of_the_file() {
    let (alice, _memory) = team().await;
    let done = json!({"session": "s1", "changes": [
        {"seq": 1, "at": clock::format(alice.node.now()), "op": "add",
         "step": {"id": "t1", "title": "An old title", "state": "done"}},
    ]});
    send(&alice, "backend", &done).await;
    let folder = alice.data_dir().join("timelines/acme/app");
    let file = std::fs::read_dir(folder).unwrap().next().unwrap().unwrap();
    let text = || std::fs::read_to_string(file.path()).unwrap();
    assert!(text().contains("An old title"));
    alice.clock.advance(Duration::hours(25));
    intake::sweep(&alice.node).await.unwrap();
    assert!(!text().contains("An old title"), "{}", text());
}

#[tokio::test]
async fn a_sweep_removes_what_holds_nothing_any_more_and_leaves_what_does() {
    let (alice, memory) = team().await;
    has_agents(&memory, ["tester".into()]);
    send(&alice, "backend", &adds(&alice, 1, "Read the code")).await;
    let done = json!({"session": "s1", "changes": [
        {"seq": 1, "at": clock::format(alice.node.now()), "op": "add",
         "step": {"id": "t1", "title": "Read", "state": "done"}},
    ]});
    send(&alice, "frontend", &done).await;
    send(&alice, "tester", &json!({"session": "s1", "changes": []})).await;
    let store = DataDir::new(alice.data_dir());
    let names = || {
        store
            .timeline_agents(&id("acme"), &id("app"))
            .unwrap()
            .names
    };
    alice.clock.advance(Duration::hours(25));
    intake::sweep(&alice.node).await.unwrap();
    assert_eq!(
        names(),
        ["backend", "frontend"],
        "a step still to do stays, and so does which steps left"
    );
    alice.clock.advance(Duration::days(7));
    intake::sweep(&alice.node).await.unwrap();
    assert_eq!(names(), ["backend"]);
    let teams = store.timeline_teams().unwrap().teams;
    assert_eq!(teams, [(id("acme"), id("app"))]);
}

#[tokio::test]
async fn a_name_the_team_does_not_have_is_refused_over_loopback() {
    let (alice, _memory) = team().await;
    let (status, answer) = send(&alice, "nobody", &adds(&alice, 1, "Read the code")).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{answer}");
    assert!(kept(&alice, "nobody").is_empty());
}

#[tokio::test]
async fn while_the_view_cannot_be_read_only_an_agent_already_kept_is_taken() {
    let (alice, memory) = team().await;
    send(&alice, "backend", &adds(&alice, 1, "Read the code")).await;
    memory.lock().unwrap().views_fail = true;
    let (status, answer) = send(&alice, "backend", &adds(&alice, 2, "Run")).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(kept(&alice, "backend"), ["Read the code", "Run"]);
    let (status, answer) = send(&alice, "frontend", &adds(&alice, 1, "Run")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{answer}");
    assert!(kept(&alice, "frontend").is_empty());
}

#[tokio::test]
async fn an_agent_that_left_the_team_sends_nothing_more() {
    let (alice, memory) = team().await;
    send(&alice, "backend", &adds(&alice, 1, "Read the code")).await;
    memory.lock().unwrap().people = vec![agent("frontend")];
    let (status, answer) = send(&alice, "backend", &adds(&alice, 2, "Run")).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{answer}");
    assert_eq!(kept(&alice, "backend"), ["Read the code"]);
}

#[tokio::test]
async fn a_team_that_does_not_run_here_is_said_so_before_the_batch_is_looked_at() {
    let (alice, _memory) = team().await;
    let at = format!("{AGENTS_AT}/backend/timeline").replace("/app/", "/nothing/");
    let bad = json!({"session": "", "changes": []});
    let sent = post(&alice, &at, &bad).header("x-agency-token", TOKEN);
    assert_eq!(sent.send().await.unwrap().status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_key_under_a_name_the_runtime_says_is_a_persons_sends_nothing() {
    let (alice, memory) = team().await;
    let mut person = agent("carol");
    person.kind = PersonKind::Human;
    memory.lock().unwrap().people.push(person);
    grant_in(&alice, "app", 1, "carol");
    let at = "/fed/v1/teams/acme/app/agents/carol/timeline";
    let (status, _) = call(&alice, 1, "POST", at, &adds(&alice, 1, "Run")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(kept(&alice, "carol").is_empty());
}

#[tokio::test]
async fn an_agents_key_sends_nothing_to_another_team_of_the_node() {
    let (alice, _memory) = team().await;
    let place = TeamPlace::new(id("web"), "web", alice.node.config().url.clone());
    orgs::add_team(&alice.node, &id("acme"), place).unwrap();
    alice
        .node
        .update_config(|config| {
            let runtime = RuntimeCommand::of(vec!["/nonexistent".into()]);
            let hosted = HostedTeam::new(id("acme"), id("web"), id("alice"), runtime);
            config.teams.push(hosted);
        })
        .unwrap();
    grant_in(&alice, "app", 1, "backend");
    let at = "/fed/v1/teams/acme/web/agents/backend/timeline";
    let (status, _) = call(&alice, 1, "POST", at, &adds(&alice, 1, "Run")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let store = DataDir::new(alice.data_dir());
    let other = store.timeline(&id("acme"), &id("web"), "backend");
    assert_eq!(other.unwrap(), None);
}

/// The file kept for `name`, found by the name it holds.
fn file_of(alice: &Running, name: &str) -> std::path::PathBuf {
    let named = format!("\"name\": \"{name}\"");
    std::fs::read_dir(alice.data_dir().join("timelines/acme/app"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| std::fs::read_to_string(path).unwrap().contains(&named))
        .unwrap()
}

#[tokio::test]
async fn a_sweep_goes_on_past_a_file_it_cannot_read_and_says_so() {
    let (alice, _memory) = team().await;
    let done = json!({"session": "s1", "changes": [
        {"seq": 1, "at": clock::format(alice.node.now()), "op": "add",
         "step": {"id": "t1", "title": "An old title", "state": "done"}},
    ]});
    send(&alice, "backend", &done).await;
    send(&alice, "frontend", &done).await;
    let (broken, other) = (file_of(&alice, "backend"), file_of(&alice, "frontend"));
    std::fs::write(&broken, "not a record").unwrap();
    alice.clock.advance(Duration::hours(25));
    let error = intake::sweep(&alice.node).await.unwrap_err();
    assert!(error.message.contains("could not be read"), "{error}");
    let left = std::fs::read_to_string(&other).unwrap_or_default();
    assert!(!left.contains("An old title"), "{left}");
    assert_eq!(std::fs::read_to_string(&broken).unwrap(), "not a record");
}

#[tokio::test]
async fn a_file_that_cannot_be_read_stops_no_other_agent_and_counts_among_them() {
    let (alice, memory) = team().await;
    has_agents(&memory, (0..AGENTS).map(|n| format!("agent{n}")));
    send(&alice, "backend", &adds(&alice, 1, "Read the code")).await;
    std::fs::write(file_of(&alice, "backend"), "not a record").unwrap();
    let empty = json!({"session": "s1", "changes": []});
    for n in 0..AGENTS - 1 {
        let sent = send(&alice, &format!("agent{n}"), &empty).await;
        assert_eq!(sent.0, StatusCode::OK, "{}", sent.1);
    }
    let (status, answer) = send(&alice, "frontend", &empty).await;
    assert_eq!(status, StatusCode::CONFLICT, "{answer}");
}

#[tokio::test]
async fn an_agent_that_sends_nothing_for_thirty_days_is_forgotten_and_leaves_room() {
    let (alice, _memory) = team().await;
    send(&alice, "backend", &adds(&alice, 1, "Read the code")).await;
    let store = DataDir::new(alice.data_dir());
    let names = || {
        store
            .timeline_agents(&id("acme"), &id("app"))
            .unwrap()
            .names
    };
    alice
        .clock
        .advance(Duration::days(30) - Duration::seconds(1));
    intake::sweep(&alice.node).await.unwrap();
    assert_eq!(names(), ["backend"], "its step is still to do");
    alice.clock.advance(Duration::seconds(1));
    intake::sweep(&alice.node).await.unwrap();
    assert!(names().is_empty());
}

#[tokio::test]
async fn an_error_about_a_kept_file_quotes_nothing_of_it() {
    let (alice, _memory) = team().await;
    send(&alice, "backend", &adds(&alice, 1, "Read the code")).await;
    let odd = r#"{"name": "backend", "record": "private words"}"#;
    std::fs::write(file_of(&alice, "backend"), odd).unwrap();
    let (status, answer) = send(&alice, "backend", &adds(&alice, 2, "Run")).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(!answer.to_string().contains("private"), "{answer}");
    let error = intake::sweep(&alice.node).await.unwrap_err();
    assert!(!error.message.contains("private"), "{error}");
}

/// Leaves a finished step of `backend` that is past its time, and gives the file kept of `backend`.
async fn with_an_old_step(alice: &Running) -> std::path::PathBuf {
    let done = json!({"session": "s1", "changes": [
        {"seq": 1, "at": clock::format(alice.node.now()), "op": "add",
         "step": {"id": "t1", "title": "An old title", "state": "done"}},
    ]});
    send(alice, "backend", &done).await;
    alice.clock.advance(Duration::hours(25));
    file_of(alice, "backend")
}

#[tokio::test]
async fn a_sweep_goes_on_past_an_org_it_cannot_list_and_says_so() {
    let (alice, _memory) = team().await;
    let file = with_an_old_step(&alice).await;
    std::fs::write(alice.data_dir().join("timelines/stray"), "no folder").unwrap();
    assert!(intake::sweep(&alice.node).await.is_err());
    let left = std::fs::read_to_string(&file).unwrap_or_default();
    assert!(!left.contains("An old title"), "{left}");
}

#[tokio::test]
async fn a_sweep_goes_on_past_a_team_it_cannot_list_and_says_so() {
    let (alice, _memory) = team().await;
    let file = with_an_old_step(&alice).await;
    // Sorts before the team, so that it is met first.
    std::fs::write(alice.data_dir().join("timelines/acme/a0"), "no folder").unwrap();
    assert!(intake::sweep(&alice.node).await.is_err());
    let left = std::fs::read_to_string(&file).unwrap_or_default();
    assert!(!left.contains("An old title"), "{left}");
}
