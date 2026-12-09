#![allow(dead_code)]

pub mod flow;
pub mod server;

use desktop_client::{
    ClientIdentity, Error, ReadClient, ReadResponse, ReadRoute, ReadTransport, Result,
    WriteResponse, WriteRoute, WriteTransport,
};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

pub const ABOUT: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../testdata/about.sample.json"
));
pub const ME: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../testdata/client/me.json"
));
pub const MEMBER: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../testdata/client/me-member.json"
));
pub const ROOT_CHANGES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../testdata/client/me-root-changes.json"
));
pub const LOCAL: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../testdata/client/team-snapshot-local.json"
));
pub const REPLICA: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../testdata/client/team-snapshot-replica.json"
));
pub const TEAM_PATH: &str = "/api/orgs/acme/teams/app/view";

type Calls = Arc<Mutex<Vec<(String, String)>>>;
type Posts = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

#[derive(Clone)]
pub struct FixtureTransport {
    responses: BTreeMap<String, (u16, Vec<u8>)>,
    waits: BTreeMap<String, String>,
    errors: BTreeMap<String, Error>,
    calls: Calls,
    posts: Posts,
}

impl FixtureTransport {
    pub fn new() -> Self {
        Self {
            responses: [("/api/about", ABOUT), ("/api/me", ME), (TEAM_PATH, LOCAL)]
                .into_iter()
                .map(|(path, body)| (path.to_owned(), (200, body.as_bytes().to_vec())))
                .collect(),
            waits: BTreeMap::new(),
            errors: BTreeMap::new(),
            calls: Arc::new(Mutex::new(Vec::new())),
            posts: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn with(self, path: &str, status: u16, body: impl AsRef<[u8]>) -> Self {
        Self {
            responses: self
                .responses
                .into_iter()
                .chain([(path.to_owned(), (status, body.as_ref().to_vec()))])
                .collect(),
            waits: self.waits,
            errors: self.errors,
            calls: self.calls,
            posts: self.posts,
        }
    }

    /// The `Retry-After` the node gives with its answer to `path`, as it is written.
    pub fn waiting(self, path: &str, retry_after: &str) -> Self {
        Self {
            waits: self
                .waits
                .into_iter()
                .chain([(path.to_owned(), retry_after.to_owned())])
                .collect(),
            ..self
        }
    }

    /// The transport fails with `error` for `path`, before the node answers.
    pub fn failing(self, path: &str, error: Error) -> Self {
        Self {
            errors: self
                .errors
                .into_iter()
                .chain([(path.to_owned(), error)])
                .collect(),
            ..self
        }
    }

    /// What was posted, in order: the path and the bytes.
    pub fn posts(&self) -> Vec<(String, Vec<u8>)> {
        self.posts.lock().unwrap().clone()
    }

    pub fn client(&self) -> ReadClient<Self> {
        ReadClient::new(
            self.clone(),
            ClientIdentity::current("0.1.0", Some(7)).unwrap(),
        )
    }

    pub fn calls(&self) -> Vec<(String, String)> {
        self.calls.lock().unwrap().clone()
    }
}

impl ReadTransport for FixtureTransport {
    fn get(&self, route: &ReadRoute, identity: &ClientIdentity) -> Result<ReadResponse> {
        let path = route.path()?;
        self.calls
            .lock()
            .unwrap()
            .push((path.clone(), identity.header()));
        if let Some(error) = self.errors.get(&path) {
            return Err(*error);
        }
        let (status, body) = self.responses.get(&path).ok_or(Error::Transport)?;
        Ok(ReadResponse {
            status: *status,
            body: body.clone(),
        })
    }
}

impl WriteTransport for FixtureTransport {
    fn post(
        &self,
        route: &WriteRoute,
        body: &[u8],
        identity: &ClientIdentity,
    ) -> Result<WriteResponse> {
        let path = route.path()?;
        self.calls
            .lock()
            .unwrap()
            .push((path.clone(), identity.header()));
        self.posts
            .lock()
            .unwrap()
            .push((path.clone(), body.to_vec()));
        if let Some(error) = self.errors.get(&path) {
            return Err(*error);
        }
        let (status, answer) = self.responses.get(&path).ok_or(Error::Transport)?;
        Ok(WriteResponse {
            status: *status,
            body: answer.clone(),
            retry_after: self.waits.get(&path).cloned(),
        })
    }
}

pub fn changed(source: &str, edit: impl FnOnce(&mut serde_json::Value)) -> String {
    let mut value = serde_json::from_str(source).unwrap();
    edit(&mut value);
    serde_json::to_string(&value).unwrap()
}

pub const CONVERSATION_LIST: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../testdata/conversation-list.sample.json"
));
pub const CONVERSATION: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../testdata/conversation.client.sample.json"
));
pub const CONVERSATION_STOPPED: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../testdata/conversation.stopped.sample.json"
));
pub const CONVERSATION_PATH: &str = "/api/orgs/acme/teams/app/conversations/lead";
