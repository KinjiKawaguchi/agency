//! TeamView: what a team runtime reports about its team, and what clients render.
//!
//! The node reads it from the team runtime (`view` in agency-runtime/1), keeps replicas of
//! other nodes' views, and serves it to clients. See "TeamView" in docs/protocol.md.
//! Every `Option` is omitted from JSON when absent; it is never written as `null`.
use crate::envelope::EnvelopeKind;
use crate::explanation::Explanation;
use crate::ids::Id;
use crate::tickets::Priority;
use crate::timestamp::{Date, Timestamp};
use crate::work_parents::{settled_parents, ParentItem};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TeamView {
    pub org: Id,
    pub team: Id,
    pub label: String,
    pub generated_at: Timestamp,
    pub people: Vec<PersonStatus>,
    pub requests: Vec<Request>,
    pub work: Vec<WorkItem>,
    pub epics: Vec<EpicForecast>,
    /// Ready work that has waited with nobody to hand it to (`NEEDS_MEMBERS_FEATURE`); left out when the team is not short of members.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub needs_members: Option<crate::needs::NeedsMembers>,
}

/// One agent or human on the team. `id` is the team runtime's own name for them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct PersonStatus {
    pub id: String,
    pub label: String,
    pub kind: PersonKind,
    pub role: PersonRole,
    pub state: PersonState,
    /// When `state` last changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<Timestamp>,
    /// Who can unblock them. Absent when nobody needs to act.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting_on: Option<WaitingOn>,
    /// One line for people to read, for example "Waiting on the owner: agency#3".
    pub status: String,
    /// The item references of the work items assigned to them.
    pub holding: Vec<String>,
    /// The target a message to this participant names, given by a runtime that can put a message into its session:
    /// for an agent only. Read it through `talk_target`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub talk_with: Option<String>,
}

impl PersonStatus {
    /// The `talkWith` a client may offer and a message may name: only an agent's, and only one that fits the rule
    /// (`message::is_talk_with`). A runtime's other value is not offered, never repaired.
    pub fn talk_target(&self) -> Option<&str> {
        self.talk_with
            .as_deref()
            .filter(|target| self.kind == PersonKind::Agent && crate::message::is_talk_with(target))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PersonKind {
    Agent,
    Human,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PersonRole {
    Lead,
    Member,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PersonState {
    Working,
    Idle,
    Away,
    Unknown,
}

/// Who has to act before this person can continue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum WaitingOn {
    /// A person, by the team runtime's own name (the same namespace as `Request::to`).
    Person { person: String },
    /// The team's lead.
    Lead,
}

/// Something the team asks a person to decide or answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct Request {
    pub id: String,
    pub kind: RequestKind,
    pub title: String,
    /// Plain text: the background needed to decide.
    pub context: String,
    /// Markdown body of a proposal. Clients render a safe Markdown subset and never raw HTML.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document: Option<String>,
    /// Who on the team raised it, by the team runtime's own name.
    pub from: String,
    /// The addressee, by the team runtime's own name. Absent means the team's owner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    pub created_at: Timestamp,
    /// The related work item's item reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue: Option<String>,
    /// People and work item refs that wait for the answer.
    pub blocks: Vec<String>,
    pub options: Vec<RequestOption>,
    /// Earlier messages, oldest first. Absent when the request has never been answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<Vec<ThreadMessage>>,
    /// What a reader with no context needs to decide, as typed parts the clients draw (capability `richRequests`).
    /// `context` stays the plain-text version of the same content. An explanation that does not parse is read as
    /// none, so that one request never hides the view of its team (`explanation_or_none`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "explanation_or_none"
    )]
    pub explanation: Option<Explanation>,
    /// The decision envelope that answers this request.
    pub answer_with: AnswerWith,
    /// Whose turn it is (see "Whose turn" in protocol.md): absent for the addressee's, as every view of a runtime that
    /// does not say so is read. A runtime lists the team's turn only when the node asks with `teamTurn`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting: Option<RequestTurn>,
    /// How the request reached the team's node, when it says so: `agent-key` (`VIA_AGENT_KEY`) for one an agent filed
    /// with an agent key, `revoked-agent-key` (`VIA_REVOKED_AGENT_KEY`) once that key is revoked. The node that runs the
    /// team sets it from its own record, never from the runtime. A reader shows a value it does not know as the plain
    /// mark of `agent-key`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
}

/// `Request::via` of a request filed with an agent key.
pub const VIA_AGENT_KEY: &str = "agent-key";
/// `Request::via` of a request filed with an agent key that was revoked since.
pub const VIA_REVOKED_AGENT_KEY: &str = "revoked-agent-key";

/// Whose turn an open request is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RequestTurn {
    /// The request waits for its addressee's answer (the team's owner, or `to`).
    Owner,
    /// The addressee answered, or commented, and the turn is the team's.
    Team,
}

impl Request {
    /// Whether the request waits for its addressee: what the owner's inbox, the desk and the push read.
    pub fn waits_for_addressee(&self) -> bool {
        self.waiting != Some(RequestTurn::Team)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RequestKind {
    Question,
    Proposal,
    /// A board item waiting for a decision.
    PendingDecision,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct RequestOption {
    pub key: String,
    pub text: String,
    pub is_recommended: bool,
    /// What choosing it changes (cost, people, scope). Plain text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct ThreadMessage {
    /// The runtime's name of the participant the message is from.
    pub from: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<String>,
    /// The org member who decided, when the message carries a decision: their member id, the one the
    /// node passes to the runtime as `decision.by`, not a participant name. Absent on a message the
    /// team wrote.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Id>,
    pub at: Timestamp,
}

/// The `kind` and `target` a decision envelope carries, so clients never derive them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AnswerWith {
    pub kind: EnvelopeKind,
    pub target: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct WorkItem {
    /// The work item's item reference: an opaque string the team's harness chooses (for example
    /// `app#12`). Nothing parses it. See "TeamView" in docs/protocol.md.
    #[serde(rename = "ref")]
    #[ts(rename = "ref")]
    pub reference: String,
    pub title: String,
    pub status: WorkStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assignee: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked: Option<Blocked>,
    /// The parent epic's item reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub epic: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eta: Option<Eta>,
    /// What the work is for, as the board's "Work type" field says. Absent when the item has none: the
    /// field is the board's value and is never guessed here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_type: Option<WorkType>,
    /// When the item first reached `done`: the board's own time when the tracker has one, otherwise
    /// when the runtime first saw it. Absent while the item is not done, and when it is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done_at: Option<Timestamp>,
    /// The items it sits under through the tracker's sub-issue links, the nearest first and the top-most last: the
    /// runtime follows the links until an item has no parent, and ends the chain where a link loops. Absent when it
    /// has no parent. A node keeps each item once and not the item itself (`work_parents::settled_parents`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ParentItem>>", optional)]
    pub parents: Vec<ParentItem>,
    /// The item's own priority on the board.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<Priority>,
    /// What its work is ordered by: its own priority, else that of its nearest parent that has one. The runtime
    /// works it out, since its dispatch orders work by the same rule; a node passes it on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_priority: Option<Priority>,
}

/// What a piece of work is for (docs/glossary.md, "Work type").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum WorkType {
    NewFeature,
    Improvement,
    Maintenance,
    Debt,
    Incident,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum WorkStatus {
    Backlog,
    Next,
    InProgress,
    Release,
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Blocked {
    pub reason: BlockedReason,
    pub since: Date,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BlockedReason {
    NeedsDecision,
    External,
    WaitingOnPrevious,
    TimeOrEquipment,
}

/// When a work item is expected to finish, from past items with the same points.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Eta {
    /// Half of past items finished by this time.
    pub p50: Timestamp,
    /// Four in five past items finished by this time.
    pub p80: Timestamp,
    /// What the forecast is based on, for people to read.
    pub basis: String,
    pub is_over_budget: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct EpicForecast {
    /// The epic's item reference.
    #[serde(rename = "ref")]
    #[ts(rename = "ref")]
    pub reference: String,
    pub title: String,
    /// Child work items: all, finished, and in progress.
    pub total: u32,
    pub done: u32,
    pub doing: u32,
    pub remaining_points: u32,
    /// Blocked children left out of the forecast, counted by reason.
    pub blocked: Vec<BlockedCount>,
    /// Absent when the team has no recent throughput to forecast from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forecast: Option<Forecast>,
    /// When the epic's last child reached `done`: present only once `done` equals `total`, and when the
    /// time is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done_at: Option<Timestamp>,
    pub basis: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BlockedCount {
    pub reason: BlockedReason,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Forecast {
    pub days: u32,
    pub at: Timestamp,
}

/// What a team's node answers to a member's signed read of the team: the view, the reader's name
/// in the team runtime (absent when the team does not address the reader), and the seats and external
/// parties the reader answers for there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct FederatedView {
    pub view: TeamView,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewer: Option<String>,
    /// A request's `to` that names one of these is the reader's to answer. Left out when there is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answers_for: Vec<AnswersFor>,
    /// The reader owns the team on that node, so its node takes the reader's messages to the team's agents (left out
    /// otherwise). The reader's home node cannot work it out, since the owner's runtime name need not be `owner`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub may_message: bool,
    /// With `mayMessage`: the key custodies a device must have for the team's node to take its messages
    /// (`talk.custody`, `["hardware"]` unless the team says otherwise). Left out while it takes none: the team's
    /// setting is wrong, and messages to its agents are off.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "known_custodies"
    )]
    pub takes_custody: Vec<crate::org::Custody>,
    /// The team's participants that are agents of the org (`agents[]` of a definition in units): the runtime name and
    /// the org agent's id, ordered by name. Left out when there is none. The reader's home node keeps only the entries
    /// its own copy of the definition lists as agents.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agent_parties: Vec<AgentParty>,
    /// The team's participants that are people of the org: the runtime name and the org person's id, ordered by
    /// name. Left out when there is none, and by a node that does not say it (which a reader takes as unknown, never
    /// as nobody). The reader's home node keeps only the entries its own copy of the definition puts in that team.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub person_parties: Vec<PersonParty>,
}

/// A participant of a team that is a person of the org: its runtime name (a view's person `id`) and the org person's id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PersonParty {
    pub name: String,
    pub id: Id,
}

/// A participant of a team that is an agent of the org: its runtime name (a view's person `id`) and the org agent's id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AgentParty {
    pub name: String,
    pub id: Id,
}

/// The custodies a list names that this release knows: a newer node may name one more, which is left out (it is no
/// custody this release's devices have) rather than making the whole answer unreadable.
fn known_custodies<'de, D>(deserializer: D) -> Result<Vec<crate::org::Custody>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let named: Vec<serde_json::Value> = Vec::deserialize(deserializer)?;
    Ok(named
        .into_iter()
        .filter_map(|one| serde_json::from_value(one).ok())
        .collect())
}

impl FederatedView {
    /// The tag of this answer (`ETag`): the SHA-256, as 64 lower-case hex characters, of the answer's canonical JSON
    /// without the view's `generatedAt`, which the team's runtime sets again every time it makes the view and says
    /// nothing of what changed. A reader that holds the tag and finds it is still the answer's has the answer.
    pub fn tag(&self) -> String {
        let mut value = serde_json::to_value(self).unwrap_or_default();
        if let Some(view) = value.get_mut("view").and_then(|view| view.as_object_mut()) {
            view.remove("generatedAt");
        }
        crate::digest::sha256_hex(crate::canonical::canonical(&value).as_bytes())
    }
}

/// A seat or an external party that the reader of a team answers for: the name the team's runtime knows
/// it by (what a request's `to` holds), and its id in the org definition, from which the reader's home node
/// reads its label.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AnswersFor {
    pub name: String,
    pub id: Id,
}

impl FederatedView {
    /// What a node may keep of another node's answer besides the view (see `limits`): no more entries in
    /// `answersFor` than a team has people, and names within `limits::NAME`.
    pub fn check_answers_for(&self) -> Result<(), String> {
        at_most("answersFor", &self.answers_for, limits::PEOPLE)?;
        names(
            "an answersFor name",
            self.answers_for.iter().map(|one| &one.name),
        )
    }

    /// `agentParties`: at most `limits::PEOPLE` entries, each name within the limits.
    pub fn check_agent_parties(&self) -> Result<(), String> {
        at_most("agentParties", &self.agent_parties, limits::PEOPLE)?;
        names(
            "an agentParties name",
            self.agent_parties.iter().map(|one| &one.name),
        )
    }

    /// `personParties`: at most `limits::PEOPLE` entries, each name within the limits.
    pub fn check_person_parties(&self) -> Result<(), String> {
        at_most("personParties", &self.person_parties, limits::PEOPLE)?;
        names(
            "a personParties name",
            self.person_parties.iter().map(|one| &one.name),
        )
    }

    /// `takesCustody` comes only with `mayMessage`, and names each custody once.
    pub fn check_talk(&self) -> Result<(), String> {
        if !self.may_message && !self.takes_custody.is_empty() {
            return Err("takesCustody without mayMessage".into());
        }
        let named = &self.takes_custody;
        if named
            .iter()
            .enumerate()
            .any(|(at, one)| named[..at].contains(one))
        {
            return Err("a custody named twice in takesCustody".into());
        }
        Ok(())
    }
}

/// How much a TeamView may hold. A view beyond them is not served or kept: another node chooses what it
/// sends, and a runtime's view is served to other nodes. Lengths are in characters.
pub mod limits {
    /// Ids, labels, names, refs, and the other one-line names.
    pub const NAME: usize = 200;
    pub const TITLE: usize = 200;
    pub const CONTEXT: usize = 4_000;
    pub const DOCUMENT: usize = 40_000;
    /// A person's status line, an option's text, and a forecast's basis.
    pub const LINE: usize = 500;
    /// An option's detail and a thread message.
    pub const TEXT: usize = 4_000;
    pub const PEOPLE: usize = 200;
    pub const REQUESTS: usize = 200;
    pub const WORK: usize = 5_000;
    pub const EPICS: usize = 500;
    pub const OPTIONS: usize = 20;
    pub const THREAD: usize = 200;
    /// A person's `holding`, a request's `blocks`, and an epic's `blocked`.
    pub const LIST: usize = 100;
}

fn within(what: &str, text: &str, limit: usize) -> Result<(), String> {
    if text.chars().count() > limit {
        return Err(format!("{what} is longer than {limit} characters"));
    }
    Ok(())
}

fn at_most<T>(what: &str, items: &[T], limit: usize) -> Result<(), String> {
    if items.len() > limit {
        return Err(format!("{what} has more than {limit} entries"));
    }
    Ok(())
}

fn names<'a>(what: &str, names: impl IntoIterator<Item = &'a String>) -> Result<(), String> {
    names
        .into_iter()
        .try_for_each(|name| within(what, name, limits::NAME))
}

impl PersonStatus {
    fn check_limits(&self) -> Result<(), String> {
        names("a person's name", [&self.id, &self.label])?;
        within("a person's status", &self.status, limits::LINE)?;
        at_most("a person's holding", &self.holding, limits::LIST)?;
        names("a held item", &self.holding)?;
        names("a talkWith", &self.talk_with)?;
        match &self.waiting_on {
            Some(WaitingOn::Person { person }) => within("waitingOn", person, limits::NAME),
            _ => Ok(()),
        }
    }
}

impl Request {
    /// Gives a request that has an explanation and no `context` the plain text of the explanation as its
    /// `context`, so that every client reads the same text (`Explanation::plain_text`).
    pub fn fill_context(&mut self) {
        if let (Some(explanation), true) = (&self.explanation, self.context.is_empty()) {
            self.context = explanation.plain_text(limits::CONTEXT);
        }
    }

    /// Leaves out a page beyond its limits and keeps the rest of the explanation, so that the page's fallback, which
    /// fills an empty `context`, is read only from a page that was taken.
    fn settle_page(&mut self) -> Option<LeftOut> {
        let explanation = self.explanation.take()?;
        let why = match &explanation.page {
            Some(page) => page.check_limits().err(),
            None => None,
        };
        self.explanation = Some(match why {
            Some(_) => explanation.without_page(),
            None => explanation,
        });
        why.map(|why| LeftOut {
            request: self.id.clone(),
            why: format!("only its page: {why}"),
        })
    }

    fn check_limits(&self) -> Result<(), String> {
        if !self.answer_with.kind.answers_a_request() {
            return Err("a request is answered with an answer or a judge".into());
        }
        let optional = [&self.to, &self.issue, &self.via].into_iter().flatten();
        names(
            "a request's name",
            [&self.id, &self.from, &self.answer_with.target],
        )?;
        names("a request's name", optional)?;
        within("a request's title", &self.title, limits::TITLE)?;
        within("a request's context", &self.context, limits::CONTEXT)?;
        if let Some(document) = &self.document {
            within("a request's document", document, limits::DOCUMENT)?;
        }
        at_most("a request's blocks", &self.blocks, limits::LIST)?;
        names("a blocked item", &self.blocks)?;
        at_most("a request's options", &self.options, limits::OPTIONS)?;
        for option in &self.options {
            within("an option's key", &option.key, limits::NAME)?;
            within("an option's text", &option.text, limits::LINE)?;
            if let Some(detail) = &option.detail {
                within("an option's detail", detail, limits::TEXT)?;
            }
        }
        let thread = self.thread.as_deref().unwrap_or_default();
        at_most("a request's thread", thread, limits::THREAD)?;
        for message in thread {
            names(
                "a message's name",
                [&message.from].into_iter().chain(&message.choice),
            )?;
            within("a message", &message.text, limits::TEXT)?;
        }
        match &self.explanation {
            Some(explanation) => {
                explanation.check_context(&self.context)?;
                explanation.check_limits()
            }
            None => Ok(()),
        }
    }
}

impl WorkItem {
    fn check_limits(&self) -> Result<(), String> {
        let optional = [&self.assignee, &self.epic].into_iter().flatten();
        names(
            "a work item's name",
            [&self.reference].into_iter().chain(optional),
        )?;
        within("a work item's title", &self.title, limits::TITLE)?;
        for parent in &self.parents {
            within("a parent's ref", &parent.reference, limits::NAME)?;
            within("a parent's title", &parent.title, limits::TITLE)?;
            if let Some(assignee) = &parent.assignee {
                within("a parent's assignee", assignee, limits::NAME)?;
            }
        }
        match &self.eta {
            Some(eta) => within("an estimate's basis", &eta.basis, limits::LINE),
            None => Ok(()),
        }
    }
}

impl EpicForecast {
    fn check_limits(&self) -> Result<(), String> {
        within("an epic's ref", &self.reference, limits::NAME)?;
        within("an epic's title", &self.title, limits::TITLE)?;
        within("an epic's basis", &self.basis, limits::LINE)?;
        at_most("an epic's blocked", &self.blocked, limits::LIST)
    }
}

/// An explanation that a read of a view left out, and why. The reason names no text of the request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOut {
    pub request: String,
    pub why: String,
}

impl TeamView {
    /// The view as a node keeps it. A request with an explanation and no `context` is given the plain text of the
    /// explanation as its `context`. A request whose explanation does not fit (its `context` does not begin with the
    /// summary, or the explanation is beyond its limits) keeps its `context` and loses the explanation, so that one
    /// request never hides a whole team: the answer says which, and why, for the node to log. A work item's chain of
    /// parents ends where it names an item a second time, as a loop in the links does (`work_parents::settled_parents`).
    #[must_use]
    pub fn settled(mut self) -> (Self, Vec<LeftOut>) {
        for item in &mut self.work {
            item.parents = settled_parents(&item.reference, std::mem::take(&mut item.parents));
        }
        let mut left_out = Vec::new();
        for request in &mut self.requests {
            left_out.extend(request.settle_page());
            request.fill_context();
            let Some(explanation) = &request.explanation else {
                continue;
            };
            let fits = explanation
                .check_context(&request.context)
                .and_then(|()| explanation.check_limits());
            if let Err(why) = fits {
                request.explanation = None;
                left_out.push(LeftOut {
                    request: request.id.clone(),
                    why,
                });
            }
        }
        let mocks_left_out =
            self.keep_mocks_within(crate::explanation::limits::MOCKS_IN_VIEW_BYTES);
        left_out.extend(mocks_left_out);
        left_out.extend(self.keep_pages_within(crate::page::limits::PAGES_IN_VIEW_BYTES));
        (self, left_out)
    }

    /// Keeps the pages of the requests, in their order, while they take at most `room` bytes together; a request whose
    /// page would pass it keeps the rest of its explanation, and the page's fallback stays in `context`.
    fn keep_pages_within(&mut self, room: usize) -> Vec<LeftOut> {
        let mut used = 0usize;
        let mut left_out = Vec::new();
        for request in &mut self.requests {
            let Some(explanation) = request.explanation.take() else {
                continue;
            };
            let bytes = explanation.page_bytes();
            if used.saturating_add(bytes) <= room {
                used += bytes;
                request.explanation = Some(explanation);
                continue;
            }
            request.explanation = Some(explanation.without_page());
            left_out.push(LeftOut {
                request: request.id.clone(),
                why: format!("only its page, since the pages of the view would pass {room} bytes"),
            });
        }
        left_out
    }

    /// Keeps the mocks of the requests, in their order, while their pages take at most `room` bytes together; a request
    /// whose mocks would pass it keeps the rest of its explanation, and the fallbacks of its mocks stay in `context`.
    fn keep_mocks_within(&mut self, room: usize) -> Vec<LeftOut> {
        let mut used = 0usize;
        let mut left_out = Vec::new();
        for request in &mut self.requests {
            let Some(explanation) = request.explanation.take() else {
                continue;
            };
            let bytes = explanation.mock_bytes();
            if used.saturating_add(bytes) <= room {
                used += bytes;
                request.explanation = Some(explanation);
                continue;
            }
            request.explanation = Some(explanation.without_mocks());
            left_out.push(LeftOut {
                request: request.id.clone(),
                why: format!(
                    "only its mock parts, since the mocks of the view would pass {room} bytes"
                ),
            });
        }
        left_out
    }

    /// Checks the view against `limits`, and says what is over.
    pub fn check_limits(&self) -> Result<(), String> {
        within("the team's label", &self.label, limits::NAME)?;
        at_most("people", &self.people, limits::PEOPLE)?;
        at_most("requests", &self.requests, limits::REQUESTS)?;
        at_most("work", &self.work, limits::WORK)?;
        at_most("epics", &self.epics, limits::EPICS)?;
        if let Some(needs) = &self.needs_members {
            at_most("needsMembers", &needs.issues, crate::needs::MOST_NEEDING)?;
            for issue in &needs.issues {
                within("a needing issue's ref", &issue.reference, limits::NAME)?;
                names("a needing issue's priority", &issue.priority)?;
            }
        }
        self.people
            .iter()
            .try_for_each(PersonStatus::check_limits)?;
        self.requests.iter().try_for_each(Request::check_limits)?;
        self.work.iter().try_for_each(WorkItem::check_limits)?;
        self.epics.iter().try_for_each(EpicForecast::check_limits)
    }
}

/// A request's explanation as a lenient read takes it: one that does not parse (a part of a known type with members
/// it does not have, a part with no `type`, a float where an integer goes) is none, as one beyond the limits is left
/// out by `TeamView::settled`, and the request and its team's view stay.
fn explanation_or_none<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Explanation>, D::Error> {
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(value.and_then(|value| Explanation::deserialize(value).ok()))
}
