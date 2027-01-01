//! What an org's owner reads of its people in one place (docs/protocol.md, "Members, devices, and open
//! seats"): the members with their roles and devices, the open seats, the external parties, and the changes
//! that wait for the root key. It holds labels, ids and key kinds only: no key, no account, no sign-in
//! address, and no email or phone number. Changing any of it stays the root's signed versions.
use crate::device_client::DeviceClient;
use crate::ids::Id;
use crate::org::Role;
use crate::root_change::RootChangeRef;
use crate::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The kind of key a device holds. A client shows it so that an owner can tell a phone's key from a
/// browser's (a browser's is P-256).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum KeyKind {
    Ed25519,
    P256,
}

/// A key held by one of a member's clients.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemberDevice {
    pub id: Id,
    pub label: String,
    pub key_kind: KeyKind,
    pub added_at: Timestamp,
    /// What kind of client it is, where the node knows: a hint for the icon, not proven (docs/protocol.md, "What a
    /// device is, for the eye").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub client: Option<DeviceClient>,
}

/// A member of the org.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct OrgMember {
    pub id: Id,
    pub label: String,
    pub role: Role,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub department: Option<Id>,
    /// The unit they are placed in, a team's unit too, in an org written in units. Left out for one placed in no
    /// unit, and in an org written with departments and teams, where `department` says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<Id>,
    /// Whether the root's node hosts the member (a guest): it has no node of its own.
    pub is_hosted: bool,
    /// For a hosted member only: whether a sign-in is set for it on this node. Never the address. Left out
    /// for a member with a node of its own, and on a node that does not host.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_sign_in: Option<bool>,
    pub devices: Vec<MemberDevice>,
}

/// A seat that no one has taken, or an external party.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct OrgParty {
    pub id: Id,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub department: Option<Id>,
    /// The unit a seat is placed in, as `OrgMember::unit`. Left out for an external party, which has no place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<Id>,
    /// What to ask them about, in the org's own words.
    pub ask_about: Vec<String>,
    /// The members who answer for them, in order of preference. Empty for a seat that names none: the team's
    /// owner answers.
    pub answered_by: Vec<Id>,
}

/// An account of the org that only hosts teams (`kind: node`): no person, so not among `members`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct OrgNodeAccount {
    pub id: Id,
    pub label: String,
    pub account: Id,
}

/// `GET /api/orgs/<org>/members`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct OrgMembers {
    pub org: Id,
    /// The people of the org. An account that only hosts teams is in `nodes` instead.
    pub members: Vec<OrgMember>,
    /// The accounts of the org that only host teams, in a definition written in units. Left out when there are
    /// none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<OrgNodeAccount>>", optional)]
    pub nodes: Vec<OrgNodeAccount>,
    /// The seats no one has taken yet.
    pub seats: Vec<OrgParty>,
    pub externals: Vec<OrgParty>,
    /// The changes that wait for the root key's node to sign them. Present only on that node, and left out
    /// when none waits.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<RootChangeRef>>", optional)]
    pub held: Vec<RootChangeRef>,
    /// `true` on the node that holds the org's root key, where the owner can make a claim link for an open seat
    /// (`POST /api/orgs/<org>/seats/<seat>/claim-link`). Left out elsewhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub can_invite: Option<bool>,
}
