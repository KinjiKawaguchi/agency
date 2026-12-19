//! The org definition as it is signed, and its constructors and reads.
use super::{Department, Device, Person, Root, TeamPlace};
use crate::ids::Id;
use crate::keys::PublicKey;
use crate::org_nodes::OrgNode;
use crate::org_units::{Agent, OrgUnit};
use crate::outcome::Kpi;
use crate::seat::{External, Seat};
use crate::signed::Signed;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
#[non_exhaustive]
pub struct OrgDefinition {
    pub org: Id,
    pub label: String,
    #[ts(type = "number")]
    pub version: u64,
    pub prev: Option<String>,
    pub root: Root,
    #[serde(default)]
    pub(crate) departments: Vec<Department>,
    #[serde(default)]
    pub people: Vec<Person>,
    #[serde(default)]
    pub(crate) teams: Vec<TeamPlace>,
    #[serde(default)]
    pub revoked: Vec<PublicKey>,
    /// What the org measures: labels and ids only, never a number. Left out when empty, so a version signed
    /// before KPIs existed keeps its canonical JSON and signature.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Kpi>>", optional)]
    pub kpis: Vec<Kpi>,
    /// Places in the org that no one has taken yet. Left out when empty, so a version signed before seats
    /// existed keeps its canonical JSON and signature.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Seat>>", optional)]
    pub seats: Vec<Seat>,
    /// People the org works with who never take a seat. Left out when empty, like `seats`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<External>>", optional)]
    pub externals: Vec<External>,
    /// The shape the definition is written in: `2` when it is written in units (`units`, `agents`, `head`).
    /// Left out for a definition written with departments and teams, so every version signed before units keeps
    /// its canonical JSON and signature.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) shape: Option<u8>,
    /// The org's head, in a definition written in units: a person or an agent. Left out, the head is the root's
    /// person. A head holds no authority.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) head: Option<Id>,
    /// The org's units, in a definition written in units. Left out when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<OrgUnit>>", optional)]
    pub(crate) units: Vec<OrgUnit>,
    /// The org's agents, in a definition written in units: no key, no account, never members. Left out when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Agent>>", optional)]
    pub(crate) agents: Vec<Agent>,
    /// The ids of agents that a version of an agent-held delegation removed: no such version adds one back
    /// (`agent_unit_keys`). Only the root's version takes an id out. Left out when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Id>>", optional)]
    pub(crate) retired_agents: Vec<Id>,
    /// The org's nodes as it describes them, in a definition written in units (capability `orgNodes`): what each is
    /// called, the kind of runtime it runs, its funding rules. Only the root key changes them. Left out when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<OrgNode>>", optional)]
    pub(crate) nodes: Vec<OrgNode>,
    pub at: String,
}

pub type SignedOrg = Signed<OrgDefinition>;

/// The answer of the versions route: an org definition's versions after a given one, oldest first.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Versions {
    pub versions: Vec<SignedOrg>,
}

impl OrgDefinition {
    /// Version 1 of an org: no departments, people, teams, KPIs, or revoked keys yet. Built through this and
    /// its `with_` methods, never by a struct literal, so a new field gets its default in one place.
    pub fn new(org: Id, label: String, root: Root, at: String) -> Self {
        Self {
            org,
            label,
            version: 1,
            prev: None,
            root,
            departments: vec![],
            people: vec![],
            teams: vec![],
            revoked: vec![],
            kpis: vec![],
            seats: vec![],
            externals: vec![],
            shape: None,
            head: None,
            units: vec![],
            agents: vec![],
            retired_agents: vec![],
            nodes: vec![],
            at,
        }
    }

    /// The ids of the agents an agent-held delegation removed.
    pub fn retired_agents(&self) -> &[Id] {
        &self.retired_agents
    }

    /// The same definition with these retired agent ids.
    pub fn with_retired_agents(self, retired_agents: Vec<Id>) -> Self {
        Self {
            retired_agents,
            ..self
        }
    }

    pub fn with_departments(self, departments: Vec<Department>) -> Self {
        Self {
            departments,
            ..self
        }
    }

    pub fn with_people(self, people: Vec<Person>) -> Self {
        Self { people, ..self }
    }

    pub fn with_teams(self, teams: Vec<TeamPlace>) -> Self {
        Self { teams, ..self }
    }

    /// A member: listed in the definition, with a key that is not revoked.
    pub fn member(&self, account: &Id) -> Option<&Person> {
        self.people.iter().find(|one| {
            &one.account == account
                && one
                    .public_key
                    .as_ref()
                    .is_none_or(|key| !self.revoked.contains(key))
        })
    }

    /// A device of a member, which may sign for them. A well-formed definition never lists a revoked
    /// device key (see `validate`), so a listed device is a usable one.
    pub fn device(&self, account: &Id, device: &Id) -> Option<(&Person, &Device)> {
        let person = self.member(account)?;
        let found = person.devices.iter().find(|one| &one.id == device)?;
        Some((person, found))
    }

    /// Account, root, recovery and sequencer keys: these must never be device keys.
    pub(super) fn node_keys(&self) -> HashSet<&PublicKey> {
        let accounts = self.people.iter().filter_map(|p| p.public_key.as_ref());
        let pending = self.root.pending.iter();
        let roots = [
            Some(&self.root.public_key),
            self.root.recovery.as_ref(),
            self.root.sequencer.as_ref(),
        ]
        .into_iter()
        .chain(pending.flat_map(|one| {
            [
                one.public_key.as_ref(),
                one.recovery.as_ref(),
                one.sequencer.as_ref(),
            ]
        }))
        .flatten();
        accounts.chain(roots).collect()
    }

    /// Whether `key` is already a key of this definition: an account, root or recovery key, a device's key, or a
    /// revoked one. A device key made for a member must be none of these.
    pub fn has_key(&self, key: &PublicKey) -> bool {
        self.node_keys().contains(key)
            || self.revoked.contains(key)
            || self
                .people
                .iter()
                .flat_map(|one| &one.devices)
                .any(|device| &device.public_key == key)
    }

    /// A draft of the next version: one version higher and linked to the previous version's fingerprint. The caller edits the contents.
    pub fn successor_of(current: &SignedOrg, at: String) -> Self {
        Self {
            version: current.body.version + 1,
            prev: Some(current.digest()),
            at,
            ..current.body.clone()
        }
    }
}
