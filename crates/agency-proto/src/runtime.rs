//! agency-runtime/1: how a node talks to the runtime of a team it hosts.
//!
//! The node runs the team's configured command once per call, writes one `RuntimeRequest` as JSON
//! to its stdin, and reads one `RuntimeResponse` as JSON from its stdout. See "agency-runtime/1"
//! in docs/protocol.md.
use crate::envelope::{EnvelopeKind, Payload};
use crate::ids::Id;
use crate::prioritize::PriorityChoice;
use crate::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const RUNTIME_VERSION: &str = "agency-runtime/1";

/// Names a team runtime gives meaning of its own: `owner` is the team's owner (see "agency-runtime/1"),
/// `board` and `unverified` are participants of the reference runtime that are no org member, and `rules` is
/// the author the node files its requests for broken rules as (see "When a rule breaks"). The node passes a
/// member's id to the runtime as `by`, so no member, seat, or external party may newly take one of these as
/// its id: a runtime would read a decision by it as one by that name. No agent writes as one of them either.
pub const RESERVED_NAMES: [&str; 4] = ["owner", "board", "unverified", "rules"];

/// Whether `id` is one of `RESERVED_NAMES`.
pub fn is_reserved_name(id: &Id) -> bool {
    RESERVED_NAMES.contains(&id.as_str())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RuntimeRequest {
    /// Always `agency-runtime/1` (`RUNTIME_VERSION`).
    pub runtime: String,
    pub org: Id,
    pub team: Id,
    #[serde(flatten)]
    #[ts(flatten)]
    pub call: RuntimeCall,
}

impl RuntimeRequest {
    pub fn new(org: Id, team: Id, call: RuntimeCall) -> Self {
        Self {
            runtime: RUNTIME_VERSION.to_owned(),
            org,
            team,
            call,
        }
    }
}

/// The operation and its input. `describe`, `view`, and `decide` are required; `tokenUsage`, `activity`,
/// `participantMetrics`, `members`, `tickets`, `prioritize`, `createTicket`, `moveTicket`, `applySettings` and the others are optional, and the node calls one only when `Describe::ops` lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "op", rename_all = "camelCase")]
#[ts(export)]
pub enum RuntimeCall {
    /// Answered with `Describe`.
    Describe,
    /// Answered with `TeamView`. With `definition`, the node hands the runtime the org's signed definition. With `teamTurn`, the view also lists the open requests whose turn is the team's
    /// (`Request::waiting`); a runtime that does not know it lists the addressee's turn only, as before.
    View {
        #[serde(
            default,
            rename = "teamTurn",
            skip_serializing_if = "std::ops::Not::not"
        )]
        #[ts(optional, as = "Option<bool>")]
        team_turn: bool,
        /// The org's definition as this node holds it (the root's latest version): with it the harness holds the
        /// definition for a team that has had no message. Left out when the node holds none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        definition: Option<Box<crate::conversation::HandedDefinition>>,
        /// The time of this view, to the second in UTC: sent with `figures`, and only to a runtime that lists
        /// `FIGURES_FEATURE`, so that the age of a figure is counted from the node's clock.
        #[serde(default, rename = "asOf", skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        as_of: Option<String>,
        /// The latest figure of each KPI the team's plan aims at (`KpiFigure`), one entry for each. Left out for a runtime that
        /// does not list `FIGURES_FEATURE`; a list with no entry says that the team has no aim.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        figures: Option<Vec<crate::figures::KpiFigure>>,
        /// What the views of the teams below this team's unit say of members they need (`NeedsBelow`), one entry for each team that
        /// says so. Left out for a runtime that does not list `NEEDS_BELOW_FEATURE`, and when no team below does.
        #[serde(
            default,
            rename = "needsMembersBelow",
            skip_serializing_if = "Option::is_none"
        )]
        #[ts(optional)]
        needs_members_below: Option<Vec<crate::needs::NeedsBelow>>,
        /// The tickets the live sessions of the org's other teams work on (`TicketElsewhere`), each with its team and the time of the
        /// view it is read from. Left out for a runtime that does not list `TICKETS_ELSEWHERE_FEATURE`, and when there is none.
        #[serde(
            default,
            rename = "ticketsElsewhere",
            skip_serializing_if = "Option::is_none"
        )]
        #[ts(optional)]
        tickets_elsewhere: Option<Vec<crate::elsewhere::TicketElsewhere>>,
        /// How many entries `ticketsElsewhere` left out, since it lists at most `MOST_ELSEWHERE`. Left out when the list is whole.
        #[serde(
            default,
            rename = "ticketsElsewhereLeftOut",
            skip_serializing_if = "Option::is_none"
        )]
        #[ts(optional)]
        tickets_elsewhere_left_out: Option<u32>,
    },
    /// Answered with `Decided`.
    Decide { decision: RuntimeDecision },
    /// Answered with `TokenUsage` over the last `days` days (1 to 90).
    TokenUsage { days: u32 },
    /// Answered with `Activity`: at most `limit` (1 to 500) events after `since`, oldest first.
    Activity { since: Timestamp, limit: u32 },
    /// Answered with `ParticipantMetrics` over the last `days` days (1 to 90), cut at `utcOffsetMinutes`
    /// (minutes east of UTC) when the node gives one, and at the runtime's own time zone when it does not.
    ParticipantMetrics {
        days: u32,
        #[serde(
            default,
            rename = "utcOffsetMinutes",
            skip_serializing_if = "Option::is_none"
        )]
        #[ts(optional)]
        utc_offset_minutes: Option<i32>,
    },
    /// Answered with `RuntimeMembers`: each member of the team with whether it runs, the funding source it runs on and
    /// its standby.
    Members,
    /// Answered with `Tickets`: the epics the team answers for with every child, and its tickets in no epic.
    Tickets,
    /// Answered with `TalkSettingsReport` (`talk_settings`): the runtime's own setting for messages to its agents.
    TalkSettings,
    /// Answered with `SettingsApplied`: the harness has brought its own configuration to the team's settings as the
    /// handed definition gives them (agency#4218), or answers an error that says why it could not.
    ApplySettings(Box<crate::team_settings::ApplySettings>),
    /// Answered with `Decided`: sets the board's Priority of the ticket `target` names (a ticket's
    /// `prioritizeWith`), or clears it. `by` and `byParticipant` are as in `RuntimeDecision`. A priority
    /// never goes through `Decide`.
    Prioritize {
        target: String,
        priority: PriorityChoice,
        by: Id,
        #[serde(
            default,
            rename = "byParticipant",
            skip_serializing_if = "Option::is_none"
        )]
        #[ts(optional)]
        by_participant: Option<String>,
    },
    /// Answered with `Decided`: moves the ticket `target` names (a ticket's `moveWith`) to `status` on the board, for
    /// the agent `from`, which the node has checked holds the team's unit by a delegation of it or in a delegation's reach (agency#4632). A move never goes through
    /// `Decide`.
    MoveTicket {
        target: String,
        status: crate::view::WorkStatus,
        from: String,
    },
    /// Answered with `TicketCreated`: makes one ticket on the board (`NewTicket`), at most one for the envelope's `id`.
    /// A ticket is never made through `Decide`.
    CreateTicket(crate::create_ticket::NewTicket),
    /// Answered with `Decided`: sets a task's status (`StatusChange`) while the board says what the signer saw.
    /// A status an owner decides never goes through `Decide`.
    SetStatus(crate::ticket_change::StatusChange),
    /// Answered with `Decided`: sets who holds a task (`AssigneeChange`) while the board says what the signer saw.
    /// An assignee an owner decides never goes through `Decide`.
    Assign(crate::ticket_change::AssigneeChange),
    /// Answered with `Decided`: the runtime has stored the message and will put it into the agent's session before
    /// it expires, or report that it did not (`conversation`). It never means "read".
    Message(Box<crate::conversation::RuntimeMessage>),
    /// Answered with `ConversationFeed`: at most `limit` (1 to 500) entries after the cursor `after`, oldest first.
    /// With `waitSeconds` (0 to 15), a runtime that has no entry yet may hold its answer up to that long for one.
    Conversation {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        after: Option<String>,
        limit: u32,
        #[serde(
            default,
            rename = "waitSeconds",
            skip_serializing_if = "Option::is_none"
        )]
        #[ts(optional)]
        wait_seconds: Option<u32>,
    },
    /// Answered with `Asked`: files a request from the participant `from`, as the harness's own command does
    /// (agency#1167). `from` is never a reserved name.
    Ask {
        from: String,
        #[serde(flatten)]
        #[ts(flatten)]
        ask: crate::agent_tools::Ask,
        /// The idempotency key of the write (see `is_write_id`): sent only to a runtime that lists `writeId` in `features`.
        #[serde(default, rename = "writeId", skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        write_id: Option<String>,
    },
    /// Answered with `Decided`: a reply in the thread of `from`'s own request `request`.
    Reply {
        request: String,
        from: String,
        text: String,
        #[serde(default, rename = "writeId", skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        write_id: Option<String>,
    },
    /// Answered with `Decided`: `from` closes its own request `request`, which its addressee answered (agency#1186).
    Close {
        request: String,
        from: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        note: Option<String>,
        #[serde(default, rename = "writeId", skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        write_id: Option<String>,
    },
    /// Answered with `Decided`: the runtime has stored an agent message from an agent of another team and will put
    /// it into the addressee's session before it expires, or drop it. It never means "read" (agency#1373).
    AgentMessage(Box<crate::agent_message::RuntimeMessageFromAgent>),
    /// Answered with `TalkReplied`: `from`'s answer to the message `inReplyTo`, which the node handed to it.
    TalkReply {
        #[serde(rename = "inReplyTo")]
        in_reply_to: crate::ids::EnvelopeId,
        from: String,
        text: String,
        #[serde(default, rename = "writeId", skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        write_id: Option<String>,
    },
}

/// The feature a runtime lists in `Describe::features` when it answers the same `writeId` once (see "agency-runtime/1").
pub const WRITE_ID_FEATURE: &str = "writeId";

/// The shortest and the longest `writeId`.
pub const WRITE_ID_LENGTH: std::ops::RangeInclusive<usize> = 16..=64;

/// Whether `text` is a `writeId`: 16 to 64 characters of `a-z`, `0-9` and `-`.
pub fn is_write_id(text: &str) -> bool {
    WRITE_ID_LENGTH.contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// A `writeId` the node drew for a write of its own (agency#3449): 32 of `0-9a-f`, from 16 random bytes. It is the
/// key a runtime that lists `writeId` answers the same write once by, so it is shown in no log and no answer: `Debug`
/// does not print it.
#[derive(Clone, PartialEq, Eq)]
pub struct WriteId(String);

impl WriteId {
    /// The key of 16 random bytes, as 32 of `0-9a-f`.
    pub fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
    }

    /// A key the node kept, when it is one (`is_write_id`).
    pub fn parse(text: &str) -> Option<Self> {
        is_write_id(text).then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for WriteId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("WriteId(..)")
    }
}

impl RuntimeCall {
    /// The same call with `write_id` as its idempotency key, when it is one of the four writes of an agent (`ask`, `reply`,
    /// `close`, `talkReply`); any other call is returned as it is.
    pub fn with_write_id(self, id: String) -> Self {
        match self {
            Self::Ask { from, ask, .. } => Self::Ask {
                from,
                ask,
                write_id: Some(id),
            },
            Self::Reply {
                request,
                from,
                text,
                ..
            } => Self::Reply {
                request,
                from,
                text,
                write_id: Some(id),
            },
            Self::Close {
                request,
                from,
                note,
                ..
            } => Self::Close {
                request,
                from,
                note,
                write_id: Some(id),
            },
            Self::TalkReply {
                in_reply_to,
                from,
                text,
                ..
            } => Self::TalkReply {
                in_reply_to,
                from,
                text,
                write_id: Some(id),
            },
            other => other,
        }
    }

    /// A `conversation` call within the contract's ranges: `limit` 1 to `MAX_FEED_LIMIT`, `wait_seconds` at most
    /// `MAX_WAIT_SECONDS` (none for 0), so that the numbers live in one place.
    pub fn conversation(after: Option<String>, limit: u32, wait_seconds: u32) -> Self {
        use crate::conversation::{MAX_FEED_LIMIT, MAX_WAIT_SECONDS};
        Self::Conversation {
            after,
            limit: limit.clamp(1, MAX_FEED_LIMIT),
            wait_seconds: Some(wait_seconds.min(MAX_WAIT_SECONDS)).filter(|wait| *wait > 0),
        }
    }
}

/// The optional operation name for `RuntimeCall::TokenUsage` in `Describe::ops`.
pub const TOKEN_USAGE_OP: &str = "tokenUsage";
/// The optional operation name for `RuntimeCall::Activity` in `Describe::ops`.
pub const ACTIVITY_OP: &str = "activity";
/// The optional operation name for `RuntimeCall::ParticipantMetrics` in `Describe::ops`.
pub const PARTICIPANT_METRICS_OP: &str = "participantMetrics";
/// The optional operation name for `RuntimeCall::Members` in `Describe::ops`.
pub const MEMBERS_OP: &str = "members";
/// The optional operation name for `RuntimeCall::Tickets` in `Describe::ops`.
pub const TICKETS_OP: &str = "tickets";

/// A verified decision, applied by the team runtime.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RuntimeDecision {
    pub kind: EnvelopeKind,
    /// A request id (`answer`) or a work item's item reference (`judge`).
    pub target: String,
    /// The org member who decided.
    pub by: Id,
    /// The decider as a participant of this team: their runtime name, in the same name space as a
    /// request's `to` (their key in the hosted team's `people`, or `owner`). The node applies a decision
    /// only from the request's addressee, and sends this so the runtime can check it too without
    /// knowing org member ids.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub by_participant: Option<String>,
    /// The id of the seat or external party the request was addressed to, when `by` answered for it (a
    /// member in its `relays`). Absent when the request was `by`'s own. A runtime that does not know it
    /// ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub on_behalf_of: Option<String>,
    pub payload: Payload,
}

/// What a runtime supports. The node calls `describe` first and stops unless `runtimes`
/// contains the version it speaks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Describe {
    pub runtimes: Vec<String>,
    /// Operation names. Unknown names are ignored, so a newer runtime still describes itself.
    pub ops: Vec<String>,
    pub label: String,
    /// The harness release that runs the team, as a short text. Optional: a runtime without it is read as
    /// before. Read it through `release`, which leaves out a value beyond `MOST_RELEASE_CHARS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub version: Option<String>,
    /// What the runtime does beyond its ops, by name (`WRITE_ID_FEATURE`). Optional, and unknown names are ignored.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub features: Vec<String>,
}

/// The most characters of a runtime's `version` that a node takes.
pub const MOST_RELEASE_CHARS: usize = 64;

impl Describe {
    /// The harness release the runtime reported, or `None` when it reported none or a text that is empty,
    /// longer than `MOST_RELEASE_CHARS` characters, or holds a control character or one that reorders or hides
    /// how a line reads (`is_hidden_char`).
    pub fn release(&self) -> Option<&str> {
        self.version.as_deref().filter(|text| {
            !text.is_empty()
                && text.chars().count() <= MOST_RELEASE_CHARS
                && !crate::org::has_hidden(text)
        })
    }

    pub fn speaks(&self, version: &str) -> bool {
        self.runtimes.iter().any(|one| one == version)
    }

    pub fn supports(&self, op: &str) -> bool {
        self.ops.iter().any(|one| one == op)
    }

    /// Whether it lists `feature` in `features`.
    pub fn has_feature(&self, feature: &str) -> bool {
        self.features.iter().any(|one| one == feature)
    }

    /// Whether it takes `figures` with `view` (`FIGURES_FEATURE`).
    pub fn takes_figures(&self) -> bool {
        self.has_feature(crate::figures::FIGURES_FEATURE)
    }

    /// Whether it takes `needsMembersBelow` with `view` (`NEEDS_BELOW_FEATURE`).
    pub fn takes_needs_below(&self) -> bool {
        self.has_feature(crate::needs::NEEDS_BELOW_FEATURE)
    }

    /// Whether it takes `ticketsElsewhere` with `view` (`TICKETS_ELSEWHERE_FEATURE`).
    pub fn takes_tickets_elsewhere(&self) -> bool {
        self.has_feature(crate::elsewhere::TICKETS_ELSEWHERE_FEATURE)
    }

    /// Whether it answers the same `writeId` once, so that a write that was not answered in time may be sent again.
    pub fn takes_write_id(&self) -> bool {
        self.has_feature(WRITE_ID_FEATURE)
    }

    /// Whether it takes messages to its agents: it lists both `message` and `conversation`. A runtime that lists only
    /// one of them is a team with no conversations, and its view's `talkWith` is not offered.
    pub fn takes_messages(&self) -> bool {
        self.supports(crate::conversation::MESSAGE_OP)
            && self.supports(crate::conversation::CONVERSATION_OP)
    }
}

/// The result of `decide`: an empty object. Extra fields are ignored.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Decided {}

/// `{"result": ...}` on success, `{"error": {...}}` on failure.
/// The exit code is 0 with `result` and 1 with `error`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RuntimeResponse<T> {
    Result(T),
    Error(RuntimeError),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RuntimeError {
    /// An HTTP status: 400 (malformed), 404 (no such target), 503 (cannot run now).
    pub status: u16,
    pub message: String,
}

impl RuntimeError {
    /// What the message of a call that was not answered in time begins with: the machine the runtime runs on may be
    /// busy, which is not the runtime refusing the call.
    pub const STALL_PREFIX: &'static str = "the team runtime did not answer within";

    /// What the message of a call begins with whose answer came and is not taken: a result the node cannot read, a view of
    /// another team or beyond the limits, a runtime that speaks another version.
    pub const UNTAKEN_PREFIX: &'static str = "the team runtime's answer is not taken";

    /// What the message of a call begins with whose process ran and ended without a response.
    pub const NO_RESPONSE_PREFIX: &'static str =
        "the team runtime did not write an agency-runtime/1 response";

    /// 400 and 404 are refusals: the same decision will never succeed, so it is not retried.
    pub fn is_refusal(&self) -> bool {
        matches!(self.status, 400 | 404)
    }

    /// Whether the runtime was not answering in time (503, and a message that begins with `STALL_PREFIX`), as it does
    /// when the whole machine stalls: a runtime that answered, even with a refusal, is not one.
    pub fn is_stall(&self) -> bool {
        self.status == 503 && self.message.starts_with(Self::STALL_PREFIX)
    }

    /// Whether the runtime was given the call and may have done it, though no answer says so: it did not answer in time,
    /// ended without a response, or wrote one that is not taken. A runtime that says itself that it cannot act now, and
    /// one that could not be started, did nothing.
    pub fn may_have_acted(&self) -> bool {
        let begins = [
            Self::STALL_PREFIX,
            Self::NO_RESPONSE_PREFIX,
            Self::UNTAKEN_PREFIX,
        ];
        self.status == 503 && begins.iter().any(|begin| self.message.starts_with(begin))
    }

    /// Whether the call came back with no word of the runtime about the team: it did not answer in time, could not be
    /// run or wrote no response, or says itself that it cannot act now (503). A refusal is its word, and so is an answer
    /// that is not taken (`UNTAKEN_PREFIX`).
    pub fn is_unanswered(&self) -> bool {
        self.status == 503 && !self.message.starts_with(Self::UNTAKEN_PREFIX)
    }
}
