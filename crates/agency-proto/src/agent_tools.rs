//! What an agent of a team this node runs asks of the node through `agency mcp` (agency#1167): a request to file, a
//! reply in the thread of its own request, and an answer to a message the team's owner wrote to it. The node checks
//! each and hands it to the team's runtime with the optional ops `ask`, `reply` and `talkReply` of agency-runtime/1
//! (docs/protocol.md, "Agents' tools"); the limits here are the runtime's, so a refusal comes before any runtime run.
use crate::evaluation::{is_repository, is_repository_part};
use crate::explanation::Explanation;
use crate::ids::{EnvelopeId, Id};
use crate::org::{has_hidden, hidden_in};
use crate::view::Request;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The optional operation names in `Describe::ops`.
pub const ASK_OP: &str = "ask";
pub const REPLY_OP: &str = "reply";
pub const TALK_REPLY_OP: &str = "talkReply";
pub const CLOSE_OP: &str = "close";
pub const MOVE_TICKET_OP: &str = "moveTicket";

/// The limits of what an agent writes, in characters (the harness's, as `scrum request add` has them).
pub mod limits {
    pub const TITLE: usize = 200;
    pub const CONTEXT: usize = 4_000;
    pub const DOCUMENT: usize = 40_000;
    pub const OPTIONS: usize = 8;
    /// A proposal offers at least this many options.
    pub const PROPOSAL_OPTIONS: usize = 2;
    pub const KEY: usize = 20;
    pub const OPTION_TEXT: usize = 300;
    pub const DETAIL: usize = 2_000;
    pub const BLOCKS: usize = 20;
    pub const BLOCK: usize = 80;
    /// A reply in a request's thread, and an answer to a message.
    pub const TEXT: usize = 4_000;
    /// A participant's name, as a view's names are.
    pub const NAME: usize = 200;
    /// An agent's requests that wait for an answer at once: one more `ask` is refused (429) until one is
    /// answered, so that an agent that asks in a loop cannot fill the owner's inbox and phone.
    pub const WAITING_REQUESTS: usize = 20;
    /// The held answers one message takes (agency#1544): a held answer is no answer, so the agent may write it again
    /// without the secret; after this many the message takes no more answers, so that an agent cannot loop.
    pub const HELD_ANSWERS: usize = 3;
}

/// What an agent asks: a question, or a proposal with options to choose from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AskKind {
    Question,
    Proposal,
}

/// One option of a proposal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct AskOption {
    pub key: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_recommended: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// A request an agent files. `to` is a name of the team's `people`, or absent (or `owner`) for the team's owner. It
/// takes unknown fields, since the `ask` op carries it flattened beside `from`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct Ask {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    pub kind: AskKind,
    pub title: String,
    #[serde(default)]
    pub context: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document: Option<String>,
    #[serde(default)]
    pub options: Vec<AskOption>,
    /// The work item the request is about, as `<repo>#<number>` (`is_issue_label`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue: Option<String>,
    /// The participants and work items that wait for the answer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<String>,
    /// What a reader with no context needs to decide, as `Request.explanation` has it (capability `richRequests`).
    /// It is kept as written here and read strictly by `Ask::explanation`: a lenient read would drop a part of a type
    /// this release does not know, and an agent that wrote one must be told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<Explanation>")]
    pub explanation: Option<serde_json::Value>,
}

/// The answer of `ask`: the id of the request as the team's view shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Asked {
    pub id: String,
}

/// A reply in the thread of one of the agent's own requests. The turn goes back to the request's addressee.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct AgentReply {
    pub request: String,
    pub text: String,
}

/// The agent's closing of one of its own requests, once it has acted on the answer: only an answered request (on the
/// team's turn) closes. `note` says in one line or a few what was done; a runtime reads a blank one as none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct AgentClose {
    pub request: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// An answer to a message a member wrote to the agent: `in_reply_to` is the message's id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct AgentTalkReply {
    pub in_reply_to: EnvelopeId,
    pub text: String,
}

/// The agent's move of a ticket of its team's board to another status (agency#4632): `ticket` is the ticket's `ref`, as
/// the board's tickets give it. Only the agent the root delegated the team's unit to, or whose delegation's reach holds the team's unit, moves one, and only a ticket the runtime gives
/// a `moveWith` for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct AgentMoveTicket {
    pub ticket: String,
    pub status: crate::view::WorkStatus,
}

/// The answer of `talkReply`: `held` when the reply looked as if it held a secret, so its text was not kept.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, optional_fields)]
pub struct TalkReplied {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held: bool,
}

/// A message a member wrote to the agent, which the node handed to the runtime.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AgentMessage {
    pub id: EnvelopeId,
    pub member: Id,
    pub at: String,
    pub text: String,
    /// Whether the agent answered it already, by a reply in the conversation.
    pub is_answered: bool,
}

/// What `my_requests` answers: the agent's own requests, open or answered, with their threads, and the messages
/// members wrote to it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AgentInbox {
    pub requests: Vec<Request>,
    pub messages: Vec<AgentMessage>,
    /// A hold on an authored request, by request id. Null means no time was chosen.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    #[ts(
        as = "Option<std::collections::BTreeMap<String, Option<crate::Timestamp>>>",
        optional
    )]
    pub held_until: std::collections::BTreeMap<String, Option<crate::Timestamp>>,
}

fn within(what: &str, text: &str, limit: usize) -> Result<(), String> {
    if text.chars().count() > limit {
        return Err(format!("{what} is longer than {limit} characters"));
    }
    Ok(())
}

/// One line: at most `limit` characters and no hidden or control character.
fn line(what: &str, text: &str, limit: usize) -> Result<(), String> {
    within(what, text, limit)?;
    if has_hidden(text) {
        return Err(format!("{what} holds a hidden or control character"));
    }
    Ok(())
}

/// Text of several lines: line breaks and tabs, and no other hidden or control character.
fn text(what: &str, text: &str, limit: usize) -> Result<(), String> {
    within(what, text, limit)?;
    if hidden_in(text).iter().any(|c| !matches!(c, '\n' | '\t')) {
        return Err(format!("{what} holds a hidden or control character"));
    }
    Ok(())
}

/// `<repo>#<number>`: a repository (`name` or `owner/name`, by the rule of every repository name: see
/// `is_repository`) and an issue number, as the harness labels a work item.
pub fn is_issue_label(text: &str) -> bool {
    let Some((repo, number)) = text.split_once('#') else {
        return false;
    };
    let is_repo = if repo.contains('/') {
        is_repository(repo)
    } else {
        is_repository_part(repo)
    };
    is_repo && !number.is_empty() && number.chars().all(|c| c.is_ascii_digit())
}

fn not_empty(what: &str, text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err(format!("{what} is empty"));
    }
    Ok(())
}

/// A participant's name: what `from` and `to` carry.
pub fn check_name(what: &str, name: &str) -> Result<(), String> {
    not_empty(what, name)?;
    line(what, name, limits::NAME)
}

impl AskOption {
    fn check(&self) -> Result<(), String> {
        not_empty("an option's key", &self.key)?;
        line("an option's key", &self.key, limits::KEY)?;
        not_empty("an option's text", &self.text)?;
        line("an option's text", &self.text, limits::OPTION_TEXT)?;
        match &self.detail {
            Some(detail) => text("an option's detail", detail, limits::DETAIL),
            None => Ok(()),
        }
    }
}

impl Ask {
    /// The explanation as written, read strictly: a shape that does not parse, or a part of a type that is not one of
    /// the catalog, is refused with what is wrong, so that the agent can write it again.
    pub fn explanation(&self) -> Result<Option<Explanation>, String> {
        self.explanation
            .as_ref()
            .map(Explanation::from_value_strictly)
            .transpose()
    }

    /// The request as the runtime is given it, once `check` passes: the explanation written out again from what was
    /// read (so nothing unchecked goes on), and the `context` filled from it when it is empty
    /// (`Explanation::plain_text`), so that the team's runtime keeps a `context` that begins with the summary.
    pub fn settled(mut self) -> Result<Self, String> {
        self.check()?;
        if let Some(explanation) = self.explanation()? {
            if self.context.is_empty() {
                self.context = explanation.plain_text(limits::CONTEXT);
            }
            self.explanation = Some(
                serde_json::to_value(&explanation)
                    .map_err(|error| format!("the explanation does not encode: {error}"))?,
            );
        }
        Ok(self)
    }

    /// Within the runtime's limits, with no hidden character, and a proposal with options of distinct keys.
    pub fn check(&self) -> Result<(), String> {
        if let Some(to) = &self.to {
            check_name("to", to)?;
        }
        not_empty("the title", &self.title)?;
        line("the title", &self.title, limits::TITLE)?;
        text("the context", &self.context, limits::CONTEXT)?;
        if let Some(document) = &self.document {
            text("the document", document, limits::DOCUMENT)?;
        }
        if self.options.len() > limits::OPTIONS {
            return Err(format!("more than {} options", limits::OPTIONS));
        }
        if self.kind == AskKind::Proposal && self.options.len() < limits::PROPOSAL_OPTIONS {
            return Err(format!(
                "a proposal offers at least {} options",
                limits::PROPOSAL_OPTIONS
            ));
        }
        self.options.iter().try_for_each(AskOption::check)?;
        let keys: std::collections::HashSet<&str> =
            self.options.iter().map(|one| one.key.as_str()).collect();
        if keys.len() != self.options.len() {
            return Err("two options have the same key".into());
        }
        if let Some(issue) = &self.issue {
            if !is_issue_label(issue) {
                return Err("the issue is not <repo>#<number>".into());
            }
        }
        if let Some(explanation) = self.explanation()? {
            explanation.check_limits()?;
            if !self.context.is_empty() {
                explanation.check_context(&self.context)?;
            }
        }
        if self.blocks.len() > limits::BLOCKS {
            return Err(format!("more than {} blocked items", limits::BLOCKS));
        }
        self.blocks
            .iter()
            .try_for_each(|one| line("a blocked item", one, limits::BLOCK))
    }
}

impl AgentReply {
    pub fn check(&self) -> Result<(), String> {
        line("the request", &self.request, limits::NAME)?;
        not_empty("the reply", &self.text)?;
        text("the reply", &self.text, limits::TEXT)
    }
}

impl AgentClose {
    pub fn check(&self) -> Result<(), String> {
        line("the request", &self.request, limits::NAME)?;
        match &self.note {
            Some(note) => text("the note", note, limits::TEXT),
            None => Ok(()),
        }
    }
}

impl AgentMoveTicket {
    pub fn check(&self) -> Result<(), String> {
        line("the ticket", &self.ticket, limits::NAME)
    }
}

impl AgentTalkReply {
    pub fn check(&self) -> Result<(), String> {
        not_empty("the answer", &self.text)?;
        text("the answer", &self.text, limits::TEXT)
    }
}

#[cfg(test)]
mod tests;
