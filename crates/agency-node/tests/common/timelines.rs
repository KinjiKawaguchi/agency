//! A team's timelines as the tests of reading them keep them, change who may be in them, and read them.
use super::talk::{agent, Memory};
use super::{get, id, Running};
use agency_adapters::files::DataDir;
use agency_adapters::peers::read_headers;
use agency_core::ports::TimelineStore;
use agency_core::read_auth::sign_read;
use agency_core::timeline::TimelineRecord;
use agency_proto::clock;
use agency_proto::org_units::Agent;
use agency_proto::timeline::{TimelineBatch, Timelines};
use agency_proto::view::{PersonKind, PersonStatus};
use agency_proto::Id;
use reqwest::{Client, StatusCode};
use serde_json::json;

pub const FED: &str = "/fed/v1/teams/acme/app/timelines";

pub fn client_route(team: &str) -> String {
    format!("/api/orgs/acme/teams/{team}/timelines")
}

/// Keeps one step titled `title` for `name` of acme/`team` on the node.
pub fn keep(running: &Running, team: &str, name: &str, title: &str) {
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

pub fn human(name: &str) -> PersonStatus {
    PersonStatus {
        kind: PersonKind::Human,
        talk_with: None,
        ..agent(name)
    }
}

pub fn sees(memory: &Memory, people: Vec<PersonStatus>) {
    memory.lock().unwrap().people = people;
}

/// Maps `name` to `who` in the `people` of acme/app, or takes it out of them.
pub fn maps(running: &Running, name: &str, who: Option<&str>) {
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
pub fn lists_agent(running: &Running, who: &str) {
    let mut signed = running.node.store().load_org(&id("acme")).unwrap().unwrap();
    let mut agents = signed.body.agents().to_vec();
    agents.push(Agent::new(id(who), "Planner", None));
    signed.body = signed.body.with_agents(agents);
    running.replace_kept_version(&signed);
}

pub async fn read_team(running: &Running, team: &str) -> (StatusCode, String) {
    let response = get(running, &client_route(team)).send().await.unwrap();
    (response.status(), response.text().await.unwrap())
}

/// A federation read of alice's team by `reader`, signed for `signed`, sent to `sent`.
pub async fn federated(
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
pub fn named(answer: &(StatusCode, String)) -> Vec<String> {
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
pub fn assert_only(answer: &(StatusCode, String), names: &[&str], hidden: &[&str]) {
    assert_eq!(named(answer), names, "{}", answer.1);
    for one in hidden {
        assert!(!answer.1.contains(one), "{one}: {}", answer.1);
    }
}
