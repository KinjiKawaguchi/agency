//! Reading a team's timelines while the team's runtime does not answer (docs/protocol.md, "Timeline", "Who reads it"):
//! they are given by the view the node read last, for five minutes after its time, with that time, and with no name that
//! the org's definition or the team's `people` do not let through at the moment of the read. Each case is read on the
//! team's own node and from another member's, whose node asks over the route between nodes.
mod common;

use agency_adapters::memory::AgentMessageGate;
use agency_core::members;
use agency_proto::clock::{self, Duration};
use agency_proto::runtime::RuntimeError;
use agency_proto::timeline::{AgentTimeline, Timelines};
use agency_proto::Timestamp;
use common::talk::{agent, Memory};
use common::timelines::{assert_only, human, keep, lists_agent, maps, read_team, sees};
use common::{alice, id, joined_bob, post, Running, TOKEN};
use reqwest::StatusCode;
use serde_json::json;

const WORDS: &str = "Words of backend";

/// alice's node, whose team app has the agents `backend` and `frontend` with a step each, and bob's, a member's.
async fn team() -> (Running, Memory, Running) {
    let (alice, memory) = alice().await;
    let bob = joined_bob(&alice).await;
    sees(&memory, vec![agent("backend"), agent("frontend")]);
    keep(&alice, "app", "backend", WORDS);
    keep(&alice, "app", "frontend", "Words of frontend");
    view_is_made_now(&alice, &memory);
    (alice, memory, bob)
}

fn view_is_made_now(alice: &Running, memory: &Memory) {
    let now = Timestamp::parse(&alice.node.now_text()).unwrap();
    memory.lock().unwrap().view_made_at = Some(now);
}

/// `team`, after a reader was given its timelines by a view read then, `seconds` ago.
async fn team_read_before(seconds: i64) -> (Running, Memory, Running) {
    let (alice, memory, bob) = team().await;
    let answer = read_team(&alice, "app").await;
    assert_only(&answer, &["backend", "frontend"], &["viewAt"]);
    passes(&alice, &bob, seconds);
    (alice, memory, bob)
}

/// The two nodes' clocks go on together, so that no read is signed at the time of an earlier one.
fn passes(alice: &Running, bob: &Running, seconds: i64) {
    alice.clock.advance(Duration::seconds(seconds));
    bob.clock.advance(Duration::seconds(seconds));
}

fn stops(memory: &Memory) {
    memory.lock().unwrap().views_fail = true;
}

fn hangs(memory: &Memory) {
    memory.lock().unwrap().views_stalled = vec![id("app")];
}

fn answers_again(memory: &Memory) {
    let mut memory = memory.lock().unwrap();
    memory.views_fail = false;
    memory.views_stalled.clear();
    memory.refuses_view = None;
}

fn timelines(answer: &(StatusCode, String)) -> Timelines {
    assert_eq!(answer.0, StatusCode::OK, "{}", answer.1);
    serde_json::from_str(&answer.1).unwrap()
}

fn agent_of<'a>(timelines: &'a Timelines, name: &str) -> Option<&'a AgentTimeline> {
    timelines.agents.iter().find(|one| one.name == name)
}

/// Asserts that alice and bob are given `names` with their steps, by a view made `seconds` ago, and `hidden` nowhere.
async fn assert_by_older_view(
    (alice, bob): (&Running, &Running),
    seconds: i64,
    names: &[&str],
    hidden: &[&str],
) {
    for reader in [alice, bob] {
        let answer = read_team(reader, "app").await;
        assert_only(&answer, names, hidden);
        let timelines = timelines(&answer);
        let time = |at: &Timestamp| clock::parse(at.as_str()).unwrap();
        let view_at = timelines.view_at.as_ref().expect("it says the view's time");
        let age = time(&timelines.generated_at) - time(view_at);
        assert_eq!(age, Duration::seconds(seconds));
    }
}

async fn assert_unavailable(readers: [&Running; 2]) {
    for reader in readers {
        let (status, text) = read_team(reader, "app").await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{text}");
        assert!(!text.contains(WORDS) && !text.contains("backend"), "{text}");
    }
}

#[tokio::test]
async fn while_the_runtime_has_stopped_the_view_read_last_says_who_is_given() {
    let (alice, memory, bob) = team_read_before(120).await;
    stops(&memory);
    assert_by_older_view((&alice, &bob), 120, &["backend", "frontend"], &[]).await;
    answers_again(&memory);
    passes(&alice, &bob, 1);
    for reader in [&alice, &bob] {
        let answer = read_team(reader, "app").await;
        assert_only(&answer, &["backend", "frontend"], &["viewAt"]);
    }
}

/// What `reads` give, for a runtime that never answers: a node that waits for it fails the test instead of hanging it.
async fn in_time<T>(reads: impl std::future::Future<Output = T>) -> T {
    let limit = agency_adapters::peers::TIMEOUT * 2;
    let given = tokio::time::timeout(limit, reads).await;
    given.expect("no reader waits for the runtime to the end")
}

/// The runtime never answers here, so an answer at all says that it is not waited for to the end; bob's node would give
/// alice's up after 8 seconds.
#[tokio::test]
async fn while_the_runtime_is_slow_the_view_read_last_says_who_is_given_in_time_for_another_node() {
    let (alice, memory, bob) = team_read_before(120).await;
    hangs(&memory);
    let names = ["backend", "frontend"];
    let given = assert_by_older_view((&alice, &bob), 120, &names, &[]);
    in_time(given).await;
}

/// Longer than the node waits before it goes by an older view.
const LONGER: std::time::Duration = std::time::Duration::from_millis(2500);

#[tokio::test]
async fn with_no_view_read_yet_a_slow_runtime_is_waited_for() {
    let (alice, memory, _bob) = team().await;
    let gate = AgentMessageGate::default();
    memory.lock().unwrap().view_gate = Some(gate.clone());
    let answers_late = async {
        gate.entered.notified().await;
        tokio::time::sleep(LONGER).await;
        gate.release.notify_one();
    };
    let (answer, ()) = tokio::join!(read_team(&alice, "app"), answers_late);
    assert_only(&answer, &["backend", "frontend"], &["viewAt"]);
}

#[tokio::test]
async fn a_view_is_gone_by_until_it_is_five_minutes_old() {
    let (alice, memory, bob) = team_read_before(300).await;
    stops(&memory);
    assert_by_older_view((&alice, &bob), 300, &["backend", "frontend"], &[]).await;
    passes(&alice, &bob, 1);
    assert_unavailable([&alice, &bob]).await;
}

#[tokio::test]
async fn with_no_view_read_yet_nothing_is_given() {
    let (alice, memory, bob) = team().await;
    stops(&memory);
    assert_unavailable([&alice, &bob]).await;
}

/// The view was of the team as it was hosted then.
#[tokio::test]
async fn a_team_hosted_anew_is_not_given_by_the_view_from_before() {
    let (alice, memory, bob) = team_read_before(10).await;
    let hosted = alice.node.config().teams[0].clone();
    alice
        .node
        .update_config(|config| config.teams.clear())
        .unwrap();
    alice.node.apply_served_teams();
    alice
        .node
        .update_config(|config| config.teams.push(hosted))
        .unwrap();
    stops(&memory);
    assert_unavailable([&alice, &bob]).await;
}

/// The team's page reads the team's view: a read of the timelines is not the only one that says who the agents are.
#[tokio::test]
async fn a_view_read_for_the_teams_page_is_one_to_go_by() {
    let (alice, memory, bob) = team().await;
    let page = common::get(&alice, "/api/orgs/acme/teams/app/view");
    assert_eq!(page.send().await.unwrap().status(), StatusCode::OK);
    passes(&alice, &bob, 10);
    stops(&memory);
    assert_by_older_view((&alice, &bob), 10, &["backend", "frontend"], &[]).await;
}

#[tokio::test]
async fn a_runtime_that_answers_something_else_than_a_view_is_not_answered_for() {
    let untaken = format!("{}: it is of another team", RuntimeError::UNTAKEN_PREFIX);
    for (status, message) in [(404, "no such team"), (400, "malformed"), (503, &untaken)] {
        let (alice, memory, bob) = team_read_before(10).await;
        memory.lock().unwrap().refuses_view = Some(RuntimeError {
            status,
            message: message.into(),
        });
        assert_unavailable([&alice, &bob]).await;
        // Nor once it has stopped: what it said last was not that view.
        answers_again(&memory);
        stops(&memory);
        passes(&alice, &bob, 1);
        assert_unavailable([&alice, &bob]).await;
    }
}

/// A read the runtime refuses is answered with the refusal, also when another read has brought a view meanwhile.
#[tokio::test]
async fn a_refused_read_is_not_answered_by_the_view_of_a_read_after_it() {
    let (alice, memory, _bob) = team().await;
    let gate = AgentMessageGate::default();
    memory.lock().unwrap().view_gate = Some(gate.clone());
    let refuse_after_another_read = async {
        gate.entered.notified().await;
        // The first read has looked for an older view by then, found none, and waits for the runtime to the end.
        tokio::time::sleep(LONGER).await;
        alice.clock.advance(Duration::seconds(1));
        view_is_made_now(&alice, &memory);
        let given = read_team(&alice, "app").await;
        assert_only(&given, &["backend", "frontend"], &["viewAt"]);
        memory.lock().unwrap().refuses_view = Some(RuntimeError {
            status: 404,
            message: "no such team".into(),
        });
        gate.release.notify_one();
    };
    let both = async { tokio::join!(read_team(&alice, "app"), refuse_after_another_read) };
    let ((status, text), ()) = in_time(both).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{text}");
}

#[tokio::test]
async fn a_name_that_is_a_members_by_now_is_not_given_by_an_older_view() {
    let (alice, memory, bob) = team_read_before(10).await;
    stops(&memory);
    maps(&alice, "backend", Some("bob"));
    let hidden = ["backend", WORDS];
    assert_by_older_view((&alice, &bob), 10, &["frontend"], &hidden).await;
}

/// The map is read after the runtime was waited for, not before.
#[tokio::test]
async fn a_name_mapped_to_a_member_while_the_runtime_is_waited_for_is_not_given() {
    let (alice, memory, _bob) = team_read_before(10).await;
    let gate = AgentMessageGate::default();
    memory.lock().unwrap().view_gate = Some(gate.clone());
    let map_meanwhile = async {
        gate.entered.notified().await;
        maps(&alice, "backend", Some("bob"));
    };
    let both = async { tokio::join!(read_team(&alice, "app"), map_meanwhile) };
    let (answer, ()) = in_time(both).await;
    assert_only(&answer, &["frontend"], &["backend", WORDS]);
    assert!(timelines(&answer).view_at.is_some());
}

#[tokio::test]
async fn an_agent_that_left_the_org_is_not_given_by_an_older_view() {
    let (alice, memory, bob) = team().await;
    lists_agent(&alice, "planner-agent");
    maps(&alice, "backend", Some("planner-agent"));
    let answer = read_team(&alice, "app").await;
    assert_only(&answer, &["backend", "frontend"], &["viewAt"]);
    passes(&alice, &bob, 10);
    stops(&memory);
    let mut signed = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    signed.body = signed.body.with_agents(vec![]);
    alice.replace_kept_version(&signed);
    let hidden = ["backend", WORDS];
    assert_by_older_view((&alice, &bob), 10, &["frontend"], &hidden).await;
}

#[tokio::test]
async fn a_member_who_left_reads_nothing_by_an_older_view() {
    let (alice, memory, bob) = team_read_before(10).await;
    stops(&memory);
    members::remove_member(&alice.node, &id("acme"), &id("bob")).unwrap();
    let (status, text) = read_team(&bob, "app").await;
    assert_ne!(status, StatusCode::OK, "{text}");
    assert!(!text.contains(WORDS), "{text}");
    assert_only(
        &read_team(&alice, "app").await,
        &["backend", "frontend"],
        &[],
    );
}

/// `backend` of a team is said to be there, with nothing of what is kept under the name.
fn assert_unsure(answer: &(StatusCode, String), hidden: &[&str]) {
    assert_only(answer, &["frontend"], hidden);
    let timelines = timelines(answer);
    let backend = agent_of(&timelines, "backend").expect("an agent of the older view");
    assert!(backend.is_unreadable && backend.runs.is_empty());
}

#[tokio::test]
async fn a_name_mapped_to_another_agent_since_the_view_is_given_with_no_step() {
    let (alice, memory, bob) = team_read_before(10).await;
    stops(&memory);
    lists_agent(&alice, "planner-agent");
    maps(&alice, "backend", Some("planner-agent"));
    for reader in [&alice, &bob] {
        assert_unsure(&read_team(reader, "app").await, &[WORDS]);
    }
}

/// What the node answers to a step titled `title` for `backend`, sent from `session` as the agent's hook does.
async fn answer_to(alice: &Running, session: &str, title: &str) -> StatusCode {
    let batch = json!({"session": session, "changes": [
        {"seq": 7, "at": alice.node.now_text(), "op": "add", "step": {"id": "t7", "title": title}},
    ]});
    let path = "/api/orgs/acme/teams/app/agents/backend/timeline";
    let request = post(alice, path, &batch).header("x-agency-token", TOKEN);
    request.send().await.unwrap().status()
}

async fn sends(alice: &Running, session: &str, title: &str) {
    assert_eq!(answer_to(alice, session, title).await, StatusCode::OK);
}

/// A session is noted before its changes are kept, so that no reader is given them as another agent's in between: a
/// save that fails leaves the name unsure all the same.
#[cfg(unix)]
#[tokio::test]
async fn a_new_session_is_noted_before_its_changes_are_kept() {
    use std::os::unix::fs::PermissionsExt;
    let (alice, memory, _bob) = team_read_before(10).await;
    stops(&memory);
    let folder = alice.data_dir().join("timelines/acme/app");
    let set = |mode| std::fs::set_permissions(&folder, PermissionsExt::from_mode(mode)).unwrap();
    set(0o555);
    let status = answer_to(&alice, "s2", "Words of another agent").await;
    set(0o755);
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_unsure(&read_team(&alice, "app").await, &[WORDS]);
}

#[tokio::test]
async fn neither_agents_steps_are_given_when_a_new_session_took_the_name_since_the_view() {
    let (alice, memory, bob) = team_read_before(10).await;
    stops(&memory);
    sends(&alice, "s2", "Words of another agent").await;
    let hidden = [WORDS, "Words of another agent"];
    for reader in [&alice, &bob] {
        assert_unsure(&read_team(reader, "app").await, &hidden);
    }
    // Once a view has come since, it says whose the name is.
    answers_again(&memory);
    passes(&alice, &bob, 1);
    view_is_made_now(&alice, &memory);
    let answer = read_team(&alice, "app").await;
    assert_only(&answer, &["backend", "frontend"], &["viewAt"]);
    passes(&alice, &bob, 1);
    stops(&memory);
    assert_by_older_view((&alice, &bob), 1, &["backend", "frontend"], &[]).await;
}

/// The view that came with the batch was made before the session began to send: the node goes by neither.
#[tokio::test]
async fn a_view_made_before_a_session_began_does_not_say_whose_the_session_is() {
    let (alice, memory, bob) = team().await;
    passes(&alice, &bob, 10);
    sends(&alice, "s2", "Words of another agent").await;
    passes(&alice, &bob, 10);
    let answer = read_team(&alice, "app").await;
    assert_only(&answer, &["backend", "frontend"], &["viewAt"]);
    stops(&memory);
    for reader in [&alice, &bob] {
        assert_unsure(&read_team(reader, "app").await, &[WORDS]);
    }
}

#[tokio::test]
async fn more_changes_of_a_session_the_node_knows_are_given_by_an_older_view() {
    let (alice, memory, bob) = team_read_before(10).await;
    stops(&memory);
    sends(&alice, "s1", "The next step").await;
    assert_by_older_view((&alice, &bob), 10, &["backend", "frontend"], &[]).await;
    let given = timelines(&read_team(&alice, "app").await);
    assert_eq!(agent_of(&given, "backend").unwrap().steps.len(), 2);
}

/// What a batch learns of the team is what a read goes by, when it is newer.
#[tokio::test]
async fn a_view_read_for_a_batch_takes_the_place_of_the_one_before() {
    let (alice, memory, bob) = team_read_before(10).await;
    sees(&memory, vec![agent("backend"), human("frontend")]);
    view_is_made_now(&alice, &memory);
    sends(&alice, "s1", "The next step").await;
    passes(&alice, &bob, 5);
    stops(&memory);
    let hidden = ["Words of frontend"];
    assert_by_older_view((&alice, &bob), 5, &["backend"], &hidden).await;
}

#[tokio::test]
async fn an_older_view_names_no_request() {
    let (alice, memory, bob) = team().await;
    let step = json!({"id": "t9", "title": "Ask", "state": "doing"});
    let batch = json!({"session": "s1", "changes": [
        {"seq": 9, "at": alice.node.now_text(), "op": "add", "step": step},
    ]});
    let path = "/api/orgs/acme/teams/app/agents/backend/timeline";
    let request = post(&alice, path, &batch).header("x-agency-token", TOKEN);
    assert_eq!(request.send().await.unwrap().status(), StatusCode::OK);
    let request = serde_json::from_value(json!({
        "id": "r-9", "kind": "question", "title": "Which one?", "context": "", "from": "backend",
        "createdAt": alice.node.now_text(), "blocks": [], "options": [],
        "answerWith": {"kind": "answer", "target": "r-9"},
    }))
    .unwrap();
    memory.lock().unwrap().asked.push(request);
    passes(&alice, &bob, 1);
    view_is_made_now(&alice, &memory);
    let fresh = timelines(&read_team(&alice, "app").await);
    assert_eq!(agent_of(&fresh, "backend").unwrap().requests.len(), 1);
    stops(&memory);
    assert_by_older_view((&alice, &bob), 0, &["backend", "frontend"], &["r-9"]).await;
}

#[tokio::test]
async fn the_log_says_once_that_an_older_view_is_gone_by_and_names_no_agent() {
    let (alice, memory, bob) = team_read_before(10).await;
    stops(&memory);
    assert_by_older_view((&alice, &bob), 10, &["backend", "frontend"], &[]).await;
    let log = std::fs::read_to_string(alice.data_dir().join("logs/node.jsonl")).unwrap();
    let said: Vec<&str> = log
        .lines()
        .filter(|line| line.contains("its runtime does not answer"))
        .collect();
    assert_eq!(said.len(), 1, "{log}");
    assert!(said[0].contains("team acme/app"), "{}", said[0]);
    assert!(said[0].contains("2026-11-24T12:00:00Z"), "{}", said[0]);
    assert!(!said[0].contains("backend") && !said[0].contains(WORDS));
}
