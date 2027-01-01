//! What a node says about itself, so an app or another node can check what it speaks before relying on
//! something new (docs/compatibility.md, "Discovery"). Readers ignore what they do not know: an answer is
//! read without `deny_unknown_fields`, and a capability is a plain string, so a newer node may list a name
//! this one has never heard of.
use crate::agent_unit_keys::AgentDelegation;
use crate::org::OrgDefinition;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use ts_rs::TS;

/// The `/fed/vN` versions this release serves.
pub const FEDERATION_VERSIONS: &[u32] = &[1];
/// The `agency/vN/<kind>` signed-text versions this release accepts and writes.
pub const SIGNED_TEXT_VERSIONS: &[u32] = &[1];
/// The `agency-runtime/N` versions this release speaks to a team runtime.
pub const RUNTIME_VERSIONS: &[u32] = &[1];
/// The Client API version this release serves, and the oldest one it still serves.
pub const CLIENT_API_CURRENT: u32 = 1;
pub const CLIENT_API_OLDEST: u32 = 1;

/// The Client API versions a node serves: its own, and the oldest it still answers as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClientApiRange {
    pub current: u32,
    pub oldest: u32,
}

/// The contract versions a node speaks, each a list so that two can be served side by side.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Contracts {
    pub federation: Vec<u32>,
    pub signed_text: Vec<u32>,
    pub runtime: Vec<u32>,
    pub client_api: ClientApiRange,
}

/// A release a node ran, and when it first did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReleaseRun {
    /// `MAJOR.MINOR.PATCH`.
    pub release: String,
    pub first_ran_at: String,
}

/// The most releases a node says it ran: its latest.
pub const MAX_RELEASE_RUNS: usize = 10;

/// `GET /api/about` and `GET /fed/v1/orgs/<org>/about`. The federation answer never has `oldestApp`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct About {
    /// The node's release, `MAJOR.MINOR.PATCH`.
    pub node: String,
    pub contracts: Contracts,
    /// The names of the optional features and signed fields this node understands. A reader ignores a name
    /// it does not know.
    pub capabilities: Vec<String>,
    /// For each platform (`ios`, `macos`, `android`, `windows`, `linux`), the oldest app version the node
    /// serves. Absent when the node sets no floor, which is always the case until a breaking Client API change
    /// needs one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oldest_app: Option<BTreeMap<String, String>>,
    /// The commit the node was built from. Only the Client API's answer carries it, and only when the build knew it;
    /// the federation answer never does, so a peer learns the release and not the exact commit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<Build>,
    /// Where a person signs out of the node's host name: a path of that host (Cloudflare Access's
    /// `/cdn-cgi/access/logout`) or an `https` address. Only the Client API's answer carries it, and only when the node
    /// has a sign-out: a node that lists `signOut` and leaves it out has none. The federation answer never does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_out: Option<String>,
    /// The latest releases the node ran, and when it first ran each. Only the federation answer carries it; a node
    /// that leaves it out has not said, which is not that it ran none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_runs: Option<Vec<ReleaseRun>>,
}

/// The commit a node's binary was built from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Build {
    /// The short commit, as git writes it.
    pub commit: String,
    /// Whether the tree had changes that were not committed when the node was built.
    pub dirty: bool,
}

impl Build {
    pub fn new(commit: impl Into<String>, is_dirty: bool) -> Self {
        Self {
            commit: commit.into(),
            dirty: is_dirty,
        }
    }
}

/// The most a node keeps of another node's `About`: this many versions of a contract and platforms, and this many
/// characters in any text of it.
pub const MAX_ENTRIES: usize = 64;
/// The most capability names a node keeps of another node's `About`. A node lists one for each feature added since the
/// first release, so the bound is far above that count, as the desktop client's is: it stops an answer of any size,
/// never a node that grows.
pub const MAX_CAPABILITIES: usize = 512;
pub const MAX_TEXT: usize = 64;
/// The most characters of `signOut`, which may carry a gateway's address with a query that names where to go next.
pub const MAX_SIGN_OUT: usize = 2048;

impl About {
    /// Whether this is an answer to keep: every text is short and without control characters, and no list
    /// is long. A node keeps what other nodes tell it, so it keeps no more than it can hold.
    pub fn check(&self) -> Result<(), String> {
        let is_text = |raw: &str| {
            !raw.is_empty() && raw.chars().count() <= MAX_TEXT && !raw.chars().any(char::is_control)
        };
        let contracts = &self.contracts;
        let versions = [
            &contracts.federation,
            &contracts.signed_text,
            &contracts.runtime,
        ];
        let floor = self.oldest_app.iter().flatten();
        if !is_text(&self.node)
            || self.build.as_ref().is_some_and(|one| !is_text(&one.commit))
            || self.sign_out.as_ref().is_some_and(|place| {
                place.is_empty()
                    || place.chars().count() > MAX_SIGN_OUT
                    || place.chars().any(char::is_control)
            })
            || versions.iter().any(|list| list.len() > MAX_ENTRIES)
            || self.capabilities.len() > MAX_CAPABILITIES
            || !self.capabilities.iter().all(|name| is_text(name))
            || self
                .oldest_app
                .as_ref()
                .is_some_and(|apps| apps.len() > MAX_ENTRIES)
            || !floor
                .into_iter()
                .all(|(platform, version)| is_text(platform) && is_text(version))
            || self.release_runs.iter().any(|runs| {
                runs.len() > MAX_ENTRIES
                    || !runs
                        .iter()
                        .all(|run| is_text(&run.release) && is_text(&run.first_ran_at))
            })
        {
            return Err("sent an answer beyond the limits".into());
        }
        Ok(())
    }

    /// What a node of this release says: its version, every contract this release speaks, and every
    /// capability it has. No floor for apps.
    pub fn of_release(node: impl Into<String>) -> Self {
        Self {
            node: node.into(),
            contracts: Contracts {
                federation: FEDERATION_VERSIONS.to_vec(),
                signed_text: SIGNED_TEXT_VERSIONS.to_vec(),
                runtime: RUNTIME_VERSIONS.to_vec(),
                client_api: ClientApiRange {
                    current: CLIENT_API_CURRENT,
                    oldest: CLIENT_API_OLDEST,
                },
            },
            capabilities: Capability::ALL
                .iter()
                .map(|one| one.name().to_owned())
                .collect(),
            oldest_app: None,
            build: None,
            sign_out: None,
            release_runs: None,
        }
    }

    /// Whether the node lists `capability`.
    pub fn lists(&self, capability: Capability) -> bool {
        self.capabilities
            .iter()
            .any(|name| name == capability.name())
    }
}

/// Declares `Capability`, `Capability::ALL`, `name()`, `kind()` and `what()` from one line for each capability: its type
/// name, its wire name, its kind and what it is. Adding a capability is one line here, in the order of the wire names
/// (a test fails on one out of order), so that two added at once touch different lines; the table of
/// docs/compatibility.md and `testdata/about.sample.json` are written from these lines by
/// `AGENCY_WRITE_FIXTURES=1 cargo test -p agency-proto --lib about`, and a test fails while either is out of date. A
/// node lists them in this order.
macro_rules! capabilities {
    (
        $(#[$meta:meta])*
        $($variant:ident $wire:literal $kind:ident $doc:literal;)*
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub enum Capability {
            $(
                #[doc = $doc]
                $variant,
            )*
        }

        impl Capability {
            pub const ALL: [Capability; [$(Capability::$variant),*].len()] =
                [$(Capability::$variant),*];

            pub fn name(self) -> &'static str {
                match self {
                    $(Capability::$variant => $wire,)*
                }
            }

            /// Whether it names an optional field of a signed document or a feature.
            pub fn kind(self) -> CapabilityKind {
                match self {
                    $(Capability::$variant => CapabilityKind::$kind,)*
                }
            }

            /// What it is, as docs/compatibility.md says it.
            pub fn what(self) -> &'static str {
                match self {
                    $(Capability::$variant => $doc,)*
                }
            }
        }
    };
}

/// The two kinds of capability (docs/compatibility.md, "Capabilities").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapabilityKind {
    /// An optional field of a signed document: an older node refuses a version that carries it.
    SignedField,
    /// A route or a behavior: an older node answers 404 or ignores it.
    Feature,
}

impl CapabilityKind {
    /// The word of the table's "Kind" column.
    pub fn word(self) -> &'static str {
        match self {
            Self::SignedField => "signed field",
            Self::Feature => "feature",
        }
    }
}

capabilities! {
    /// An optional feature, or an optional field of a signed document that older nodes refuse. Names start at
    /// what came after the first release: every node has what the first release had. The meaning of each is in
    /// docs/compatibility.md ("Discovery"), whose table of them is written from these lines.
    Activity "activity" Feature r#"A team's activity feed."#;
    AgentKeys "agentKeys" Feature r#"An agent's own tools for the holder of an agent key the node's owner granted (agency#1167): `POST /fed/v1/teams/<org>/<team>/agents/<name>/ask`, `reply`, `close`, `move-ticket`, `talk-reply` and `agent-messages`, and `GET .../requests`, `.../directory` and `.../agent-messages`, each call signed with the key (see "Agent keys" in protocol.md). `agency mcp --key` refuses to start toward a node that does not list it."#;
    AgentMessageCopies "agentMessageCopies" Feature r#"The copy of the agent messages for the org's root (agency#1373): `GET /fed/v1/teams/<org>/<team>/agent-message-copies`, the agent messages the agents of a team on this node wrote and took in the last 7 days, with their text, to a signed read by the org's root account only (see "The copy for the root" in protocol.md). The root's node reads only the nodes that list it."#;
    AgentMessages "agentMessages" Feature r#"Conversations with agents: a device-signed message to a team's agent, the conversations the owner reads (`GET /api/conversations` and one conversation), and the push kind `reply` (see "Messages to agents" and "Push notifications" in protocol.md). A client offers "Talk to" and registers `reply` only toward a node that lists it; an older node refuses `reply` in `events` (400)."#;
    AgentSettings "agentSettings" SignedField r#"How an agent and a team work, in the org definition (agency#4633): `agents[].job`, `agents[].brief` and `agents[].runsOn` (`product`, `model`, `effort`), and `units[].team.practices`, written by the root key or by a key the root delegated a unit to, for what is in its reach (see "An agent's settings and a team's practices" in protocol.md). The root's node sets them only when every node of the org lists it."#;
    AgentTools "agentTools" Feature r#"An agent's tools on the node's own machine, which `agency mcp` calls over loopback: `POST /api/orgs/<org>/teams/<team>/agents/<name>/ask`, `reply` and `talk-reply`, and `GET .../requests` and `.../directory` (see "Agents' tools" in protocol.md). `agency mcp` refuses to start toward a node that does not list it."#;
    AgentUnitKeys "agentUnitKeys" SignedField r#"An agent-held delegation: `root.agentDelegations` (a unit, the agent that holds its key, the key, the ids in its reach, `until`, the budget ceiling and the limits), `addedBy` on the units, agents and external parties the key adds, `retiredAgents`, and the `note` of the version it signs; the agent-key route `org-version`, the held `unitChange` and the `unit` notice (see "An agent-held delegation" in protocol.md). The root's node sets a delegation only when every node of the org lists it."#;
    AgentUnitLimitsOptional "agentUnitLimitsOptional" SignedField r#"An agent-held delegation whose limits on counts (`perHour`, `perDay`, `removalsPerVersion`, `removalsPerHour`) are each optional and unbounded: one left out is no limit (agency#4216; see "An agent-held delegation" in protocol.md). A node without it refuses a delegation that leaves one out or sets one past 30, 200, 50 or 100, so the root's node writes such a delegation only when every node of the org lists it."#;
    AgentUnitTeamNodes "agentUnitTeamNodes" SignedField r#"The rule that a version of an agent's unit key which places a team on a node that runs no team of the org (the version it follows decides) is the root's to sign: the node refuses it as a version of that key, however it was marked (agency#3525; see "An agent-held delegation" in protocol.md). It is used by every org with a delegation, so the root's node sets a delegation only when every node of the org lists it: a node without it would take such a version as marked."#;
    AgentUnitWholeSubtree "agentUnitWholeSubtree" SignedField r#"An agent-held delegation whose reach is the whole subtree (`wholeSubtree`), read from each version: the units below the unit and the agents in it and below, the ones added or moved in later too, with no list of them; and the rule that a version which removes a unit, an agent or an external party that a delegation's list names takes it out of the list in the same step, which a version of the holder's key may do to its own delegation and those above it (agency#4597; see "An agent-held delegation" in protocol.md). A node without it refuses such a delegation, and a holder's version that shortens a list, so the root's node writes and marks them only when every node of the org lists it."#;
    AimChanges "aimChanges" Feature r#"The owner's app sets or takes out the aim of a project (`teams[].plan.aims`): `POST /api/orgs/<org>/teams/<team>/aims` and `POST …/aims/clear`, which the root's node holds for `agency root-sign` like a device change (see "An aim, from the owner's client" under "Pending root changes" in protocol.md). A client offers the action only toward a node that lists it; an older node answers 404. It is apart from `orgAims`, which says that every node of the org reads aims in a version."#;
    AndroidAppLinks "androidAppLinks" Feature r#"The Android app's sign-in: `GET /.well-known/assetlinks.json` from `access.androidApp`, and the handoff's `via=link` for it (see "App sign-in" in protocol.md). It says the release knows them, not that the owner set `access.androidApp`: until then the file answers 404 and the link opens in the browser."#;
    AppliedDecisions "appliedDecisions" Feature r#"The lasting record of the decisions a team's node applied, for the node's owner: `GET /api/orgs/<org>/teams/<team>/applied-decisions`, the lines `agency decisions --json` prints (see "The decision record" in protocol.md)."#;
    Assign "assign" Feature r#"A decision that sets who holds a task: the envelope kind `assign`, applied by the team's node for the team's owner through the runtime's `assign` op (see "Changing a task's status and assignee" in protocol.md). A client signs one only toward a node that lists it and only where a ticket has `assignWith`: the home node, and for a team on another node that node, which the home node answers for the client (it gives that team's tickets without `assignWith` and names the team in `assignUnavailable` of the tickets answer, while the team's node was read lately without the capability). A node does not keep one for a team on a node that lacks it."#;
    Budget "budget" Feature r#"A team's weekly budget status: `GET /api/orgs/<org>/teams/<team>/budget`."#;
    ClaimLinkMaking "claimLinkMaking" Feature r#"The owner's app makes a seat's claim link: `POST /api/orgs/<org>/seats/<seat>/claim-link` (see "Claim link" in protocol.md). A client offers it where the org's members answer gives `canInvite`, which only a node with this route gives."#;
    ClaimLinkStatus "claimLinkStatus" Feature r#"On the root node the owner reads the state and deadline of an open seat's invitation with `GET /api/orgs/<org>/seats/<seat>/claim-link-status`. Without this feature the client omits the state. Link creation uses its own feature, `claimLinkMaking`."#;
    ClaimLinks "claimLinks" Feature r#"A person with no node of their own redeems a seat's claim link: `GET` and `POST /api/claim` (see "Claim link" in protocol.md)."#;
    Convergence "convergence" Feature r#"Which version of each org's definition the node holds, when it took it, and each of its teams' state: `GET /fed/v1/orgs/<org>/convergence` for the org's members, and the home node's view of every node of the org for its owner, `GET /api/orgs/<org>/convergence` (see "Convergence" in protocol.md). A home node asks only the nodes that list it."#;
    ConversationSearch "conversationSearch" Feature r#"`POST /api/conversations/search` with `{ "q": <text> }` (1 to 100 characters): the list of `GET /api/conversations` with only the agents whose name, team or kept entries hold the text, each with `hit`, the newest entry that does (see "The list of conversations" in protocol.md). The text is in the body and the node never logs it. A client shows a search of messages only toward a node that lists this, and never searches the entries itself."#;
    ConversationUnread "conversationUnread" Feature r#"`unread` on each agent of `GET /api/conversations` (the agent's replies the account has not read), and the read mark that moves it: `POST /api/orgs/<org>/teams/<team>/conversations/<target>/read` with `{ "through": <entry id> }` (see "The list of conversations" in protocol.md). The mark is the account's, so a reply read on one device is read on the others. A client shows a count only toward a node that lists it, and never counts replies itself."#;
    CreateTicket "createTicket" Feature r#"A decision that creates a ticket on a team's board: the envelope kind `createTicket`, applied by the team's node for the team's owner through the runtime's `createTicket` op, which makes one ticket for each envelope id (see "Creating a ticket" in protocol.md). A client signs one only toward a node that lists it and only where a ticket has `createWith`: the home node, and for a team on another node that node, which the home node answers for the client (it gives that team's tickets without `createWith` and names the team in `createUnavailable` of the tickets answer, while the team's node was read lately without the capability). A node does not keep one for a team on a node that lacks it."#;
    DeviceCustody "deviceCustody" SignedField r#"`people[].devices[].custody` in the org definition: where a device's key is kept (`hardware`, `browser`, `file`; see "Devices" in protocol.md). The root signs a version with it only when every node of the org lists it. A device without it counts as `file`."#;
    DeviceRename "deviceRename" Feature r#"A device change that renames one of the account's devices: the op `rename` with the device's id and the new label (see "Devices" in protocol.md). The root's node takes it like an add or a remove, and holds it for the root's presence when the device is kept better than the key that signs it. A client shows the rename action only when the node lists it."#;
    DraftPresence "draftPresence" Feature r#"The owner approves a draft of the org where the root key asks for their presence: with `?presence=screen` on the draft routes, the node takes the approval, puts up the key's prompt on its own screen and answers `202`, and `GET /api/orgs/<org>/draft/asked/<once>` says where the prompt stands (see "A draft where the root key asks for the owner's presence" in protocol.md). A client sends the query only toward a node that lists it: an older node ignores the query and refuses such a key (409)."#;
    Effort "effort" Feature r#"Where a team's tokens went, by work type: `GET /api/orgs/<org>/effort` and `GET /fed/v1/teams/<org>/<team>/effort`."#;
    FirstDeviceApproval "firstDeviceApproval" Feature r#"A person's first device in an org approved from a hardware device they have in another org whose root key is on the same node: `POST /api/devices/first`, which the home node checks and then signs with the account key, as `agency device-add` does (see "A first device, from another org's device" under "Devices" in protocol.md). A client offers it only toward a node that lists it, and only from a device whose key is kept in hardware."#;
    FundingForecast "fundingForecast" Feature r#"The owner's forecast of where each of this node's funding sources is going: `GET /api/funding/forecast` (see "Funding forecast" in protocol.md). `agency mcp --reads-numbers` refuses to start toward a node that does not list it."#;
    FundingReads "fundingReads" Feature r#"A node's funding for the accounts its owner lists in `federation.fundingReaders`: `GET /fed/v1/orgs/<org>/funding` (see "Funding" in protocol.md). A home node asks only the nodes that list it."#;
    HeldApprovals "heldApprovals" Feature r#"The owner signs a change the root's node holds from one of their devices: `GET /api/orgs/<org>/root-changes/<id>/approval` and `POST …/approve` (agency#2794; see "An approval of a held change" in protocol.md). It says the release takes approvals, not that the owner turned them on (`agency root-approvals`). A client offers to approve toward a node that lists it, or that gives the owner `rootApprovals` in `/api/me`, as a release from before the name does."#;
    HeldChangeDetails "heldChangeDetails" Feature r#"`changeDetails` on a held `unitChange` in `rootChanges`: what each of its `changes` does as fields, one for each line and in the same order, as the history gives them (see "Pending root changes" in protocol.md). The name says only that the node gives them. A client goes by the field itself: where a change has none, it shows the node's sentences."#;
    History "history" Feature r#"An org's change history for the node's owner: `GET /api/orgs/<org>/history`, the entries of `agency audit --json`."#;
    HostedMembers "hostedMembers" SignedField r#"`people[].hostedBy`: a member with no node of its own, hosted by the root's node, with no `publicKey`."#;
    KpiChanges "kpiChanges" Feature r#"The owner's app states a new KPI of the org (`kpis[]`): `POST /api/orgs/<org>/kpis`, which the root's node holds for `agency root-sign` as it does a target (see "A KPI, from the owner's client" in protocol.md)."#;
    KpiSources "kpiSources" Feature r#"A KPI that takes its numbers from an output of an attached plugin: `GET /api/orgs/<org>/kpi-sources` and `PUT`/`DELETE /api/orgs/<org>/kpis/<kpi>/source`, and `outputs` of each plugin in `GET /api/plugins` (see "A KPI's numbers from a plugin" in protocol.md). A client offers the link only toward a node that lists it; an older node answers 404."#;
    LoopbackSignIn "loopbackSignIn" Feature r#"The desktop app's sign-in: the handoff's `via=loopback` with a port, confirmed by the owner on a page of the node before the redirect to `http://127.0.0.1:<port>/callback` (see "App sign-in" in protocol.md). It says the release knows it, not that the owner set `access.allowLoopbackSignIn`: until then `via=loopback` answers 400, naming the setting."#;
    Members "members" Feature r#"The org's members, their devices, its open seats and its held changes, for the owner: `GET /api/orgs/<org>/members`."#;
    MessagesFromAgents "messagesFromAgents" Feature r#"Agent messages between teams (agency#1373): `POST /fed/v1/teams/<org>/<team>/agent-notices/<fromTeam>/<id>`, which the node takes only after it has read the message back from the node the definition places `fromTeam` on, and `GET /fed/v1/teams/<org>/<team>/agent-messages/<id>`, where it gives back what an agent of its own team wrote (see "Agent messages" in protocol.md). A node that does not list it answers both with the 404 of a route it does not have."#;
    OrgAims "orgAims" SignedField r#"`teams[].plan.aims`: the epics a plan aims at a KPI."#;
    OrgChart "orgChart" Feature r#"The org's chart, worked out by the node: `GET /api/orgs/<org>/chart` (see "Org chart" in protocol.md)."#;
    OrgExternals "orgExternals" SignedField r#"`externals`: people the org works with who never take a seat."#;
    OrgKpiShown "orgKpiShown" SignedField r#"`kpis[].shownToTeams`: a KPI whose latest number the node may hand to the harness of a team whose plan aims at it (see "Figures for a team's harness" in protocol.md)."#;
    OrgKpis "orgKpis" SignedField r#"`kpis`: what the org measures."#;
    OrgNodeProof "orgNodeProof" SignedField r#"`nodes[].proof`: the keys a team's runtime takes a node's proof from, and whether it asks for one (see "The org's nodes" in protocol.md). The root's node sets it only when every node of the org lists it."#;
    OrgNodes "orgNodes" SignedField r#"The org's nodes in its definition (agency#4633): `nodes[]`, each with its `origin`, `label`, the kind of `runtime` it runs teams with, and its `funding` (`sevenDayThreshold`, and the `readers` who may read its funding, each pinned to a key's fingerprint), written by the root key alone (see "The org's nodes" in protocol.md). The root's node sets them only when every node of the org lists it."#;
    OrgPermissions "orgPermissions" Feature r#"What one member or agent may do, for display on the org owner's page: `GET /api/orgs/<org>/permissions/<kind>/<id>`."#;
    OrgPlan "orgPlan" SignedField r#"`teams[].plan` in the org definition: what the org intends for a team."#;
    OrgProgress "orgProgress" Feature r#"How the org is doing in one read, for the node's owner: `GET /api/orgs/<org>/progress` (see "Progress" in protocol.md). `agency mcp --reads-numbers` refuses to start toward a node that does not list it."#;
    OrgRecovery "orgRecovery" SignedField r#"`root.recovery` and `root.pending`: the org's recovery key, and a recovery that was started and waits."#;
    OrgSeats "orgSeats" SignedField r#"`seats`: places in the org that no one has taken yet (see Seat in the glossary), and the seats a member took: `people[].formerly` and `people[].askAbout`."#;
    Outcomes "outcomes" Feature r#"The owner's numbers and the readings of them."#;
    PeerRequestTalk "peerRequestTalk" Feature r#"A team's node answers `GET /fed/v1/teams/<org>/<team>/requests-in-talk`: the requests on the team's turn that the reader is in talk about, which no view of another node holds (see "Requests in talk" in protocol.md). A reader's node asks only a node that lists it."#;
    Plugins "plugins" Feature r#"The owner's plugins: the list of what `config.json` makes available, the switches, the attachments to units, the panels of a unit and the marks of an org (`GET /api/plugins`, `POST /api/plugins/<plugin>/on|off`, `PUT`/`DELETE /api/orgs/<org>/units/<unit>/plugins/<plugin>`, `GET /api/orgs/<org>/units/<unit>/plugins`, `GET /api/orgs/<org>/plugins`; see "Plugins" in protocol.md). A client offers the plugin row and the panels only toward a node that lists it: from one that does not there is no row, which is not the empty list. The org tree marks a unit by an attachment's `marked` alone, never by its `broken` count: an attachment without `marked` (no node that lists `plugins` answers one, but a reader keeps to this) marks nothing, since a mark is the owner's choice."#;
    Prioritize "prioritize" Feature r#"A decision that sets a ticket's priority: the envelope kind `prioritize`, applied by the team's node for the team's owner through the runtime's `prioritize` op (see "Setting a ticket's priority" in protocol.md). A client signs one only toward a node that lists it: its home node, and for a team on another node that node, which the home node answers for the client (it gives that team's tickets without `prioritizeWith` and names the team in `prioritizeUnavailable` of the tickets answer, while the team's node was read lately without the capability). A node does not keep one for a team on a node that lacks it."#;
    ProjectDoneWindows "projectDoneWindows" Feature r#"Each project of `GET /api/orgs/<org>/progress/projects` says how many of its done tasks became done in each window: `doneCounts` (see "Progress by project" in protocol.md)."#;
    ProjectProgress "projectProgress" Feature r#"How far each project moved in the last 24 hours, in five windows, for the node's owner: `GET /api/orgs/<org>/progress/projects` (see "Progress by project" in protocol.md)."#;
    PushDevice "pushDevice" Feature r#"`device` in a push registration (an APNs token or a Web Push subscription), and a registration dropped with the device it names."#;
    ReadAudience "readAudience" Feature r#"A signed read that names the node it is made for: the `x-agency-audience` header and the `agency/v2/read` signed text (see "Signed reads" in protocol.md)."#;
    RecoveryNode "recoveryNode" SignedField r#"`root.pending.node`: the node where a started recovery's new root key was made, which the org's other nodes send to once the recovery is finished (see "Recovery key" in protocol.md)."#;
    RequestHolds "requestHolds" Feature r#"A person puts off a request that waits for them: `POST` and `DELETE /api/orgs/<org>/teams/<team>/requests/<id>/hold`, and `held` in `GET /api/orgs/<org>/teams/<team>/view?holds=apart` (see "Holding a request" in protocol.md). A node without it lists every waiting request in `mine`."#;
    RequestPages "requestPages" Feature r#"`page` in a request's explanation: its main body as a whole HTML page with its CSS and scripts, and a plain-text `fallback`, which the node checks for shape and limits only (see "Request pages" in protocol.md); and `GET /api/page-libs?url=<address>`, where the home node serves the file of a library a page names, fetched once by its exact address from the three CDNs of the list and pinned to the bytes first served, so that no client reaches a library's CDN. A client draws a page only toward a node that lists it, and shows `context` (which holds the fallback when the author left it empty) otherwise."#;
    RequestTalk "requestTalk" Feature r#"A person reads the requests they are in talk about apart from the ones that wait for them: `inTalk` in `GET /api/orgs/<org>/teams/<team>/view?talk=apart`, and `POST /api/orgs/<org>/teams/<team>/requests/<id>/seen` (see "Requests in talk" in protocol.md). A node without it lists a request the author has replied to in `mine` again."#;
    RichRequests "richRequests" Feature r#"`explanation` on a request: a summary, the background and typed parts that the apps draw (see "Rich requests" in protocol.md). The node keeps and serves it with the team's view; a client that does not list it shows `context`, which holds the same content as plain text. A part type added later, such as `mock`, needs no capability of its own: a node or an app that does not know it leaves the part out and keeps the rest, and its words are in `context`."#;
    RuleActions "ruleActions" Feature r#"The broken rule's actions `notify` (the push kind `rule`) and `request` (a request of the node's own, from the reserved name `rules`) in an attachment's `onBroken`, and `rule` in a push token's or subscription's `events` (see "When a rule breaks" in protocol.md)."#;
    SetStatus "setStatus" Feature r#"A decision that sets a task's status: the envelope kind `setStatus`, applied by the team's node for the team's owner through the runtime's `setStatus` op (see "Changing a task's status and assignee" in protocol.md). A client signs one only toward a node that lists it and only where a ticket has `statusWith`: the home node, and for a team on another node that node, which the home node answers for the client (it gives that team's tickets without `statusWith` and names the team in `statusUnavailable` of the tickets answer, while the team's node was read lately without the capability). A node does not keep one for a team on a node that lacks it."#;
    SignOut "signOut" Feature r#"`signOut` in `GET /api/about`: where a person signs out of the node's host name, by the sign-in the node is set up with (Cloudflare Access's `/cdn-cgi/access/logout`, or the gateway's sign-out that `oidc.signOutUrl` names), and absent when it has none (see "Discovery" in protocol.md). A client draws a sign-out only where the node says one; toward a node that does not list it, it cannot tell, and draws Access's path as before."#;
    TalkCustodyChanges "talkCustodyChanges" Feature r#"The owner's app says which devices may write to a team's agents (`units[].team.talk`): `POST /api/orgs/<org>/teams/<team>/talk-custody`, which the root's node holds for `agency root-sign` as it does a target, and always when it lets browsers write (see "Who may write, from the owner's client" under "Pending root changes" in protocol.md). A client offers the action only toward a node that lists it; the signing also needs `teamTalkCustody` of every node of the org."#;
    TargetChanges "targetChanges" Feature r#"The owner's app sets, changes or takes out a unit's target (`units[].targets`): `POST /api/orgs/<org>/units/<unit>/targets` and `POST …/targets/clear`, which the root's node holds for `agency root-sign` as it does an aim (see "A target, from the owner's client" under "Pending root changes" in protocol.md). A client offers the action only toward a node that lists it; an older node answers 404. It is apart from `unitTargets`, which says that every node of the org reads targets in a version."#;
    TeamNodeNotices "teamNodeNotices" Feature r#"The push kind `teamNode`: a team's node that has not answered the owner's node for 24 hours, and the same node answering again (see "Push notifications" in protocol.md). A client registers `teamNode` in `events` only toward a node that lists it; an older node refuses it in `events` (400)."#;
    TeamParticipants "teamParticipants" SignedField r#"`units[].team.owner` and `units[].team.participants`: the member a team's unaddressed requests go to, and the participant name of each agent and party of the org in the team, set by the root key alone and read by the team's node in place of its own `teams[].owner` and `teams[].people` (see "A team's owner and participants" in protocol.md). The root's node sets them only when every node of the org lists it."#;
    TeamTalkCustody "teamTalkCustody" SignedField r#"`units[].team.talk.custody`: which devices may write to a team's agents, `["hardware"]` or `["hardware", "browser"]`, set by the root key alone and read by the team's node and its harness (see "Who may write to a team's agents" in protocol.md). The root's node sets it only when every node of the org lists it."#;
    TeamWorkingSettings "teamWorkingSettings" SignedField r#"A team's working settings, in the org definition (agency#5253): `units[].team.workingSettings`, named sections, each a JSON value the team's runtime reads and the node does not read inside, written by the root key or by a key the root delegated a unit to, for the teams in its reach, and handed to a harness that lists the feature `workingSettings` in `applySettings` (see "A team's working settings" in protocol.md). The root's node sets them only when every node of the org lists it."#;
    Tickets "tickets" Feature r#"A team's tickets, for the owner's screen of all the work: `GET /api/orgs/<org>/tickets` and `GET /fed/v1/teams/<org>/<team>/tickets` (see "Tickets" in protocol.md). A node reads a team on another node only from a node that lists it."#;
    Timeline "timeline" Feature r#"The changes of an agent's timeline, which its harness's hooks send: `POST /api/orgs/<org>/teams/<team>/agents/<name>/timeline` over loopback, or `POST /fed/v1/teams/<org>/<team>/agents/<name>/timeline` signed with the agent's key (see "Timeline" in protocol.md). A node without it answers `agency timeline send` 404."#;
    Timelines "timelines" Feature r#"The timelines of a team's agents, for a member: `GET /api/orgs/<org>/teams/<team>/timelines` and `GET /fed/v1/teams/<org>/<team>/timelines` (see "Timeline" in protocol.md). A node without it answers both 404; a reader's node does not ask a team's node without it."#;
    UnitBudgetChanges "unitBudgetChanges" Feature r#"The owner's app sets, changes or takes away a unit's weekly budget (`units[].weeklyBudgetUsd`): `POST /api/orgs/<org>/units/<unit>/budget` and `POST …/budget/clear`, which the root's node holds for `agency root-sign` as it does a target (see "A unit's budget, from the owner's client" under "Pending root changes" in protocol.md). A client offers the action only toward a node that lists it; the signing also needs `unitBudgets` of every node of the org."#;
    UnitBudgets "unitBudgets" SignedField r#"`units[].weeklyBudgetUsd`: the weekly budget of a unit that has no plan, in an org written in units (see "Org definition" in protocol.md), and how this week stands against the budgets of the units: `GET /api/orgs/<org>/budget`. The root's node sets one only when every node of the org lists it."#;
    UnitKeys "unitKeys" SignedField r#"A unit's own key: `root.delegations` (a unit, the account of the person who holds its key, the key, and quotas of units and agents) and `root.sequencer`, the key the root's node marks a unit-signed version with; the version a unit's key signs for the changes below its unit (`unit` and `sequence` beside its signature), see "A unit's own key" in protocol.md. The root's node sets a delegation or the sequencer key only when every node of the org lists it."#;
    UnitNotices "unitNotices" Feature r#"The push kind `unit`: a version of the org that an agent's unit key signed and the root's node took, told to the owner in words the node wrote from the difference (see "Push notifications" in protocol.md)."#;
    UnitReadings "unitReadings" Feature r#"Where the targets of a unit and of the units below it stand by each unit's own numbers, for the node's owner: `GET /api/orgs/<org>/units/<unit>/readings` (see "A unit's readings" in protocol.md)."#;
    UnitShape "unitShape" SignedField r#"The org definition written in units: `shape`, `units`, `agents`, `head`, `people[].unit`, `people[].kind` and `seats[].unit`, and the version that moves an org to it (see "Org definition" in protocol.md)."#;
    UnitTargets "unitTargets" SignedField r#"`units[].targets`: a value that a KPI should reach by a date, set for a unit by the root key (see "A unit's targets" in protocol.md)."#;
    ViewUnchanged "viewUnchanged" Feature r#"A team's view read with a tag: the answer's `ETag`, and `304` with no body for a read whose `If-None-Match` is the tag of the answer (see "TeamView" in protocol.md). A reader sends the tag only to a node that lists it."#;
    WebPush "webPush" Feature r#"A browser's Web Push subscriptions, and the notices sent to them."#;
}

impl Capability {
    /// The capability a name stands for, or `None` for one this release does not know.
    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|one| one.name() == raw)
    }

    /// The capabilities a reader needs to read `definition`: one for each optional field it carries. A
    /// node refuses a version with a field it does not know, so the root checks these before signing.
    pub fn used_by(definition: &OrgDefinition) -> BTreeSet<Capability> {
        let plans: Vec<crate::org::TeamPlan> =
            definition.teams().filter_map(|team| team.plan).collect();
        let mut used = BTreeSet::new();
        if definition.is_in_units() {
            used.insert(Capability::UnitShape);
        }
        if definition
            .units()
            .any(|unit| unit.weekly_budget_usd.is_some())
        {
            used.insert(Capability::UnitBudgets);
        }
        for plan in plans {
            used.insert(Capability::OrgPlan);
            if !plan.aims.is_empty() {
                used.insert(Capability::OrgAims);
            }
        }
        if !definition.kpis.is_empty() {
            used.insert(Capability::OrgKpis);
        }
        if definition.kpis.iter().any(|kpi| kpi.shown_to_teams) {
            used.insert(Capability::OrgKpiShown);
        }
        if definition.units.iter().any(|unit| !unit.targets.is_empty()) {
            used.insert(Capability::UnitTargets);
        }
        if definition
            .units
            .iter()
            .any(|unit| unit.team.as_ref().is_some_and(|team| team.talk.is_some()))
        {
            used.insert(Capability::TeamTalkCustody);
        }
        if definition
            .units
            .iter()
            .any(|unit| unit.team.as_ref().is_some_and(|team| team.owner.is_some()))
        {
            used.insert(Capability::TeamParticipants);
        }
        if uses_agent_settings(definition) {
            used.insert(Capability::AgentSettings);
        }
        if definition.units.iter().any(|unit| {
            unit.team
                .as_ref()
                .is_some_and(|team| !team.working_settings.is_empty())
        }) {
            used.insert(Capability::TeamWorkingSettings);
        }
        if !definition.nodes.is_empty() {
            used.insert(Capability::OrgNodes);
        }
        if definition.nodes.iter().any(|node| node.proof.is_some()) {
            used.insert(Capability::OrgNodeProof);
        }
        let root = &definition.root;
        let has_added = definition.units.iter().any(|one| one.added_by().is_some())
            || definition
                .agents()
                .iter()
                .any(|one| one.added_by().is_some())
            || definition
                .externals
                .iter()
                .any(|one| one.added_by.is_some());
        if !root.agent_delegations.is_empty() || !definition.retired_agents.is_empty() || has_added
        {
            used.insert(Capability::AgentUnitKeys);
        }
        if !root.agent_delegations.is_empty() {
            used.insert(Capability::AgentUnitTeamNodes);
        }
        if !root
            .agent_delegations
            .iter()
            .all(AgentDelegation::has_bounded_limits)
        {
            used.insert(Capability::AgentUnitLimitsOptional);
        }
        if root.agent_delegations.iter().any(|one| one.whole_subtree) {
            used.insert(Capability::AgentUnitWholeSubtree);
        }
        if root.sequencer.is_some() || !root.delegations.is_empty() {
            used.insert(Capability::UnitKeys);
        }
        if root.recovery.is_some() || root.pending.is_some() {
            used.insert(Capability::OrgRecovery);
        }
        if root.pending.as_ref().is_some_and(|one| one.node.is_some()) {
            used.insert(Capability::RecoveryNode);
        }
        if !definition.seats.is_empty() {
            used.insert(Capability::OrgSeats);
        }
        if !definition.externals.is_empty() {
            used.insert(Capability::OrgExternals);
        }
        if definition.people.iter().any(|one| one.hosted_by.is_some()) {
            used.insert(Capability::HostedMembers);
        }
        let has_custody =
            |one: &crate::org::Person| one.devices.iter().any(|device| device.custody.is_some());
        if definition.people.iter().any(has_custody) {
            used.insert(Capability::DeviceCustody);
        }
        let took_a_seat =
            |one: &crate::org::Person| !one.formerly.is_empty() || !one.ask_about.is_empty();
        if definition.people.iter().any(took_a_seat) {
            used.insert(Capability::OrgSeats);
        }
        used
    }
}

/// Whether `definition` says how any agent or team works (capability `agentSettings`).
fn uses_agent_settings(definition: &OrgDefinition) -> bool {
    let agent_says = |agent: &crate::org_units::Agent| {
        agent.job.is_some() || agent.brief.is_some() || agent.runs_on.is_some()
    };
    let team_says = |unit: &crate::org_units::OrgUnit| {
        unit.team
            .as_ref()
            .is_some_and(|team| team.practices.is_some())
    };
    definition.agents.iter().any(agent_says) || definition.units.iter().any(team_says)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    const SAMPLE: &str = include_str!("../../../testdata/about.sample.json");
    const COMPATIBILITY: &str = include_str!("../../../docs/compatibility.md");
    const VECTORS: &str = include_str!("../../../testdata/vectors.json");

    /// The paths of the org definition's JSON that the first release (v0.1.0) already had, as far as the
    /// org vectors show them (`departments[].parent` and the `people[].devices` paths are there too, with no
    /// vector that carries them yet). A path a vector shows that is in neither list fails the test below.
    const FIRST_RELEASE: &[&str] = &[
        "at",
        "departments",
        "departments[].head",
        "departments[].id",
        "departments[].label",
        "departments[].parent",
        "label",
        "org",
        "people",
        "people[].account",
        "people[].department",
        "people[].devices",
        "people[].devices[].addedAt",
        "people[].devices[].id",
        "people[].devices[].label",
        "people[].devices[].publicKey",
        "people[].id",
        "people[].label",
        "people[].publicKey",
        "people[].role",
        "prev",
        "revoked",
        "root",
        "root.account",
        "root.publicKey",
        "teams",
        "teams[].department",
        "teams[].id",
        "teams[].label",
        "teams[].node",
        "version",
    ];

    /// The paths added after the first release, each with the capability a reader needs for it.
    const AFTER_FIRST_RELEASE: &[(&str, Capability)] = &[
        ("root.recovery", Capability::OrgRecovery),
        ("root.pending", Capability::OrgRecovery),
        ("root.pending.publicKey", Capability::OrgRecovery),
        ("root.pending.recovery", Capability::OrgRecovery),
        ("root.pending.node", Capability::RecoveryNode),
        ("externals", Capability::OrgExternals),
        ("people[].hostedBy", Capability::HostedMembers),
        ("people[].devices[].custody", Capability::DeviceCustody),
        ("externals[].askAbout", Capability::OrgExternals),
        ("externals[].id", Capability::OrgExternals),
        ("externals[].label", Capability::OrgExternals),
        ("externals[].relays", Capability::OrgExternals),
        ("people[].askAbout", Capability::OrgSeats),
        ("people[].formerly", Capability::OrgSeats),
        ("seats", Capability::OrgSeats),
        ("seats[].askAbout", Capability::OrgSeats),
        ("seats[].department", Capability::OrgSeats),
        ("seats[].id", Capability::OrgSeats),
        ("seats[].label", Capability::OrgSeats),
        ("seats[].relays", Capability::OrgSeats),
        ("kpis", Capability::OrgKpis),
        ("kpis[].currency", Capability::OrgKpis),
        ("kpis[].goodWhen", Capability::OrgKpis),
        ("kpis[].id", Capability::OrgKpis),
        ("kpis[].kind", Capability::OrgKpis),
        ("kpis[].label", Capability::OrgKpis),
        ("kpis[].shownToTeams", Capability::OrgKpiShown),
        ("kpis[].unit", Capability::OrgKpis),
        ("root.agentDelegations", Capability::AgentUnitKeys),
        ("root.agentDelegations[].unit", Capability::AgentUnitKeys),
        ("root.agentDelegations[].agent", Capability::AgentUnitKeys),
        (
            "root.agentDelegations[].publicKey",
            Capability::AgentUnitKeys,
        ),
        ("root.agentDelegations[].under", Capability::AgentUnitKeys),
        ("root.agentDelegations[].units", Capability::AgentUnitKeys),
        ("root.agentDelegations[].agents", Capability::AgentUnitKeys),
        (
            "root.agentDelegations[].externals",
            Capability::AgentUnitKeys,
        ),
        ("root.agentDelegations[].until", Capability::AgentUnitKeys),
        (
            "root.agentDelegations[].weeklyBudgetCeilingUsd",
            Capability::AgentUnitKeys,
        ),
        ("root.agentDelegations[].perHour", Capability::AgentUnitKeys),
        ("root.agentDelegations[].perDay", Capability::AgentUnitKeys),
        (
            "root.agentDelegations[].removalsPerVersion",
            Capability::AgentUnitKeys,
        ),
        (
            "root.agentDelegations[].removalsPerHour",
            Capability::AgentUnitKeys,
        ),
        (
            "root.agentDelegations[].wholeSubtree",
            Capability::AgentUnitWholeSubtree,
        ),
        ("retiredAgents", Capability::AgentUnitKeys),
        ("units[].addedBy", Capability::AgentUnitKeys),
        ("agents[].addedBy", Capability::AgentUnitKeys),
        ("externals[].addedBy", Capability::AgentUnitKeys),
        ("root.sequencer", Capability::UnitKeys),
        ("root.pending.sequencer", Capability::UnitKeys),
        ("root.delegations", Capability::UnitKeys),
        ("root.delegations[].unit", Capability::UnitKeys),
        ("root.delegations[].account", Capability::UnitKeys),
        ("root.delegations[].publicKey", Capability::UnitKeys),
        ("root.delegations[].units", Capability::UnitKeys),
        ("root.delegations[].agents", Capability::UnitKeys),
        ("shape", Capability::UnitShape),
        ("head", Capability::UnitShape),
        ("units", Capability::UnitShape),
        ("units[].id", Capability::UnitShape),
        ("units[].label", Capability::UnitShape),
        ("units[].parent", Capability::UnitShape),
        ("units[].head", Capability::UnitShape),
        ("units[].team", Capability::UnitShape),
        ("units[].team.node", Capability::UnitShape),
        ("units[].team.owner", Capability::TeamParticipants),
        ("units[].team.participants", Capability::TeamParticipants),
        ("units[].team.talk", Capability::TeamTalkCustody),
        ("units[].team.talk.custody", Capability::TeamTalkCustody),
        ("units[].weeklyBudgetUsd", Capability::UnitBudgets),
        ("units[].plan", Capability::UnitShape),
        ("units[].plan.aims", Capability::UnitShape),
        ("units[].plan.aims[].epic", Capability::UnitShape),
        ("units[].plan.aims[].kpi", Capability::UnitShape),
        ("units[].plan.allocation", Capability::UnitShape),
        ("units[].plan.allocation.debt", Capability::UnitShape),
        ("units[].plan.allocation.improvement", Capability::UnitShape),
        ("units[].plan.allocation.incident", Capability::UnitShape),
        ("units[].plan.allocation.maintenance", Capability::UnitShape),
        ("units[].plan.allocation.newFeature", Capability::UnitShape),
        ("units[].plan.weeklyBudgetUsd", Capability::UnitShape),
        ("units[].targets", Capability::UnitTargets),
        ("units[].targets[].kpi", Capability::UnitTargets),
        ("units[].targets[].value", Capability::UnitTargets),
        ("units[].targets[].by", Capability::UnitTargets),
        ("agents", Capability::UnitShape),
        ("agents[].id", Capability::UnitShape),
        ("agents[].label", Capability::UnitShape),
        ("agents[].unit", Capability::UnitShape),
        ("agents[].job", Capability::AgentSettings),
        ("agents[].brief", Capability::AgentSettings),
        ("agents[].runsOn", Capability::AgentSettings),
        ("agents[].runsOn.product", Capability::AgentSettings),
        ("agents[].runsOn.model", Capability::AgentSettings),
        ("agents[].runsOn.effort", Capability::AgentSettings),
        ("units[].team.practices", Capability::AgentSettings),
        (
            "units[].team.workingSettings",
            Capability::TeamWorkingSettings,
        ),
        ("nodes", Capability::OrgNodes),
        ("nodes[].origin", Capability::OrgNodes),
        ("nodes[].label", Capability::OrgNodes),
        ("nodes[].runtime", Capability::OrgNodes),
        ("nodes[].funding", Capability::OrgNodes),
        ("nodes[].funding.sevenDayThreshold", Capability::OrgNodes),
        ("nodes[].funding.readers", Capability::OrgNodes),
        ("nodes[].funding.readers[].member", Capability::OrgNodes),
        ("nodes[].funding.readers[].key", Capability::OrgNodes),
        ("nodes[].proof", Capability::OrgNodeProof),
        ("nodes[].proof.mode", Capability::OrgNodeProof),
        ("nodes[].proof.keys", Capability::OrgNodeProof),
        ("people[].unit", Capability::UnitShape),
        ("people[].kind", Capability::UnitShape),
        ("seats[].unit", Capability::UnitShape),
        ("teams[].plan", Capability::OrgPlan),
        ("teams[].plan.aims", Capability::OrgAims),
        ("teams[].plan.aims[].epic", Capability::OrgAims),
        ("teams[].plan.aims[].kpi", Capability::OrgAims),
        ("teams[].plan.allocation", Capability::OrgPlan),
        ("teams[].plan.allocation.debt", Capability::OrgPlan),
        ("teams[].plan.allocation.improvement", Capability::OrgPlan),
        ("teams[].plan.allocation.incident", Capability::OrgPlan),
        ("teams[].plan.allocation.maintenance", Capability::OrgPlan),
        ("teams[].plan.allocation.newFeature", Capability::OrgPlan),
        ("teams[].plan.weeklyBudgetUsd", Capability::OrgPlan),
    ];

    /// Every org definition in the vectors, wherever it is, named by its path (`rootRotation.namingTheNewRoot`),
    /// so a vector added under any name is checked.
    fn org_vectors() -> Vec<(String, Value)> {
        let vectors: Value = serde_json::from_str(VECTORS).unwrap();
        let mut found = vec![];
        org_definitions_in(&vectors, "", &mut found);
        found
    }

    fn org_definitions_in(value: &Value, at: &str, found: &mut Vec<(String, Value)>) {
        let Value::Object(fields) = value else { return };
        let canonical = fields.get("canonical").and_then(Value::as_str);
        if let Some(body) = canonical.and_then(|text| serde_json::from_str::<Value>(text).ok()) {
            if serde_json::from_value::<OrgDefinition>(body.clone()).is_ok() {
                found.push((at.to_owned(), body));
            }
        }
        for (name, inner) in fields {
            let path = if at.is_empty() {
                name.clone()
            } else {
                format!("{at}.{name}")
            };
            org_definitions_in(inner, &path, found);
        }
    }

    /// The objects of the definition whose keys are names someone chose, not fields: a path ends at them. A team's
    /// working settings are sections the node does not read inside, so a path ends there too.
    const KEYED_BY_NAME: [&str; 2] = ["units[].team.participants", "units[].team.workingSettings"];

    fn paths(value: &Value, prefix: &str, found: &mut BTreeSet<String>) {
        match value {
            Value::Object(_) if KEYED_BY_NAME.contains(&prefix) => {}
            Value::Object(fields) => {
                for (name, inner) in fields {
                    let path = if prefix.is_empty() {
                        name.clone()
                    } else {
                        format!("{prefix}.{name}")
                    };
                    found.insert(path.clone());
                    paths(inner, &path, found);
                }
            }
            Value::Array(items) => {
                for item in items {
                    paths(item, &format!("{prefix}[]"), found);
                }
            }
            _ => {}
        }
    }

    /// The sample file is what `About::of_release` writes, so that adding a capability never edits it by hand.
    /// `AGENCY_WRITE_FIXTURES=1` writes the file instead of comparing.
    #[test]
    fn the_sample_file_is_what_a_release_writes() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/about.sample.json"
        );
        let written = format!(
            "{}\n",
            serde_json::to_string_pretty(&About::of_release("0.3.0")).unwrap()
        );
        if std::env::var("AGENCY_WRITE_FIXTURES").is_ok_and(|value| value == "1") {
            std::fs::write(path, &written).unwrap();
            return;
        }
        assert!(
            std::fs::read_to_string(path).unwrap() == written,
            "testdata/about.sample.json is out of date; run AGENCY_WRITE_FIXTURES=1 cargo test -p agency-proto --lib about and commit the file"
        );
    }

    /// What a release writes reads back as the same `About`. It is checked on the release itself, not on the
    /// sample file compiled in, so that the run that writes the file passes too; the test above holds the file to it.
    #[test]
    fn a_release_reads_back_what_it_writes_and_has_no_floor_for_apps() {
        let release = About::of_release("0.3.0");
        let written = serde_json::to_value(&release).unwrap();
        let read: About = serde_json::from_value(written.clone()).unwrap();
        assert_eq!(read, release);
        assert_eq!(serde_json::to_value(&read).unwrap(), written);
        assert!(written.get("oldestApp").is_none(), "left out, never null");
        for one in Capability::ALL {
            assert!(read.lists(one), "{one:?}");
        }
    }

    #[test]
    fn a_reader_ignores_what_it_does_not_know() {
        let mut newer: Value = serde_json::from_str(SAMPLE).unwrap();
        newer["capabilities"] = json!(["orgPlan", "someFutureThing"]);
        newer["contracts"]["federation"] = json!([1, 2]);
        newer["somethingNew"] = json!({ "a": 1 });
        newer["oldestApp"] = json!({ "ios": "0.4.0" });
        let read: About = serde_json::from_value(newer).unwrap();
        assert!(read.lists(Capability::OrgPlan) && !read.lists(Capability::OrgKpis));
        assert_eq!(Capability::parse("someFutureThing"), None);
        assert_eq!(read.contracts.federation, [1, 2]);
        assert_eq!(read.oldest_app.unwrap()["ios"], "0.4.0");
    }

    #[test]
    fn the_build_is_left_out_when_unknown_and_read_back_when_told() {
        let sample = About::of_release("0.5.0");
        assert!(serde_json::to_value(&sample)
            .unwrap()
            .get("build")
            .is_none());
        let mut told = About::of_release("0.5.0");
        told.build = Some(Build::new("1a2b3c4d5", true));
        let wire = serde_json::to_value(&told).unwrap();
        assert_eq!(
            wire["build"],
            json!({ "commit": "1a2b3c4d5", "dirty": true })
        );
        assert_eq!(serde_json::from_value::<About>(wire).unwrap(), told);
        let refused = |commit: &str| {
            let mut about = About::of_release("0.5.0");
            about.build = Some(Build::new(commit, false));
            about.check().is_err()
        };
        assert!(refused(""));
        assert!(refused("a\nb"));
        assert!(refused(&"a".repeat(MAX_TEXT + 1)));
        assert!(!refused("1a2b3c4d5"));
    }

    #[test]
    fn a_sign_out_may_be_longer_than_the_other_texts_but_no_longer_than_its_own_limit() {
        let with = |place: String| About {
            sign_out: Some(place),
            ..About::of_release("0.5.0")
        };
        let longest = format!("/s?{}", "a".repeat(MAX_SIGN_OUT - 3));
        assert_eq!(with(format!("/s?{}", "a".repeat(MAX_TEXT))).check(), Ok(()));
        assert_eq!(with(longest.clone()).check(), Ok(()));
        assert!(with(longest + "a").check().is_err());
        assert!(with(String::new()).check().is_err());
        assert!(with("/s?a\nb".into()).check().is_err());
    }

    #[test]
    fn the_releases_a_node_ran_are_kept_within_the_limits_and_left_out_when_it_says_none() {
        let with = |count: usize, release: &str| {
            let run = ReleaseRun {
                release: release.into(),
                first_ran_at: "2026-11-24T12:00:00Z".into(),
            };
            About {
                release_runs: Some(vec![run; count]),
                ..About::of_release("0.3.0")
            }
        };
        assert_eq!(with(MAX_ENTRIES, "0.3.0").check(), Ok(()));
        assert!(with(MAX_ENTRIES + 1, "0.3.0").check().is_err());
        assert!(with(1, "").check().is_err());
        assert!(with(1, "0.3\n0").check().is_err());
        let silent = serde_json::to_value(About::of_release("0.3.0")).unwrap();
        assert!(silent.get("releaseRuns").is_none(), "{silent}");
        let said = serde_json::to_value(with(1, "0.3.0")).unwrap();
        assert_eq!(said["releaseRuns"][0]["firstRanAt"], "2026-11-24T12:00:00Z");
    }

    #[test]
    fn an_answer_is_kept_only_within_the_limits() {
        let sample = || About::of_release("0.3.0");
        assert_eq!(sample().check(), Ok(()));
        let refused = |edit: &dyn Fn(&mut About)| {
            let mut about = sample();
            edit(&mut about);
            about.check().is_err()
        };
        assert!(refused(&|a| a.node = String::new()));
        assert!(refused(&|a| a.node = "x".repeat(MAX_TEXT + 1)));
        assert!(refused(&|a| a.node = "0.3\n0".into()));
        assert!(refused(
            &|a| a.capabilities = vec!["a".into(); MAX_CAPABILITIES + 1]
        ));
        let mut at_the_bound = sample();
        at_the_bound.capabilities = vec!["a".into(); MAX_CAPABILITIES];
        assert_eq!(
            at_the_bound.check(),
            Ok(()),
            "a node that lists many capabilities is read"
        );
        let mut past_sixty_four = sample();
        past_sixty_four.capabilities = (0..=MAX_ENTRIES).map(|n| format!("c{n}")).collect();
        assert_eq!(
            past_sixty_four.capabilities.len(),
            MAX_ENTRIES + 1,
            "65 names, one more than any other list may hold"
        );
        assert_eq!(
            past_sixty_four.check(),
            Ok(()),
            "a node that lists 65 is read"
        );
        assert!(refused(&|a| a.capabilities.push(String::new())));
        assert!(refused(
            &|a| a.contracts.federation = vec![1; MAX_ENTRIES + 1]
        ));
        assert!(refused(
            &|a| a.oldest_app = Some(BTreeMap::from([("ios".into(), "\u{7}".into())]))
        ));
        let at_limit = || {
            let mut about = sample();
            about.node = "x".repeat(MAX_TEXT);
            about.capabilities = vec!["a".into(); MAX_ENTRIES];
            about.contracts.federation = vec![1; MAX_ENTRIES];
            about.contracts.signed_text = vec![1; MAX_ENTRIES];
            about.contracts.runtime = vec![1; MAX_ENTRIES];
            about
        };
        assert_eq!(at_limit().check(), Ok(()), "the limits are inclusive");
    }

    #[test]
    fn names_are_unique_and_each_parses_back() {
        let names: BTreeSet<&str> = Capability::ALL.iter().map(|one| one.name()).collect();
        assert_eq!(names.len(), Capability::ALL.len());
        for one in Capability::ALL {
            assert_eq!(Capability::parse(one.name()), Some(one));
        }
        assert_eq!(Capability::parse("OrgPlan"), None, "names are exact");
    }

    const TABLE_START: &str = "<!-- capabilities: written from crates/agency-proto/src/about.rs by AGENCY_WRITE_FIXTURES=1 cargo test -p agency-proto --lib about -->\n";
    const TABLE_END: &str = "<!-- end of capabilities -->";

    /// The table of docs/compatibility.md, as `capabilities!` says it: a row for each capability, in its order.
    fn capability_table() -> String {
        let rows = Capability::ALL.iter().map(|one| {
            format!(
                "| `{}` | {} | {} |\n",
                one.name(),
                one.kind().word(),
                one.what()
            )
        });
        let header = "| Name | Kind | What it is |\n|---|---|---|\n";
        std::iter::once(header.to_owned()).chain(rows).collect()
    }

    /// The table between the markers of docs/compatibility.md is the one `capabilities!` gives, so that adding a
    /// capability never edits it by hand, and nothing else of the file is written. `AGENCY_WRITE_FIXTURES=1` writes it.
    #[test]
    fn the_policys_table_is_written_from_the_capabilities() {
        let (before, rest) = COMPATIBILITY
            .split_once(TABLE_START)
            .expect("docs/compatibility.md has the table's start marker");
        let (kept, after) = rest
            .split_once(TABLE_END)
            .expect("docs/compatibility.md has the table's end marker");
        let written = capability_table();
        if std::env::var("AGENCY_WRITE_FIXTURES").is_ok_and(|value| value == "1") {
            let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/compatibility.md");
            std::fs::write(
                path,
                format!("{before}{TABLE_START}{written}{TABLE_END}{after}"),
            )
            .unwrap();
            return;
        }
        assert!(
            kept == written,
            "the table of capabilities in docs/compatibility.md is out of date; run AGENCY_WRITE_FIXTURES=1 cargo test -p agency-proto --lib about and commit the file"
        );
    }

    /// The capabilities come in the order of their wire names, so that two added at once land on different lines.
    #[test]
    fn the_capabilities_are_in_the_order_of_their_wire_names() {
        for pair in Capability::ALL.windows(2) {
            assert!(
                pair[0].name() < pair[1].name(),
                "{} comes before {} in capabilities!: keep the lines in the order of the wire names",
                pair[0].name(),
                pair[1].name()
            );
        }
    }

    #[test]
    fn a_definition_needs_a_capability_for_each_optional_field_it_carries() {
        let used = |name: &str| {
            let (_, body) = org_vectors()
                .into_iter()
                .find(|(one, _)| one == name)
                .unwrap();
            let definition: OrgDefinition = serde_json::from_value(body).unwrap();
            Capability::used_by(&definition)
        };
        assert_eq!(used("org"), BTreeSet::new());
        assert_eq!(
            used("rootRecovery.start"),
            BTreeSet::from([Capability::OrgRecovery])
        );
        assert_eq!(used("rootRotation.namingTheNewRoot"), BTreeSet::new());
        assert_eq!(used("orgWithPlan"), BTreeSet::from([Capability::OrgPlan]));
        assert_eq!(
            used("orgWithSeats"),
            BTreeSet::from([Capability::OrgSeats, Capability::OrgExternals])
        );
        assert_eq!(
            used("orgWithClaimedSeat"),
            BTreeSet::from([Capability::OrgSeats]),
            "a member who took a seat needs the capability although `seats` is empty"
        );
        assert!(
            used("orgWithTargets").contains(&Capability::UnitTargets),
            "a definition with a target needs every node to read targets"
        );
        assert!(!used("orgInUnits").contains(&Capability::UnitTargets));
        assert!(
            used("orgWithTeamTalk").contains(&Capability::TeamTalkCustody),
            "a team that says who may write to its agents needs every node to read it"
        );
        assert!(!used("orgInUnits").contains(&Capability::TeamTalkCustody));
        assert!(
            used("orgWithTeamParticipants").contains(&Capability::TeamParticipants),
            "a team that names its owner and participants needs every node to read them"
        );
        assert!(!used("orgInUnits").contains(&Capability::TeamParticipants));
        assert_eq!(
            used("orgWithOutcomes"),
            BTreeSet::from([
                Capability::OrgPlan,
                Capability::OrgAims,
                Capability::OrgKpis
            ])
        );
        assert_eq!(
            used("orgWithSharedKpi"),
            BTreeSet::from([
                Capability::OrgPlan,
                Capability::OrgAims,
                Capability::OrgKpis,
                Capability::OrgKpiShown
            ]),
            "a KPI marked as shown to teams needs every node to read the mark"
        );
    }

    /// Each thing an agent-held delegation leaves in a definition is enough on its own to need the capability: a
    /// delegation, a retired agent id, and an `addedBy` on a unit, on an agent, and on an external party.
    #[test]
    fn each_trace_of_an_agent_held_delegation_alone_needs_its_capability() {
        use crate::agent_unit_keys::AgentDelegation;
        use crate::org_units::Agent;
        use crate::seat::External;
        use crate::{AccountKey, Id};
        let id = |text: &str| Id::try_from(text.to_owned()).unwrap();
        let in_units = || -> OrgDefinition {
            let (_, body) = org_vectors()
                .into_iter()
                .find(|(one, _)| one == "orgInUnits")
                .unwrap();
            serde_json::from_value(body).unwrap()
        };
        let needs = |definition: &OrgDefinition| {
            Capability::used_by(definition).contains(&Capability::AgentUnitKeys)
        };
        assert!(!needs(&in_units()), "an org with none of them");
        let mut delegated = in_units();
        delegated.root.agent_delegations = vec![AgentDelegation::new(
            id("ops"),
            id("scout"),
            AccountKey::from_seed([1; 32]).public(),
        )];
        assert!(needs(&delegated), "a delegation");
        let needs_placing = |definition: &OrgDefinition| {
            Capability::used_by(definition).contains(&Capability::AgentUnitTeamNodes)
        };
        assert!(
            needs_placing(&delegated),
            "a delegation: a node without the rule on the placing of teams takes a version that breaks it as marked"
        );
        assert!(!needs_placing(&in_units()), "an org with no delegation");
        let needs_open_limits = |definition: &OrgDefinition| {
            Capability::used_by(definition).contains(&Capability::AgentUnitLimitsOptional)
        };
        let with_limits = |limits: (Option<u32>, Option<u32>, Option<u32>, Option<u32>)| {
            let mut one = in_units();
            one.root.agent_delegations = vec![delegated.root.agent_delegations[0]
                .clone()
                .with_optional_limits(limits.0, limits.1, limits.2, limits.3)];
            one
        };
        assert!(
            !needs_open_limits(&with_limits((Some(30), Some(200), Some(50), Some(100)))),
            "every limit set, within what any node takes"
        );
        for limits in [
            (None, Some(200), Some(50), Some(100)),
            (Some(30), None, Some(50), Some(100)),
            (Some(30), Some(200), None, Some(100)),
            (Some(30), Some(200), Some(50), None),
            (Some(31), Some(200), Some(50), Some(100)),
            (Some(30), Some(201), Some(50), Some(100)),
            (Some(30), Some(200), Some(51), Some(100)),
            (Some(30), Some(200), Some(50), Some(101)),
        ] {
            assert!(
                needs_open_limits(&with_limits(limits)),
                "a limit left out or past a bound: {limits:?}"
            );
        }
        assert!(!needs_open_limits(&in_units()), "an org with no delegation");
        assert!(
            !needs_placing(&in_units().with_retired_agents(vec![id("old")])),
            "a retired agent id alone leaves no version for the rule to judge"
        );
        assert!(
            needs(&in_units().with_retired_agents(vec![id("old")])),
            "a retired agent id"
        );
        let mut unit_added = in_units();
        let first = unit_added
            .units_mut()
            .remove(0)
            .with_added_by(Some(id("scout")));
        unit_added.units_mut().insert(0, first);
        assert!(needs(&unit_added), "a unit that was added by a key");
        let agent = Agent::new(id("helper"), "Helper", None).with_added_by(Some(id("scout")));
        assert!(
            needs(&in_units().with_agents(vec![agent])),
            "an agent that was added by a key"
        );
        let mut external_added = in_units();
        external_added.externals.push(External {
            id: id("courier"),
            label: "Courier".into(),
            ask_about: vec![],
            relays: vec![id("alice")],
            added_by: Some(id("scout")),
        });
        assert!(
            needs(&external_added),
            "an external party that was added by a key"
        );
    }

    #[test]
    fn no_optional_field_of_the_definition_goes_without_a_capability() {
        let mut found = BTreeSet::new();
        for (_, body) in org_vectors() {
            paths(&body, "", &mut found);
        }
        let known: BTreeSet<&str> = FIRST_RELEASE
            .iter()
            .copied()
            .chain(AFTER_FIRST_RELEASE.iter().map(|(path, _)| *path))
            .collect();
        let unnamed: Vec<&String> = found
            .iter()
            .filter(|path| !known.contains(path.as_str()))
            .collect();
        assert!(
            unnamed.is_empty(),
            "a field of the org definition has no capability: {unnamed:?}. A field added after v0.1.0 \
             needs a line of `capabilities!`, and an entry in AFTER_FIRST_RELEASE; \
             one the first release had goes in FIRST_RELEASE."
        );
        for (path, _) in AFTER_FIRST_RELEASE {
            assert!(
                found.contains(*path),
                "no vector has {path}: a stale entry, or a vector to add"
            );
        }
    }
}
