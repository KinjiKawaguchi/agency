//! Reading a team's timelines (agency#5614; docs/protocol.md, "Timeline", "Who reads it"): who may read, and who is
//! in the answer. A reader is given only names that are agents in the team's view at the time of the read, and that
//! `people` does not map to a member. What is kept is written straight to the store, as an older node, a local
//! process or an agent that has changed since may have left it, so that no test leans on what the intake refuses.
mod common;

use agency_adapters::files::DataDir;
use agency_adapters::memory::AgentMessageGate;
use agency_adapters::peers::read_headers;
use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::invites::{invite, join};
use agency_core::orgs;
use agency_core::ports::TimelineStore;
use agency_core::read_auth::sign_read;
use agency_core::timeline::TimelineRecord;
use agency_proto::clock;
use agency_proto::org::TeamPlace;
use agency_proto::org_units::Agent;
use agency_proto::timeline::{AgentTimeline, StepRequest, TimelineBatch, Timelines};
use agency_proto::view::{PersonKind, PersonStatus};
use agency_proto::{Id, Role};
use common::talk::{agent, Memory};
use common::{alice, get, id, joined_bob, memory_runtime, node, Running};
use reqwest::{Client, StatusCode};
use serde_json::json;

const FED: &str = "/fed/v1/teams/acme/app/timelines";
const FED_ROUTE: &str = "/fed/v1/teams/{org}/{team}/timelines";

fn client_route(team: &str) -> String {
    format!("/api/orgs/acme/teams/{team}/timelines")
}

/// Keeps one step titled `title` for `name` of acme/`team` on the node.
fn keep(running: &Running, team: &str, name: &str, title: &str) {
    let now = running.node.now();
    let batch: TimelineBatch = serde_json::from_value(json!({"session": "s1", "changes": [
        {"seq": 1, "at": clock::format(now), "op": "add", "step": {"id": "t1", "title": title}},
    ]}))
    .unwrap();
    let record = TimelineRecord::default().receive(&batch, now, |_| false);
    DataDir::new(running.data_dir())
        .save_timeline(&id("acme"), &id(team), name, &record)
        .unwrap();
}

fn human(name: &str) -> PersonStatus {
    PersonStatus {
        kind: PersonKind::Human,
        talk_with: None,
        ..agent(name)
    }
}

fn sees(memory: &Memory, people: Vec<PersonStatus>) {
    memory.lock().unwrap().people = people;
}

/// Maps `name` to `who` in the `people` of acme/app, or takes it out of them.
fn maps(running: &Running, name: &str, who: Option<&str>) {
    running
        .node
        .update_config(|config| {
            let people = &mut config.teams[0].people;
            match who {
                Some(who) => people.insert(name.into(), id(who)),
                None => people.remove(name),
            };
        })
        .unwrap();
}

/// The org's definition lists the agent `who`.
fn lists_agent(running: &Running, who: &str) {
    let mut signed = running.node.store().load_org(&id("acme")).unwrap().unwrap();
    let mut agents = signed.body.agents().to_vec();
    agents.push(Agent::new(id(who), "Planner", None));
    signed.body = signed.body.with_agents(agents);
    running.replace_kept_version(&signed);
}

async fn read_team(running: &Running, team: &str) -> (StatusCode, String) {
    let response = get(running, &client_route(team)).send().await.unwrap();
    (response.status(), response.text().await.unwrap())
}

/// A federation read of alice's team by `reader`, signed for `signed`, sent to `sent`.
async fn federated(
    alice: &Running,
    reader: &Running,
    account: &Id,
    signed: &str,
    sent: &str,
) -> (StatusCode, String) {
    // A second before the node's own reads: under the tests' fixed clock the same read signed at the same instant
    // would be its replay.
    let at = reader.node.now() - clock::Duration::seconds(1);
    let auth = sign_read(reader.node.key(), account, "GET", signed, at);
    let mut request = Client::new().get(format!("{}{sent}", alice.url()));
    for (name, value) in read_headers(&auth) {
        request = request.header(name, value);
    }
    let response = request.send().await.unwrap();
    (response.status(), response.text().await.unwrap())
}

/// The names of an answer that have a step. An agent with nothing kept may be left out of the answer or stand in it
/// with no step: that is for 2c to choose, and no test here depends on it.
fn named(answer: &(StatusCode, String)) -> Vec<String> {
    assert_eq!(answer.0, StatusCode::OK, "{}", answer.1);
    let timelines: Timelines = serde_json::from_str(&answer.1).unwrap();
    let mut names: Vec<String> = timelines
        .agents
        .into_iter()
        .filter(|agent| !agent.steps.is_empty())
        .map(|agent| agent.name)
        .collect();
    names.sort_unstable();
    names
}

/// Asserts that only `names` have steps, and that the answer holds `hidden` nowhere, a name with no step included.
fn assert_only(answer: &(StatusCode, String), names: &[&str], hidden: &[&str]) {
    assert_eq!(named(answer), names, "{}", answer.1);
    for one in hidden {
        assert!(!answer.1.contains(one), "{one}: {}", answer.1);
    }
}

#[tokio::test]
async fn a_name_that_is_not_in_the_teams_view_is_not_given() {
    let (alice, memory) = alice().await;
    sees(&memory, vec![agent("backend")]);
    keep(&alice, "app", "backend", "Read the code");
    keep(&alice, "app", "gone", "Words of one that left");
    let answer = read_team(&alice, "app").await;
    assert_only(&answer, &["backend"], &["gone", "Words of one that left"]);
}

#[tokio::test]
async fn a_name_the_view_shows_as_a_person_is_not_given() {
    let (alice, memory) = alice().await;
    sees(&memory, vec![agent("backend"), human("carol-here")]);
    keep(&alice, "app", "backend", "Read the code");
    keep(&alice, "app", "carol-here", "Words under a person");
    let answer = read_team(&alice, "app").await;
    assert_only(
        &answer,
        &["backend"],
        &["carol-here", "Words under a person"],
    );
}

#[tokio::test]
async fn a_name_the_view_shows_both_as_a_person_and_as_an_agent_is_not_given() {
    let (alice, memory) = alice().await;
    keep(&alice, "app", "both", "Words of nobody certain");
    for people in [
        vec![agent("both"), human("both")],
        vec![human("both"), agent("both")],
    ] {
        sees(&memory, people);
        // An answer or a refusal of such a view: either way without the words.
        let (_, text) = read_team(&alice, "app").await;
        assert!(!text.contains("Words of nobody certain"), "{text}");
    }
}

#[tokio::test]
async fn a_name_mapped_to_a_member_is_not_given_though_the_runtime_calls_it_an_agent() {
    let (alice, memory) = alice().await;
    let _bob = joined_bob(&alice).await;
    sees(&memory, ["backend", "reviewer", "swe-1"].map(agent).into());
    maps(&alice, "reviewer", Some("bob"));
    maps(&alice, "swe-1", Some("alice"));
    keep(&alice, "app", "backend", "Read the code");
    keep(&alice, "app", "reviewer", "Words under bob");
    keep(&alice, "app", "swe-1", "Words under alice");
    let answer = read_team(&alice, "app").await;
    assert_only(
        &answer,
        &["backend"],
        &["reviewer", "swe-1", "Words under bob", "Words under alice"],
    );
}

#[tokio::test]
async fn a_name_mapped_to_an_agent_of_the_org_is_given() {
    let (alice, memory) = alice().await;
    sees(&memory, vec![agent("planner")]);
    lists_agent(&alice, "planner-agent");
    maps(&alice, "planner", Some("planner-agent"));
    keep(&alice, "app", "planner", "Plan the work");
    assert_only(&read_team(&alice, "app").await, &["planner"], &[]);
}

#[tokio::test]
async fn a_name_mapped_to_an_id_the_org_does_not_have_is_not_given() {
    let (alice, memory) = alice().await;
    sees(&memory, ["backend", "ghost"].map(agent).into());
    maps(&alice, "ghost", Some("ghost-agent"));
    keep(&alice, "app", "backend", "Read the code");
    keep(&alice, "app", "ghost", "Words of an unknown id");
    let answer = read_team(&alice, "app").await;
    assert_only(&answer, &["backend"], &["ghost", "Words of an unknown id"]);
}

#[tokio::test]
async fn each_read_goes_by_the_view_and_the_map_of_that_moment() {
    let (alice, memory) = alice().await;
    let _bob = joined_bob(&alice).await;
    let words = "Words of backend";
    keep(&alice, "app", "backend", words);

    sees(&memory, vec![agent("backend")]);
    assert_only(&read_team(&alice, "app").await, &["backend"], &[]);
    maps(&alice, "backend", Some("bob"));
    assert_only(&read_team(&alice, "app").await, &[], &[words]);
    maps(&alice, "backend", None);
    assert_only(&read_team(&alice, "app").await, &["backend"], &[]);

    sees(&memory, vec![human("backend")]);
    assert_only(&read_team(&alice, "app").await, &[], &[words]);
    sees(&memory, vec![]);
    assert_only(&read_team(&alice, "app").await, &[], &[words]);
    sees(&memory, vec![agent("backend")]);
    assert_only(&read_team(&alice, "app").await, &["backend"], &[]);
}

#[tokio::test]
async fn a_view_that_cannot_be_read_gives_no_timeline_and_no_empty_answer() {
    let (alice, memory) = alice().await;
    let bob = joined_bob(&alice).await;
    sees(&memory, vec![agent("backend")]);
    keep(&alice, "app", "backend", "Read the code");
    assert_only(&read_team(&alice, "app").await, &["backend"], &[]);

    // A lock left by a thread that panicked: from here on the runtime answers every call with an error.
    let held = memory.clone();
    let panicked = std::thread::spawn(move || {
        let _state = held.lock().unwrap();
        panic!("the runtime fails from here on, as the test wants");
    });
    assert!(panicked.join().is_err());

    for reader in [&alice, &bob] {
        let (status, text) = read_team(reader, "app").await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{text}");
        assert!(!text.contains("Read the code"), "{text}");
    }
}

#[tokio::test]
async fn a_name_is_the_same_only_when_it_is_written_the_same() {
    let (alice, memory) = alice().await;
    let _bob = joined_bob(&alice).await;
    sees(&memory, vec![agent("backend"), agent("Reviewer")]);
    maps(&alice, "reviewer", Some("bob"));
    keep(&alice, "app", "Backend", "Words of another name");
    keep(&alice, "app", "backend ", "Words of a name with a blank");
    keep(&alice, "app", "Reviewer", "Words of an agent");
    let answer = read_team(&alice, "app").await;
    assert_only(
        &answer,
        &["Reviewer"],
        &["Words of another name", "Words of a name with a blank"],
    );
}

#[tokio::test]
async fn a_team_is_read_by_its_own_records_and_its_own_map() {
    let (alice, memory) = alice().await;
    let _bob = joined_bob(&alice).await;
    alice
        .node
        .update_config(|config| {
            let command = RuntimeCommand::of(vec!["/nonexistent".into()]);
            let web = HostedTeam::new(id("acme"), id("web"), id("alice"), command)
                .with_people([("backend".to_owned(), id("bob"))].into());
            config.teams.push(web);
        })
        .unwrap();
    let place = TeamPlace::new(id("web"), "Web", alice.url());
    orgs::add_team(&alice.node, &id("acme"), place).unwrap();
    // Both teams of the stand-in runtime show the same people.
    sees(&memory, vec![agent("backend")]);
    keep(&alice, "app", "backend", "Words in app");
    keep(&alice, "web", "backend", "Words in web");
    assert_only(
        &read_team(&alice, "app").await,
        &["backend"],
        &["Words in web"],
    );
    assert_only(
        &read_team(&alice, "web").await,
        &[],
        &["Words in web", "Words in app"],
    );
}

#[tokio::test]
async fn a_reader_on_another_node_is_given_the_same_names_by_the_teams_node() {
    let (alice, memory) = alice().await;
    let bob = joined_bob(&alice).await;
    sees(
        &memory,
        vec![agent("backend"), agent("reviewer"), human("carol-here")],
    );
    maps(&alice, "reviewer", Some("bob"));
    keep(&alice, "app", "backend", "Read the code");
    keep(&alice, "app", "reviewer", "Words under bob");
    keep(&alice, "app", "carol-here", "Words under a person");
    keep(&alice, "app", "gone", "Words of one that left");
    let hidden = [
        "Words under bob",
        "Words under a person",
        "Words of one that left",
    ];
    // What leaves alice's node, which alone has the map and the view: bob's node must not be what takes them out.
    let sent = federated(&alice, &bob, &id("bob"), FED, FED).await;
    assert_only(&sent, &["backend"], &hidden);
    assert_only(&read_team(&bob, "app").await, &["backend"], &hidden);
}

#[tokio::test]
async fn a_name_mapped_to_a_member_while_the_view_is_read_is_not_given() {
    let (alice, memory) = alice().await;
    let _bob = joined_bob(&alice).await;
    sees(&memory, vec![agent("backend")]);
    keep(&alice, "app", "backend", "Words of backend");
    let gate = AgentMessageGate::default();
    memory.lock().unwrap().view_gate = Some(gate.clone());
    let map_meanwhile = async {
        gate.entered.notified().await;
        maps(&alice, "backend", Some("bob"));
        gate.release.notify_one();
    };
    let (answer, ()) = tokio::join!(read_team(&alice, "app"), map_meanwhile);
    assert_only(&answer, &[], &["Words of backend"]);
}

#[tokio::test]
async fn a_record_that_cannot_be_read_is_said_so_and_the_others_are_given() {
    let (alice, memory) = alice().await;
    sees(
        &memory,
        vec![agent("backend"), agent("frontend"), agent("idle")],
    );
    keep(&alice, "app", "frontend", "Words of frontend");
    keep(&alice, "app", "backend", "Read the code");
    let folder = alice.data_dir().join("timelines/acme/app");
    let broken = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            std::fs::read_to_string(path)
                .unwrap()
                .contains("Read the code")
        })
        .unwrap();
    std::fs::write(broken, "not a record").unwrap();
    // A record with nothing to show: its agent is left out of the answer.
    DataDir::new(alice.data_dir())
        .save_timeline(&id("acme"), &id("app"), "idle", &TimelineRecord::default())
        .unwrap();

    let (status, text) = read_team(&alice, "app").await;

    assert_eq!(status, StatusCode::OK, "{text}");
    let timelines: Timelines = serde_json::from_str(&text).unwrap();
    let given: Vec<(&str, bool, usize)> = timelines
        .agents
        .iter()
        .map(|one| (one.name.as_str(), one.is_unreadable, one.steps.len()))
        .collect();
    assert_eq!(given, [("backend", true, 0), ("frontend", false, 1)]);
}

// Beside the condition: who may read at all, and what a reader's node takes from another one.

/// A request `from` raised now, open for the team's owner.
fn asks(running: &Running, memory: &Memory, request: &str, from: &str) {
    let request = serde_json::from_value(json!({
        "id": request, "kind": "question", "title": "Which one?", "context": "", "from": from,
        "createdAt": clock::format(running.node.now()), "blocks": [], "options": [],
        "answerWith": {"kind": "answer", "target": request},
    }))
    .unwrap();
    memory.lock().unwrap().asked.push(request);
}

#[tokio::test]
async fn an_open_request_is_named_with_the_step_the_agent_was_at() {
    let (alice, memory) = alice().await;
    let bob = joined_bob(&alice).await;
    sees(&memory, vec![agent("backend"), agent("frontend")]);
    let now = alice.node.now();
    let step = json!({"id": "t1", "title": "Read the code", "state": "doing"});
    let change = json!({"seq": 1, "at": clock::format(now), "op": "add", "step": step});
    let batch = json!({"session": "s1", "changes": [change]});
    let batch: TimelineBatch = serde_json::from_value(batch).unwrap();
    let record = TimelineRecord::default().receive(&batch, now, |_| false);
    DataDir::new(alice.data_dir())
        .save_timeline(&id("acme"), &id("app"), "backend", &record)
        .unwrap();
    asks(&alice, &memory, "r-1", "backend");
    asks(&alice, &memory, "r-2", "frontend");
    let expected = [StepRequest {
        id: "r-1".into(),
        step: "s1.t1".into(),
    }];
    for (status, text) in [read_team(&alice, "app").await, read_team(&bob, "app").await] {
        assert_eq!(status, StatusCode::OK, "{text}");
        let timelines: Timelines = serde_json::from_str(&text).unwrap();
        assert_eq!(timelines.agents.len(), 1, "{text}");
        assert_eq!(timelines.agents[0].requests, expected, "{text}");
    }
}

#[tokio::test]
async fn an_answerer_is_given_none_of_a_team_its_own_node_runs() {
    let (alice, _) = alice().await;
    let (runtime, memory) = memory_runtime();
    let carol = node("carol", runtime).await;
    let link = invite(&alice.node, &id("acme"), None, Role::Answerer).unwrap();
    join(&carol.node, &link, |_| true).await.unwrap();
    let place = TeamPlace::new(id("desk"), "Desk", carol.url());
    orgs::add_team(&alice.node, &id("acme"), place).unwrap();
    let latest = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    carol.node.store().save_org(&latest).unwrap();
    carol
        .node
        .update_config(|config| {
            let command = RuntimeCommand::of(vec!["/nonexistent".into()]);
            let desk = HostedTeam::new(id("acme"), id("desk"), id("carol"), command);
            config.teams.push(desk);
        })
        .unwrap();
    sees(&memory, vec![agent("backend")]);
    keep(&carol, "desk", "backend", "Read the code");

    let (status, text) = read_team(&carol, "desk").await;

    assert_eq!(status, StatusCode::FORBIDDEN, "{text}");
    assert!(!text.contains("Read the code"), "{text}");
}

#[tokio::test]
async fn an_answerer_is_given_none_of_it_by_either_node() {
    let (alice, memory) = alice().await;
    sees(&memory, vec![agent("backend")]);
    keep(&alice, "app", "backend", "Read the code");
    let carol = node("carol", memory_runtime().0).await;
    let link = invite(&alice.node, &id("acme"), None, Role::Answerer).unwrap();
    join(&carol.node, &link, |_| true).await.unwrap();
    let sent = federated(&alice, &carol, &id("carol"), FED, FED).await;
    for (status, text) in [sent, read_team(&carol, "app").await] {
        assert_eq!(status, StatusCode::FORBIDDEN, "{text}");
        assert!(!text.contains("Read the code"), "{text}");
    }
}

#[tokio::test]
async fn only_a_member_who_signed_for_this_read_is_answered() {
    let (alice, memory) = alice().await;
    let bob = joined_bob(&alice).await;
    sees(&memory, vec![agent("backend")]);
    keep(&alice, "app", "backend", "Read the code");
    let not_found = (StatusCode::NOT_FOUND, r#"{"error":"not found"}"#.to_owned());

    for signed in [
        "/fed/v1/teams/acme/app/view",
        "/fed/v1/teams/acme/web/timelines",
    ] {
        let answer = federated(&alice, &bob, &id("bob"), signed, FED).await;
        assert_eq!(answer, not_found, "{signed}");
    }
    let unsigned = Client::new()
        .get(format!("{}{FED}", alice.url()))
        .send()
        .await
        .unwrap();
    assert_eq!(unsigned.status(), StatusCode::NOT_FOUND);

    let carol = node("carol", memory_runtime().0).await;
    let answer = federated(&alice, &carol, &id("carol"), FED, FED).await;
    assert_eq!(
        answer, not_found,
        "a non-member does not learn the team exists"
    );
}

/// Keeps for `name` of acme/app 99 steps in `state` with long titles and one step under way, as they were `hours` ago.
fn keep_long(running: &Running, name: &str, state: &str, hours: i64) {
    let then = running.node.now() - clock::Duration::hours(hours);
    let title = "a".repeat(120);
    let steps = (0..99).map(|n| json!({"id": format!("p{n}"), "title": title, "state": state}));
    let under_way = json!({"id": "going", "title": "Still at it", "state": "doing"});
    let changes: Vec<_> = steps
        .chain([under_way])
        .zip(1..)
        .map(
            |(step, seq)| json!({"seq": seq, "at": clock::format(then), "op": "add", "step": step}),
        )
        .collect();
    let batch = json!({"session": "s0", "changes": changes});
    let batch: TimelineBatch = serde_json::from_value(batch).unwrap();
    let record = TimelineRecord::default().receive(&batch, then, |_| false);
    DataDir::new(running.data_dir())
        .save_timeline(&id("acme"), &id("app"), name, &record)
        .unwrap();
}

/// alice's node with `count` agents, each with what `keep_long` keeps, and bob's node that reads it.
async fn a_team_of(count: usize, state: &str, hours: i64) -> (Running, Running) {
    let (alice, memory) = alice().await;
    let bob = joined_bob(&alice).await;
    let names: Vec<String> = (0..count).map(|n| format!("agent{n}")).collect();
    sees(&memory, names.iter().map(|name| agent(name)).collect());
    for name in &names {
        keep_long(&alice, name, state, hours);
    }
    (alice, bob)
}

/// The answer to a read of acme/app, and how many hours before it was made it reaches back.
fn reach(answer: &(StatusCode, String)) -> (Timelines, i64) {
    assert_eq!(answer.0, StatusCode::OK, "{:.300}", answer.1);
    let timelines: Timelines = serde_json::from_str(&answer.1).unwrap();
    let time = |at: &str| clock::parse(at).unwrap();
    let reached = time(timelines.generated_at.as_str()) - time(timelines.since.as_str());
    (timelines, reached.whole_hours())
}

#[tokio::test]
async fn an_answer_holds_a_whole_day_while_it_is_short_enough() {
    let (alice, bob) = a_team_of(1, "done", 13).await;
    for answer in [read_team(&alice, "app").await, read_team(&bob, "app").await] {
        let (timelines, hours) = reach(&answer);
        assert_eq!(hours, 24);
        assert_eq!(timelines.agents[0].steps.len(), 100);
    }
}

#[tokio::test]
async fn an_answer_too_long_for_another_node_reaches_back_less_and_keeps_what_is_not_finished() {
    // More than the 2 MiB a node reads of another node's answer.
    let (alice, bob) = a_team_of(100, "done", 13).await;
    for answer in [read_team(&alice, "app").await, read_team(&bob, "app").await] {
        let (timelines, hours) = reach(&answer);
        assert_eq!(hours, 12);
        assert_eq!(timelines.agents.len(), 100);
        assert!(timelines.agents.iter().all(|one| one.steps.len() == 1));
    }
}

#[tokio::test]
async fn unfinished_work_longer_than_an_answer_is_said_to_be_unavailable() {
    let (alice, bob) = a_team_of(100, "todo", 1).await;
    for (status, text) in [read_team(&alice, "app").await, read_team(&bob, "app").await] {
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{text:.300}");
    }
}

#[tokio::test]
async fn a_refusal_of_the_teams_node_is_passed_on() {
    let (alice, _memory) = alice().await;
    let bob = joined_bob(&alice).await;
    let refusing = lying_node(StatusCode::FORBIDDEN).await;
    let place = TeamPlace::new(id("ext"), "ext", refusing);
    orgs::add_team(&alice.node, &id("acme"), place).unwrap();
    let latest = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    bob.node.store().save_org(&latest).unwrap();

    let (status, text) = read_team(&bob, "ext").await;

    assert_eq!(status, StatusCode::FORBIDDEN, "{text}");
}

/// A node that answers every read of timelines with `answer`.
async fn lying_node<T>(answer: T) -> String
where
    T: axum::response::IntoResponse + Clone + Send + Sync + 'static,
{
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let app = axum::Router::new().route(
        FED_ROUTE,
        axum::routing::get(move || {
            let answer = answer.clone();
            async move { answer }
        }),
    );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

#[tokio::test]
async fn an_answer_of_another_node_that_is_not_valid_is_not_passed_on() {
    let (alice, _memory) = alice().await;
    let bob = joined_bob(&alice).await;
    let sample = |team: &str| -> Timelines {
        let text = include_str!("../../../testdata/timelines.sample.json");
        Timelines {
            team: id(team),
            ..serde_json::from_str(text).unwrap()
        }
    };
    let twice = |team: &str| -> Timelines {
        let one = sample(team);
        let agents: Vec<AgentTimeline> = [one.agents.clone(), one.agents.clone()].concat();
        Timelines { agents, ..one }
    };
    let long = |team: &str| -> Timelines {
        let mut one = sample(team);
        one.agents[0].steps[0].title = Some("x".repeat(100_000));
        one
    };
    for (case, team, answer, is_valid) in [
        ("as the spec has it", "ext0", sample("ext0"), true),
        ("another team", "ext1", sample("other"), false),
        ("a name twice", "ext2", twice("ext2"), false),
        ("a title past its length", "ext3", long("ext3"), false),
    ] {
        let place = TeamPlace::new(id(team), "ext", lying_node(axum::Json(answer)).await);
        orgs::add_team(&alice.node, &id("acme"), place).unwrap();
        let latest = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
        bob.node.store().save_org(&latest).unwrap();
        let (status, text) = read_team(&bob, team).await;
        let expected = match is_valid {
            true => StatusCode::OK,
            false => StatusCode::SERVICE_UNAVAILABLE,
        };
        assert_eq!(status, expected, "{case}: {:.300}", text);
    }
}
