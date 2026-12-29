//! The node's decision log (`GET /api/decisions`), as far as the inbox acts on it (protocol.md): which request has a
//! decision on its way, and which decision was refused and why. It holds the decisions of every client of the account,
//! so it tells what another device decided, and what this app decided before it was started again.
use serde::Deserialize;

/// The account's recent decisions, newest first.
#[derive(Clone, Debug, Default, Eq, PartialEq, Deserialize)]
pub struct DecisionLog {
    entries: Vec<LoggedDecision>,
}

/// One decision of the log: the team, the kind and target of its envelope, and how far it got.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
pub struct LoggedDecision {
    /// The id of the decision's envelope.
    pub id: String,
    pub org: String,
    pub team: String,
    pub kind: String,
    pub target: String,
    /// The option picked; the node leaves it out when words were sent alone.
    #[serde(default)]
    pub choice: Option<String>,
    pub state: LoggedState,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LoggedState {
    /// The node holds it and the team has not taken it yet.
    Queued,
    /// The team's node or runtime refused it; it is not sent again.
    Refused { message: String },
    /// The team has it (`applied`, `delivered`), or the node says something this app does not know.
    #[serde(other)]
    Settled,
}

impl DecisionLog {
    /// The newest decision of the account that answers a team's request, if the log still holds one. A request says by
    /// its `answerWith` which `kind` and `target` its envelope has (protocol.md): the target of a judgement is a work
    /// item, not the request's id, and a priority set on that item answers no request. On a request that lists options,
    /// words sent with none of them picked are a comment, which decides nothing and is passed over.
    pub fn latest(
        &self,
        org: &str,
        team: &str,
        kind: &str,
        target: &str,
        has_options: bool,
    ) -> Option<&LoggedState> {
        self.entries
            .iter()
            .find(|entry| {
                entry.org == org
                    && entry.team == team
                    && entry.kind == kind
                    && entry.target == target
                    && !(has_options && entry.kind == "answer" && entry.choice.is_none())
            })
            .map(|entry| &entry.state)
    }

    /// How far the envelope `id` got, if the log holds it.
    pub fn state_of(&self, id: &str) -> Option<&LoggedState> {
        self.entries
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| &entry.state)
    }
}
