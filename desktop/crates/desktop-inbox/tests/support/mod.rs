#![allow(dead_code)]
use desktop_client::{
    ClientIdentity, ReadClient, ReadResponse, ReadRoute, ReadTransport, Result,
    inbox::{InboxSnapshot, RootChange},
};
use desktop_inbox::{AccountKey, Inbox};
use serde_json::{Value, json};

pub fn fixture(name: &str) -> Value {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../testdata/client");
    serde_json::from_slice(&std::fs::read(root.join(name)).unwrap()).unwrap()
}

pub fn overlay(value: &Value, fields: Value) -> Value {
    Value::Object(
        value
            .as_object()
            .unwrap()
            .iter()
            .chain(fields.as_object().unwrap().iter())
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
    )
}

pub fn account() -> AccountKey {
    AccountKey::new("https://home.example.com", "alice").unwrap()
}

pub fn post(text: &str, by: Option<&str>) -> Value {
    let base = json!({"from":"owner", "text":text, "at":"2026-01-02T00:00:00Z"});
    match by {
        Some(by) => overlay(&base, json!({"by":by})),
        None => base,
    }
}

pub fn team(org: &str, team: &str, title: &str, posts: Vec<Value>) -> Value {
    let source = fixture("team-snapshot-local.json");
    let request = overlay(
        &source["view"]["requests"][0],
        json!({"title":title, "thread":posts}),
    );
    overlay(
        &source,
        json!({
            "mine":["r-1"],
            "view":overlay(&source["view"], json!({
                "org":org, "team":team, "label":"Shared team",
                "requests":[request],
                "people":source["view"]["people"].as_array().unwrap().iter().cloned()
                    .chain([json!({"id":"lead", "label":"Shared author"})]).collect::<Vec<_>>()
            }))
        }),
    )
}

pub fn me_for(teams: &[Value]) -> Value {
    let orgs: std::collections::BTreeSet<_> = teams
        .iter()
        .map(|t| t["view"]["org"].as_str().unwrap())
        .collect();
    overlay(
        &fixture("me.json"),
        json!({"orgs":orgs.into_iter().map(|org| json!({
        "id":org, "label":"Shared org", "teams":teams.iter()
            .filter(|t| t["view"]["org"] == org)
            .map(|t| json!({"id":t["view"]["team"], "label":"Shared team"})).collect::<Vec<_>>()
    })).collect::<Vec<_>>()}),
    )
}

pub fn read(me: Value, teams: Vec<Value>) -> Result<InboxSnapshot> {
    read_with_log(me, teams, Ok(json!({"entries": []})))
}

/// The same read, from a node whose decision log answers as `log` says.
pub fn read_with_log(me: Value, teams: Vec<Value>, log: Result<Value>) -> Result<InboxSnapshot> {
    struct Fixtures {
        me: Value,
        teams: Vec<Value>,
        log: Result<Value>,
    }
    impl ReadTransport for Fixtures {
        fn get(&self, route: &ReadRoute, _: &ClientIdentity) -> Result<ReadResponse> {
            let body = match route {
                // A node that gives requests their explanation.
                ReadRoute::About => json!({"capabilities": ["richRequests"]}),
                ReadRoute::Me => self.me.clone(),
                ReadRoute::TeamView { org, team } => self
                    .teams
                    .iter()
                    .find(|t| t["view"]["org"] == *org && t["view"]["team"] == *team)
                    .cloned()
                    .ok_or(desktop_client::Error::Transport)?,
                ReadRoute::Decisions => self.log.clone()?,
                ReadRoute::Conversations | ReadRoute::Conversation { .. } | ReadRoute::Devices => {
                    return Err(desktop_client::Error::Transport);
                }
            };
            Ok(ReadResponse {
                status: 200,
                body: serde_json::to_vec(&body).unwrap(),
            })
        }
    }
    ReadClient::new(
        Fixtures { me, teams, log },
        ClientIdentity::current("0.1.0", None).unwrap(),
    )
    .inbox()
}

pub fn snapshot(teams: Vec<Value>) -> InboxSnapshot {
    read(me_for(&teams), teams).unwrap()
}

pub fn loaded(teams: Vec<Value>) -> Inbox {
    complete(&Inbox::new(account()), snapshot(teams))
}

pub fn complete(inbox: &Inbox, snapshot: InboxSnapshot) -> Inbox {
    let (loading, refresh) = inbox.begin_refresh();
    loading.finish_refresh(&refresh, Ok(snapshot), root_title)
}

pub fn root_title(change: &RootChange) -> String {
    format!("Signature {}", change.id)
}
