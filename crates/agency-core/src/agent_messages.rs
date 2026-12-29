//! Agent messages (docs/protocol.md, "Agent messages"; agency#1373): an agent of a team on this node writes to an
//! agent of another team of the same org, on this node or another. The sender's team's node keeps what its agents
//! wrote (`send`) and gives it back to the addressee's team's node (`serve`); that node takes it only from the node
//! the org definition places the sender's team on, by reading it back from there, and hands it to its runtime
//! (`take`).
use agency_proto::agent_message::MessageFromAgent;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::message::REPLAY_WINDOW_SECONDS;
use agency_proto::{EnvelopeId, Id};
use serde::{Deserialize, Serialize};

mod copies;
mod gather;
mod retell;
mod send;
mod serve;
mod take;

pub use copies::{
    copies_of, read_copies, CopiedMessage, DroppedCopies, TeamCopies, COPIES_PER_READ,
    COPIES_PER_TEAM, COPY_DAYS,
};
pub use gather::{
    org_copies, OrgCopies, OrgMessage, TeamRead, ORG_COPIES_DEFAULT, ORG_COPIES_MOST,
};
pub use retell::{retell_due, Retold, KEY_GONE};
pub(crate) use send::check_rate;
pub use send::{send, send_with_key, Outgoing, Sent};
pub use serve::read_back;
pub use take::accept_notice;

/// The most agent messages one agent of a team writes in 10 minutes. One beyond is refused (429).
pub const SENT_PER_TEN_MINUTES: usize = 30;
/// The most agent messages one agent takes in an hour from the agents of one team, so that no team can use up what
/// another may write to it. One beyond is refused (429); the sender's node keeps it queued and tells it again.
pub const TAKEN_PER_TEAM_PER_HOUR: usize = 30;

/// An agent message an agent of a team on this node wrote, and what became of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SentRecord {
    pub message: MessageFromAgent,
    pub state: SentState,
    /// Why it was refused, in this node's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// When this node last told the addressee's node of it, and how often it has: a queued message is told again
    /// only after a wait that doubles with each try (`retell`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub told_at: Option<String>,
    #[serde(default)]
    pub tries: u32,
    /// The fingerprint of the agent key it was written with, if it was: one still queued is refused, and not told
    /// again, once that key holds no grant (revoked or expired).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_key: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SentState {
    /// The addressee's node has not taken it yet; it is told again until it expires.
    Queued,
    /// The addressee's node took it and handed it to its runtime.
    Taken,
    /// The addressee's node refused it, and it is not sent again.
    Refused,
    /// It was not taken within its hour, and is not sent again.
    Expired,
}

/// An agent message this node took for an agent of one of its teams. Its text is not kept here, only its hash: the
/// runtime has the text, and the copy for the root (`copies`) keeps it. The runtime reads the record
/// (`agency agent-message-record`) to check that a message it holds is the one this node handed it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TakenRecord {
    pub id: EnvelopeId,
    /// When this node took it, by its own clock: the rate counts this, never the sender's `at`.
    pub taken_at: String,
    pub from_team: Id,
    pub from: String,
    pub to: String,
    pub is_refused: bool,
    /// Whether the runtime took it. Until it has, a copy of the notice is answered "tell it again later", never
    /// `duplicate`: the runtime may yet fail and the id be let go, and a sender told `duplicate` would never tell it again.
    #[serde(default = "handed")]
    pub is_handed: bool,
    /// The message's own `at`, as the sender's node wrote it. Left out in a record kept before it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// `MessageFromAgent::text_sha256` of the message. Left out in a record kept before it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_sha256: Option<String>,
}

/// A record kept before `is_handed` was: its runtime took it, or it was refused.
fn handed() -> bool {
    true
}

/// Whether a record made at `at` is still kept at `now`: as long as a copy of its message could still come, which is
/// longer than the hour the rates count.
fn is_kept(at: &str, now: OffsetDateTime) -> bool {
    clock::parse(at).is_none_or(|at| now - at <= Duration::seconds(REPLAY_WINDOW_SECONDS))
}

/// Whether `at` is after `now` less `window`.
fn is_within(at: &str, now: OffsetDateTime, window: Duration) -> bool {
    clock::parse(at).is_some_and(|at| at > now - window)
}
