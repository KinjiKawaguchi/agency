//! The people of an org: departments, members, and the devices that sign for them.
use crate::ids::Id;
use crate::keys::PublicKey;
use crate::org_units::MemberKind;
use crate::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Department {
    pub id: Id,
    pub label: String,
    pub parent: Option<Id>,
    /// The head of the department: a person id.
    pub head: Option<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Role {
    /// Reads and answers.
    Member,
    /// Only answers.
    Answerer,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
#[non_exhaustive]
pub struct Person {
    pub id: Id,
    pub label: String,
    pub account: Id,
    /// The account key, held by the person's home node. It signs reads, join requests, and the first
    /// device, never decisions. Left out only for a member hosted by the root's node (`hostedBy`), which
    /// has no node and so no account key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub public_key: Option<PublicKey>,
    /// The department the member is in, in a definition written with departments and teams.
    // Read and written through the definition (`unit_of`, `person_in`), which picks the field of its shape.
    pub(crate) department: Option<Id>,
    pub role: Role,
    /// Keys held by the person's clients. Only these sign decisions. Left out of JSON when empty, so
    /// versions signed before devices existed keep their signatures.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Device>>", optional)]
    pub devices: Vec<Device>,
    /// The ids of the seats this person took, so that what named a seat (a request addressed to it, the
    /// history) reaches them. Left out when empty, so a version signed before seats keeps its signature.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Id>>", optional)]
    pub formerly: Vec<Id>,
    /// What to ask this person about, in the org's own words: what the seat they took said. Left out when
    /// empty, like `formerly`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub ask_about: Vec<String>,
    /// Set when the member has no node of its own: the root's node hosts it, and its clients use that node's
    /// Client API (a hosted member, docs/glossary.md). Left out for every other member.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hosted_by: Option<HostedBy>,
    /// The unit the member is in, in a definition written in units (`department` is then left out).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) unit: Option<Id>,
    /// Set for an account that is not a person (`node`: it only hosts teams), in a definition written in units.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kind: Option<MemberKind>,
}

/// Which node hosts a member that has no node of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HostedBy {
    /// The node that holds the org's root key.
    Root,
}

impl Person {
    /// A member with a node of its own, in no department, with the role `member` and no devices yet. Built
    /// through this, `hosted`, and the `with_` methods, never by a struct literal.
    pub fn new(id: Id, label: impl Into<String>, account: Id, public_key: PublicKey) -> Self {
        Self {
            id,
            label: label.into(),
            account,
            public_key: Some(public_key),
            department: None,
            role: Role::Member,
            devices: vec![],
            formerly: vec![],
            ask_about: vec![],
            hosted_by: None,
            unit: None,
            kind: None,
        }
    }

    /// A member hosted by the root's node: no account key, its member id as its account, and the devices
    /// that act for it (at least one).
    pub fn hosted(id: Id, label: impl Into<String>, devices: Vec<Device>) -> Self {
        Self {
            account: id.clone(),
            id,
            label: label.into(),
            public_key: None,
            department: None,
            role: Role::Member,
            devices,
            formerly: vec![],
            ask_about: vec![],
            hosted_by: Some(HostedBy::Root),
            unit: None,
            kind: None,
        }
    }

    /// The same member in `unit`, written in `unit` when `in_units`, in `department` otherwise.
    pub(crate) fn placed(self, unit: Option<Id>, in_units: bool) -> Self {
        let (department, unit) = if in_units { (None, unit) } else { (unit, None) };
        Self {
            department,
            unit,
            ..self
        }
    }

    /// The same member in this department, for the tests of a definition written with departments: everything
    /// else places a member through `OrgDefinition::person_in`.
    #[cfg(test)]
    pub(crate) fn with_department(self, department: Option<Id>) -> Self {
        Self { department, ..self }
    }

    pub fn with_role(self, role: Role) -> Self {
        Self { role, ..self }
    }

    pub fn with_devices(self, devices: Vec<Device>) -> Self {
        Self { devices, ..self }
    }

    pub fn with_formerly(self, formerly: Vec<Id>) -> Self {
        Self { formerly, ..self }
    }

    pub fn with_ask_about(self, ask_about: Vec<String>) -> Self {
        Self { ask_about, ..self }
    }

    /// Whether the root's node hosts this member, which then has no account key and no node.
    pub fn is_hosted(&self) -> bool {
        self.hosted_by.is_some()
    }

    /// Whether this member is an account that only hosts teams (`kind: node`), and no one on the org's chart: it
    /// is not listed as a person, heads nothing, and is never a request's addressee.
    pub fn is_node(&self) -> bool {
        self.kind == Some(MemberKind::Node)
    }
}

/// A key held by one of a person's clients (a browser, a phone, the CLI). Its private key never leaves
/// that client. Made with `Device::new`, so a new field gets its default in one place and not in every place
/// that builds one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
#[non_exhaustive]
pub struct Device {
    /// Unique among the person's devices; envelopes name it as their `signer`.
    pub id: Id,
    pub label: String,
    pub public_key: PublicKey,
    pub added_at: Timestamp,
    /// Where the device's key is kept, as the device that added it said (a signed field, capability
    /// `deviceCustody`). Left out for a device added before it existed, which counts as `File`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub custody: Option<Custody>,
}

/// Where a device's key is kept. A message to an agent is taken only from a key no file holds
/// (docs/protocol.md, "Devices").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Custody {
    /// A key the platform's hardware keeps and never gives out (the Secure Enclave of the iPhone and the Mac app).
    Hardware,
    /// A non-extractable WebCrypto key of a browser.
    Browser,
    /// A key in a file (the CLI device).
    File,
}

impl Custody {
    /// Whether no file holds the key: `Hardware` or `Browser`.
    pub fn is_held_apart(self) -> bool {
        matches!(self, Self::Hardware | Self::Browser)
    }

    /// How hard the key is to take: `Hardware` above `Browser` (whose profile the machine's OS user can read)
    /// above `File`.
    pub fn rank(self) -> u8 {
        match self {
            Self::File => 0,
            Self::Browser => 1,
            Self::Hardware => 2,
        }
    }
}

impl Device {
    /// A device of a person: its id, its label, its public key, and when it was added.
    pub fn new(id: Id, label: String, public_key: PublicKey, added_at: Timestamp) -> Self {
        Self {
            id,
            label,
            public_key,
            added_at,
            custody: None,
        }
    }

    /// The device with where its key is kept.
    pub fn with_custody(self, custody: Custody) -> Self {
        Self {
            custody: Some(custody),
            ..self
        }
    }

    /// Where its key is kept, a device that says nothing counting as a file.
    pub fn custody(&self) -> Custody {
        self.custody.unwrap_or(Custody::File)
    }
}
