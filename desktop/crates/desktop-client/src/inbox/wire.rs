use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct Account {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Org {
    pub id: String,
    pub label: String,
    pub teams: Vec<Team>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Team {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RootChange {
    pub id: String,
    pub org: String,
    pub kind: String,
    pub what: String,
    pub received_at: String,
    pub member: String,
    pub label: Option<String>,
    pub device: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TeamView {
    pub org: String,
    pub team: String,
    pub label: String,
    pub requests: Vec<Request>,
    pub people: Vec<Person>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Person {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub context: String,
    pub from: String,
    pub created_at: String,
    pub options: Vec<RequestOption>,
    pub answer_with: AnswerWith,
    pub blocks: Vec<String>,
    pub waiting: Option<String>,
    pub thread: Option<Vec<Post>>,
    pub document: Option<String>,
    /// The structured explanation (protocol.md, "Rich requests"), as the node gave it and made printable: it is read
    /// part by part where it is drawn, so that a part this app cannot read never fails the team's read.
    pub explanation: Option<serde_json::Value>,
}

impl Request {
    pub fn waits_for_owner(&self) -> bool {
        self.waiting
            .as_deref()
            .is_none_or(|waiting| waiting == "owner")
    }

    pub fn is_known_kind(&self) -> bool {
        matches!(
            self.kind.as_str(),
            "question" | "proposal" | "pendingDecision"
        )
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestOption {
    pub key: String,
    pub text: String,
    pub is_recommended: bool,
    pub detail: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct AnswerWith {
    pub kind: String,
    pub target: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Post {
    pub from: String,
    pub text: String,
    pub at: String,
    pub by: Option<String>,
    pub choice: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SourceKind {
    Local,
    Replica,
    Unknown,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotSource {
    pub kind: String,
    pub fetched_at: Option<String>,
    pub tried_at: Option<String>,
    pub error: Option<String>,
}

impl SnapshotSource {
    pub fn known_kind(&self) -> SourceKind {
        match self.kind.as_str() {
            "local" => SourceKind::Local,
            "replica" => SourceKind::Replica,
            _ => SourceKind::Unknown,
        }
    }
}
