//! The Client API between a client (web, iOS, desktop) and its home node (`/api`). See "Client API" in
//! docs/protocol.md. Every `Option` is omitted from JSON when absent.
use crate::envelope::{Envelope, EnvelopeKind};
use crate::ids::Id;
use crate::keys::PublicKey;
use crate::org::Device;
use crate::signed::Signed;
use crate::timestamp::Timestamp;
use crate::view::TeamView;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

/// What a client needs before it writes: the write token, and the node's clock, which an envelope's `at`
/// must agree with.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Session {
    /// The value every write sends in `x-agency-token`. It changes each time the node starts.
    pub write_token: String,
    /// The node's time when it answered.
    pub now: Timestamp,
}

crate::debug_redacting!(Session { now } redacts [write_token]);

/// The node's account and everything it can reach.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Me {
    pub account: AccountRef,
    pub orgs: Vec<OrgRef>,
    pub funding: Vec<Funding>,
    /// Whether the node keeps titles and labels off every notification (`hideTitles`): a client that shows
    /// them outside the app, such as a widget, leaves them out too. Left out when the node does not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, type = "boolean")]
    pub hides_titles: bool,
    /// This node's id as it names itself in a push (`agency.node`, `node_id` of its `url`), so that an app
    /// maps a push to the node it talks to without working the id out from the address it signed in with,
    /// which may not be the node's own `url`. Left out when the node's `url` is not a home node's origin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub node_id: Option<String>,
    /// The other home nodes of the same human, for their other accounts, as the node's owner
    /// configured them. Given only to the owner, and absent when there are none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub home_nodes: Option<Vec<HomeNode>>,
    /// The changes others asked the root to sign that wait for the owner (`agency root-sign`), oldest
    /// first. Given only to the owner, and absent when none wait.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub root_changes: Option<Vec<crate::root_change::RootChangeRef>>,
    /// The held changes the root's node signed on an approval from one of the owner's devices in the last
    /// `PENDING_ROOT_DAYS`, oldest first, so that each of the owner's devices sees what another one approved. Given only
    /// to the owner, and always to the owner by a node that takes approvals of held changes (`[]` when none). Such a node
    /// lists the capability `heldApprovals`; one from before the name is known to take them only by this list's presence
    /// (agency#4771). An older node leaves it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub root_approvals: Option<Vec<crate::held_approval::HeldApprovalUsed>>,
    /// The nodes of the owner's teams that the push kind `teamNode` tells of now, for a client that reads the node
    /// instead of being pushed to. Given only to the owner, and always to the owner by a node that can say them (`[]`
    /// when there are none): a client learns from its presence that the node offers it. An older node leaves it out, and
    /// so does one that cannot read what it keeps of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub team_node_notices: Option<Vec<crate::team_node_notice::TeamNodeNotice>>,
    /// Present only when the caller is a guest: a member this node hosts, signed in as itself. A client then
    /// shows no funding, home nodes or owner settings, which are not the guest's to see.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub guest: Option<GuestRef>,
}

/// Another home node of the same human: the home node of another of their accounts (for example a work
/// account). It says only where that node is; nothing of it is copied, and a client signs in to it and
/// keeps a device key for it on its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HomeNode {
    pub label: String,
    /// Its node origin: `https://<host>[:<port>]`, or `http://` on this machine's loopback, with no path.
    pub url: String,
}

/// A home node's origin as a client uses it, written one way, or `None` when `url` cannot be one:
/// `https://<host>[:<port>]`, or `http://` only on the loopback (`localhost`, `127.0.0.1`, `[::1]`), with
/// no user name, path, query, or fragment (a trailing `/` is dropped). The host is dot-joined labels of
/// letters, digits, and hyphens, lowercased; `[::1]` is the only address in brackets. The port is 1 to
/// 65535, and the scheme's default port is left out, so `https://Work.Example.com:443/` is
/// `https://work.example.com`.
pub fn home_node_origin(url: &str) -> Option<String> {
    let url = url.strip_suffix('/').unwrap_or(url);
    let (scheme, rest, default_port) = match url.split_once("://")? {
        ("https", rest) => ("https", rest, 443),
        ("http", rest) => ("http", rest, 80),
        _ => return None,
    };
    let (host, port) = match rest.strip_prefix("[::1]") {
        Some(after) => ("[::1]".to_owned(), after),
        None => {
            let colon = rest.find(':').unwrap_or(rest.len());
            (rest[..colon].to_ascii_lowercase(), &rest[colon..])
        }
    };
    let port = match port {
        "" => None,
        with_colon => {
            let digits = with_colon.strip_prefix(':')?;
            let is_digits = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
            let number = digits
                .parse::<u16>()
                .ok()
                .filter(|n| is_digits && *n >= 1)?;
            (number != default_port).then_some(number)
        }
    };
    let is_label = |label: &str| {
        (1..=63).contains(&label.len())
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !label.starts_with('-')
            && !label.ends_with('-')
    };
    let is_name = host != "[::1]" && host.len() <= 253 && host.split('.').all(is_label);
    let is_loopback = matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]");
    let is_allowed = match scheme {
        "https" => is_name,
        _ => is_loopback,
    };
    is_allowed.then(|| match port {
        Some(port) => format!("{scheme}://{host}:{port}"),
        None => format!("{scheme}://{host}"),
    })
}

/// The id a node puts in its pushes (`agency.node`), so that an app with several home nodes knows which one sent it without
/// the push naming the host to Apple: the first 16 bytes of the SHA-256 of `agency-node:` and the node's origin
/// (`home_node_origin`), as 32 lowercase hex characters. `None` when `url` is not a home node's origin. The apps work out the
/// same id for each node they know (`testdata/node-id.json`).
pub fn node_id(url: &str) -> Option<String> {
    use sha2::{Digest, Sha256};
    use std::fmt::Write;
    let origin = home_node_origin(url)?;
    let digest = Sha256::digest(format!("agency-node:{origin}").as_bytes());
    Some(
        digest[..16]
            .iter()
            .fold(String::with_capacity(32), |mut id, byte| {
                let _ = write!(id, "{byte:02x}");
                id
            }),
    )
}

/// Whether `url` can be a home node's origin for a client (`home_node_origin`).
pub fn is_home_node_origin(url: &str) -> bool {
    home_node_origin(url).is_some()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AccountRef {
    pub id: Id,
    pub label: String,
    /// The account key's fingerprint.
    pub fingerprint: String,
}

/// Which hosted member a guest is, and of which org.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GuestRef {
    pub member: Id,
    pub org: Id,
}

/// An org the account belongs to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OrgRef {
    pub id: Id,
    pub label: String,
    /// Whether this node holds the org's root key.
    pub is_root: bool,
    pub teams: Vec<TeamRef>,
    /// A recovery of the org that was started and waits. Left out when none waits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub recovery: Option<StartedRecovery>,
    /// Whether the org has a recovery key, and since when. Never the key or its words. A node of this release
    /// always says it to the owner; absent means the node did not say, never that there is no key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub recovery_key: Option<RecoveryKeyState>,
}

/// Whether an org has a recovery key (docs/protocol.md, "Recovery key"): what a settings screen shows of the
/// key's backup, never the key itself or its words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct RecoveryKeyState {
    pub is_set: bool,
    /// When the version that set the current recovery key was signed. Absent when the node keeps no version from
    /// before it (a member's node keeps the versions from its join on), or when there is no key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made_at: Option<String>,
}

/// A recovery of an org that was started with its recovery key and waits (docs/protocol.md, "Recovery
/// key"). Until it takes effect, the root cancels it by signing any version of the org.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct StartedRecovery {
    /// When it takes effect on this node (`RECOVERY_WAIT_SECONDS` after this node took the start). Absent
    /// when this node keeps no record of when it took it, so it does not take the finish either.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes_effect_at: Option<String>,
    /// The fingerprint of the root key it moves the org to; absent when it keeps the root key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_root_key: Option<String>,
    /// Whether it replaces the recovery key.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(type = "boolean")]
    pub replaces_recovery_key: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct TeamRef {
    pub id: Id,
    pub label: String,
    pub location: TeamLocation,
    /// The viewer's name in the team runtime. Absent when the team does not address the viewer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewer: Option<String>,
    /// The team's repository on github.com, written `owner/name`, so that a client links a bare `#123` in the team's
    /// text to its issue or pull request. Given only for a team on this node that has exactly one repository and no
    /// other GitHub host; absent for one with none or several, for a GitHub Enterprise Server, for a team on
    /// another node (this node does not know where it delivers from), and in a guest's `Me`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TeamLocation {
    /// The team runs on this node.
    Local,
    /// The team runs on another node; this node keeps a replica.
    Remote,
}

/// A team's view as the client needs it: the view, who the viewer is in it, and how fresh it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct TeamSnapshot {
    pub view: TeamView,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewer: Option<String>,
    /// The ids of the requests that are the viewer's to decide, by the rule in "Requests"
    /// (docs/protocol.md). Clients use this instead of working it out from `to`.
    pub mine: Vec<String>,
    /// The `id`s of the team's people whose `waitingOn` is the viewer (see "People" in docs/protocol.md).
    pub waiting_on_viewer: Vec<String>,
    /// For each of the viewer's `mine` requests that is addressed to a seat or an external party the viewer
    /// answers for: the request id and the label of whom it is for, exactly as the org
    /// definition has it, so that a client can say "Answer for <label>". Left out when there is none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(as = "Option<std::collections::BTreeMap<String, String>>", optional)]
    pub relayed_for: BTreeMap<String, String>,
    /// Which of the view's `people` are agents of the org: each one's runtime name and the org agent's id, ordered by
    /// name (see `agentParties` in "TeamView", docs/protocol.md). For a team on another node only the parties that this
    /// node's own definition places in the team's unit. An org agent that more than one participant names is left out with
    /// all of them. Left out when there is none, and for a guest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<crate::view::AgentParty>>", optional)]
    pub agent_parties: Vec<crate::view::AgentParty>,
    /// Which of the view's `people` are people of the org: each one's runtime name and the org person's id, ordered by
    /// name (see `personParties` in "TeamView", docs/protocol.md). For a team on another node only the parties that this
    /// node's own definition puts in the team (`ChartMember.team`). A person that more than one participant names is
    /// left out with all of them. Left out when there is none, for a guest, and for a team whose node does not say it:
    /// a client draws no state for a person who is not named here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<crate::view::PersonParty>>", optional)]
    pub person_parties: Vec<crate::view::PersonParty>,
    /// The ids of the requests this node filed for broken rules in the team, by its record (see "When a rule breaks" in
    /// docs/protocol.md): a client shows a request as the node's rule request only when its id is here, never by its
    /// `from`. Only for a team on the reader's own node; it never crosses nodes. Left out when there is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub rule_requests: Vec<String>,
    /// The requests the viewer has put off, by id, which are then left out of `mine` (see "Holding a request" in
    /// docs/protocol.md). Only when the client asks for them apart; left out when there is none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(
        as = "Option<std::collections::BTreeMap<String, crate::holds::RequestHold>>",
        optional
    )]
    pub held: BTreeMap<String, crate::holds::RequestHold>,
    /// The requests the viewer is in talk about, by id, which are then left out of `mine`; those on the team's turn are
    /// in the view's requests too (see "Requests in talk" in docs/protocol.md). Only when the client asks for them
    /// apart; left out when there is none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(
        as = "Option<std::collections::BTreeMap<String, crate::request_talk::RequestInTalk>>",
        optional
    )]
    pub in_talk: BTreeMap<String, crate::request_talk::RequestInTalk>,
    pub source: SnapshotSource,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum SnapshotSource {
    /// Read from the team runtime just now.
    Local,
    /// The last replica this node read from the team's node. `error` is the last failed read, if the
    /// most recent read failed; the view is then older than `triedAt`.
    #[serde(rename_all = "camelCase")]
    Replica {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        fetched_at: Option<Timestamp>,
        tried_at: Timestamp,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        error: Option<String>,
        /// Why that read failed, as a code (docs/protocol.md, "Reason codes"): a client says it in its viewer's
        /// language and draws no `error` when it has one. Left out with no `error`, and by a node that gives none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        error_code: Option<crate::reason::ReasonCode>,
    },
}

/// The longest `title` and `choiceLabel`, in characters.
pub const MAX_NOTE: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct DecisionResult {
    pub outcome: DecisionOutcome,
    /// Why a decision was queued.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DecisionOutcome {
    /// Applied to a team on this node.
    Applied,
    /// Delivered to the team's node, which applied it.
    Delivered,
    /// The team's node could not be reached; the signed decision waits in this node's outbox.
    Queued,
}

/// A source of funding of the account, such as a subscription.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct Funding {
    pub id: Id,
    pub label: String,
    pub kind: FundingKind,
    /// Usage windows that could be read. Empty when the usage is unknown.
    pub windows: Vec<UsageWindow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_at: Option<Timestamp>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FundingKind {
    Subscription,
    ApiKey,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct UsageWindow {
    pub name: UsageWindowName,
    /// The window's length: 5 for `fiveHour`, 168 for `sevenDay`.
    pub length_hours: u32,
    /// Percent of the window used, rounded to an integer.
    pub utilization: u32,
    pub resets_at: Timestamp,
    /// Where the window is going, as the node's own client answer gives it (`Me.funding`); left out of what a node
    /// tells another node, and when the window's reset has passed (the reading is out of date).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forecast: Option<WindowForecast>,
}

/// What a window's use so far says of its reset (docs/protocol.md, "Where a window is going").
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct WindowForecast {
    /// Percent of the window used at its reset if the pace so far holds, rounded to an integer; it can pass 100.
    pub projected_at_reset: u32,
    /// When the window is full at that pace, when that is before its reset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub full_at: Option<Timestamp>,
    /// Whether the projection is from a pace: at least 2% of the window has passed and some of it is used. Without a
    /// pace the window is taken to end where it stands. Left out by a node that does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_pace: Option<bool>,
    pub status: WindowStatus,
}

/// Whether the use of a window will leave some of it unused, will use it, or will pass it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum WindowStatus {
    /// The window will end with a good part of it unused.
    Unused,
    /// The window will be used about as it is meant to be.
    OnPace,
    /// The window will be full before it resets.
    WillRunOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum UsageWindowName {
    FiveHour,
    SevenDay,
}

impl UsageWindowName {
    pub fn length_hours(self) -> u32 {
        match self {
            Self::FiveHour => 5,
            Self::SevenDay => 7 * 24,
        }
    }
}

/// The decisions the node's account made recently, newest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DecisionLog {
    pub entries: Vec<DecisionEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct DecisionEntry {
    /// The decision envelope's id.
    pub id: String,
    pub org: Id,
    pub team: Id,
    pub kind: EnvelopeKind,
    /// The request id or work item's item reference it answered.
    pub target: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice_label: Option<String>,
    /// Whom the decision was made for, when it answered for a seat or an external party. The node worked
    /// it out from the org and the team when it applied the decision; no client says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relayed_for: Option<RelayedFor>,
    /// The id of the device that signed the decision (`Device.id`), as the node verified it on the envelope; no
    /// client says it. Left out for a decision logged before the node kept it: a client says "signer not
    /// recorded" for those, and counts them for no device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signer: Option<Id>,
    pub decided_at: Timestamp,
    pub state: DecisionState,
    /// The request the decision answered, as the node read it when the decision was made, so that a client shows
    /// it once the request has left the team's view: its title, explanation or page, options and thread. Only in
    /// the answer for one decision (`GET /api/decisions/<id>`), never in the log; left out for a priority, a new
    /// ticket, a request the node had not read, and a decision logged before the node kept it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<crate::view::Request>,
}

/// The seat or external party a decision answered for: its id, and its label as the org's definition had it
/// when the decision was applied.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct RelayedFor {
    pub id: Id,
    pub label: String,
}

/// Where a decision went.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum DecisionState {
    /// Applied to a team on this node.
    Applied,
    /// Delivered to the team's node, which applied it.
    Delivered,
    /// Waiting in the outbox; the team's node has not been reached yet.
    #[serde(rename_all = "camelCase")]
    Queued {
        attempts: u32,
        next_at: Timestamp,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        last_error: Option<String>,
    },
    /// The team's node refused it; it will not be retried.
    Refused { message: String },
}

/// A decision signed by one of the account's devices, with notes for the decision log.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct SignedDecisionInput {
    pub envelope: Signed<Envelope>,
    /// The request's title, kept in the decision log for people to read (at most 200 characters).
    /// Never signed or sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The label of the chosen option, kept in the decision log like `title`. Only with a choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice_label: Option<String>,
}

/// A new device asking to be added. One of the account's devices (or, for the first device, the node's
/// terminal) adds it after the person compares the pairing codes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
#[ts(optional_fields)]
pub struct DeviceRequestInput {
    pub label: String,
    pub public_key: PublicKey,
    /// Where the asking device keeps its key: the iPhone and Mac apps `hardware`, a browser `browser`. The device that
    /// approves it signs this into the change, and an approver of a lower rank is held for the root (key custody,
    /// docs/protocol.md "Devices"). Left out by a client that says nothing, which is a `file` key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custody: Option<crate::org::Custody>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeviceRequest {
    pub label: String,
    pub public_key: PublicKey,
    /// The id the device gets when it is added: `d-` and the pairing code without dashes.
    pub device_id: Id,
    pub pairing_code: String,
    pub requested_at: Timestamp,
    /// Where the asking device says it keeps its key, as it asked; the approver sees it before it signs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub custody: Option<crate::org::Custody>,
    /// How the request reached the node, as the node admitted it: never from anything the request says. Left out for a
    /// request kept before the node recorded it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub via: Option<RequestVia>,
}

/// How a device request reached its home node. A direct local request (no sign-in, on the node's machine) is the one a
/// process of the node's OS user can make, so a screen says it plainly. A kind a client does not know is shown as
/// unknown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum RequestVia {
    /// Through Cloudflare Access, signed in with this email (lowercased).
    Access { email: String },
    /// Through the configured OIDC provider, as this subject.
    Oidc { subject: String },
    /// A direct local request on the node's machine.
    Local,
}

/// The account's devices in each org it belongs to, and the devices waiting to be added.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct DeviceList {
    pub orgs: Vec<OrgDevices>,
    pub requests: Vec<DeviceRequest>,
    /// Where and how to approve a device on this node's terminal. Only the node's owner is given it
    /// (the command holds the path of the running program, which can hold a user name).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<NodeInfo>,
}

/// What the owner needs to approve a device at this node's terminal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NodeInfo {
    /// The node's origin (`url` of its configuration).
    pub url: String,
    /// The absolute data directory the running node uses.
    pub data_dir: String,
    /// What to run on the node's machine to approve a device: the absolute path of the running
    /// program, `--dir` and the data directory unless it is `~/.agency`, and `device-add`, with a path
    /// that needs it quoted for a POSIX shell.
    pub command: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OrgDevices {
    pub org: Id,
    pub devices: Vec<Device>,
}

/// Where a device change went.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct DeviceChangeResult {
    pub outcome: DeviceChangeOutcome,
    /// Why a change was queued.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DeviceChangeOutcome {
    /// This node holds the org's root key and wrote the next version.
    Applied,
    /// The root's node wrote the next version; this node has it.
    Delivered,
    /// The root's node holds it until the owner signs it there (`agency root-sign`); `message` says so.
    Pending,
    /// The root's node could not be reached; the change waits in the outbox.
    Queued,
}

/// Which APNs host a device token belongs to: `sandbox` for development builds, `production` for
/// TestFlight and App Store builds. The app says which; the node never guesses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PushEnvironment {
    Production,
    Sandbox,
}

/// What a push notification is about: a request that waits for the owner, a device that asks to be
/// added, a decision of the owner's that the team's node refused, or an agent's reply to the owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PushEvent {
    Request,
    Device,
    Decision,
    /// A recovery of an org whose root is this node's account was started. Every token and browser gets
    /// it, whatever kinds it names: the owner must be able to cancel.
    Recovery,
    /// A change someone asked the root to sign waits for the owner's `agency root-sign`. A token that asks
    /// for `device` gets it too: a device to approve is the usual case.
    Root,
    /// An agent replied to the owner in a conversation. The notice names the agent, never the reply's text.
    Reply,
    /// A team's node has not answered this node for 24 hours, or answers again after a notice of that. The notice
    /// names the org and the team by id, how many teams wait on the node, and never what the node said.
    TeamNode,
    /// An agent's key signed a version of the org that the root's node took (`GET /api/orgs/<org>/history?by=agent`
    /// lists them): the owner is told, in words the node wrote from the difference and never in the agent's.
    Unit,
    /// A unit broke a rule of a plugin whose attachment names `notify` ("When a rule breaks"): the notice names the
    /// unit and the plugin, never the rule, a measure, a limit or a part of a read. A node takes it as one of a
    /// token's `events` only when it lists `ruleActions`.
    Rule,
}

/// What a token gets when it names no kinds (what a token got before kinds existed).
pub fn default_push_events() -> Vec<PushEvent> {
    vec![PushEvent::Request]
}

/// An APNs device token to register for the owner's notifications.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct PushTokenInput {
    /// The device token as hex.
    pub token: String,
    pub environment: PushEnvironment,
    pub label: String,
    /// The kinds of notification this token wants. Absent means `request` only; an empty list means
    /// none. Repeated kinds count once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub events: Option<Vec<PushEvent>>,
    /// The device (`Device.id` in the org definition) this registration belongs to. The node accepts it only
    /// for a current device of the account, and drops the registration when a definition removes that device.
    /// Absent for a registration that names none; it then stays until it is removed by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<Id>,
}

crate::debug_redacting!(PushTokenInput { environment, label, events, device } redacts [token]);

/// A registered device token. In a list, `token` holds only its last 8 characters.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PushToken {
    /// A hash of the token: what a DELETE can name when only the last 8 characters of the token are known.
    #[serde(default)]
    pub id: String,
    pub token: String,
    pub environment: PushEnvironment,
    pub label: String,
    pub registered_at: Timestamp,
    /// The kinds of notification it gets, in the order `request`, `device`, `decision`. A token stored
    /// before kinds existed reads as `request` only.
    #[serde(default = "default_push_events")]
    pub events: Vec<PushEvent>,
    /// When APNs last took a notice for this token; left out until it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_succeeded_at: Option<Timestamp>,
    /// The last time APNs did not, and why: its status and its reason code, or that it could not be reached;
    /// never any other words of it. Left out until there was one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_failure: Option<PushFailure>,
    /// The device it belongs to; left out for a token registered without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub device: Option<Id>,
    /// The guest whose app this is (docs/protocol.md, "Guests"): it gets only that member's request notices.
    /// Left out for the owner's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub guest: Option<GuestRef>,
}

crate::debug_redacting!(PushToken { id, environment, label, registered_at, events, last_succeeded_at, last_failure, device, guest } redacts [token]);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PushTokenList {
    pub tokens: Vec<PushToken>,
}

/// The node's VAPID public key, which a browser subscribes with (`applicationServerKey`), and a short
/// fingerprint of it. A subscription made with another key is void.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct VapidKey {
    /// Uncompressed P-256 point, base64url without padding.
    pub public_key: String,
    pub key_id: String,
}

/// A browser's Web Push subscription to register for the owner's notifications.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct PushSubscriptionInput {
    /// The push service's URL for this browser: `https`, on a host the node allows, at most 500 characters.
    pub endpoint: String,
    /// The browser's P-256 public key (65 octets, base64url without padding).
    pub p256dh: String,
    /// The browser's authentication secret (16 octets, base64url without padding).
    pub auth: String,
    pub label: String,
    /// The kinds of notification this subscription wants; as for `PushTokenInput`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub events: Option<Vec<PushEvent>>,
    /// The device (`Device.id` in the org definition) this registration belongs to. The node accepts it only
    /// for a current device of the account, and drops the registration when a definition removes that device.
    /// Absent for a registration that names none; it then stays until it is removed by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<Id>,
}

crate::debug_redacting!(PushSubscriptionInput { label, events, device } redacts [endpoint, p256dh, auth]);

/// A registered Web Push subscription. The keys are never given back, and `endpoint` is shortened to its
/// host and the last 8 characters of its path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PushSubscription {
    /// A hash of the endpoint: what a DELETE names.
    pub id: String,
    pub endpoint: String,
    pub label: String,
    pub registered_at: Timestamp,
    pub events: Vec<PushEvent>,
    /// The `keyId` of the node's VAPID key it was made with.
    pub key_id: String,
    /// When the push service last took a notice for this browser; left out until it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_succeeded_at: Option<Timestamp>,
    /// The last time the push service did not take one, and why (the host and the status it answered, or that it
    /// could not be reached; never what it said). Left out until there was one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_failure: Option<PushFailure>,
    /// The device it belongs to; left out for a subscription registered without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub device: Option<Id>,
}

/// A notice the push service did not take: when, and the reason the node can give without the service's words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PushFailure {
    pub at: Timestamp,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PushSubscriptionList {
    pub subscriptions: Vec<PushSubscription>,
}
