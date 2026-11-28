//! Org definitions. Only the org's root key signs them; versions grow by one and link to the previous version's fingerprint (one writer).
use crate::ids::Id;
use crate::keys::PublicKey;
use crate::org_units::{Agent, MemberKind, OrgUnit};
use crate::outcome::{Aim, Kpi};
use crate::seat::{External, Seat};
use crate::signed::{Kind, Signed};
use crate::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Root {
    pub account: Id,
    pub public_key: PublicKey,
    /// The recovery key: a second key, kept only as written words, that may move the root after a wait
    /// (`RECOVERY_WAIT_SECONDS`) and do nothing else. Left out when the org has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub recovery: Option<PublicKey>,
    /// A recovery that was started and waits: what it will change. Only the recovery key sets it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pending: Option<PendingRoot>,
    /// The key that marks a unit-signed version's place in the chain (`unit_keys`). Only the root key sets it, and a
    /// recovery moves it. Left out when the org has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sequencer: Option<PublicKey>,
    /// The units whose heads may sign the changes below them (`unit_keys`). Only the root key sets them, and a
    /// finished recovery clears them. Left out when there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<crate::unit_keys::Delegation>>", optional)]
    pub delegations: Vec<crate::unit_keys::Delegation>,
}

impl Root {
    /// A root with no recovery key.
    pub fn new(account: Id, public_key: PublicKey) -> Self {
        Self {
            account,
            public_key,
            recovery: None,
            pending: None,
            sequencer: None,
            delegations: vec![],
        }
    }

    pub fn with_recovery(self, recovery: PublicKey) -> Self {
        Self {
            recovery: Some(recovery),
            ..self
        }
    }
}

/// What a started recovery changes in `root` once its wait is over: a new root key, a new recovery
/// key, or both.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PendingRoot {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub public_key: Option<PublicKey>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub recovery: Option<PublicKey>,
    /// A new sequencer key, which the finished recovery sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sequencer: Option<PublicKey>,
}

/// How long, by its own clock, a node holds a started recovery before it takes the version that
/// finishes it: 72 hours, in which the current root cancels it by signing any version.
pub const RECOVERY_WAIT_SECONDS: i64 = 72 * 60 * 60;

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

/// A team and the node it runs on. Made with `TeamPlace::new`, so a new field gets its default in one place
/// and not in every place that builds one (other crates cannot build it by hand; a test keeps this crate
/// from doing it either).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
#[non_exhaustive]
pub struct TeamPlace {
    pub id: Id,
    pub label: String,
    pub department: Option<Id>,
    /// The node's origin (http or https, no path).
    pub node: String,
    /// What the org intends for the team. Absent when it states nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub plan: Option<TeamPlan>,
}

impl TeamPlace {
    /// A team in no department, with no plan, that runs at the node `node`.
    pub fn new(id: Id, label: impl Into<String>, node: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            department: None,
            node: node.into(),
            plan: None,
        }
    }

    /// The same team in this department (or in none).
    pub fn with_department(self, department: Option<Id>) -> Self {
        Self { department, ..self }
    }

    /// The same team with this label.
    pub fn with_label(self, label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ..self
        }
    }

    /// The same team on the node at this origin.
    pub fn with_node(self, node: impl Into<String>) -> Self {
        Self {
            node: node.into(),
            ..self
        }
    }

    /// The same team with this plan (or none).
    pub fn with_plan(self, plan: Option<TeamPlan>) -> Self {
        Self { plan, ..self }
    }
}

/// The most one team's weekly budget may be when a plan is written, in whole US dollars. Only a plan written now is
/// held to it (the root's node refuses to sign one above it): `validate` takes every version, old and new, and a
/// version already signed with more must stay valid for every node, so no bound is part of it. The org's cap
/// (`OrgBudget`) is a sum in 64 bits, which no number of teams at `u32::MAX` can overflow.
pub const MAX_WEEKLY_BUDGET_USD: u32 = 1_000_000;

/// What an org intends for a team: the share of its effort for each kind of work, and how much it
/// means to spend a week.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct TeamPlan {
    pub allocation: Allocation,
    /// The weekly spend the org intends, in whole US dollars, estimated at API prices like
    /// `TokenUsage.costUsd` (an integer, since the definition is signed as canonical JSON).
    pub weekly_budget_usd: u32,
    /// What the team's epics are meant to move: each epic paired with a KPI the org states. Left out when
    /// empty, so a plan signed before aims existed keeps its canonical JSON and signature.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Aim>>", optional)]
    pub aims: Vec<Aim>,
}

impl TeamPlan {
    /// A plan with no aims.
    pub fn new(allocation: Allocation, weekly_budget_usd: u32) -> Self {
        Self {
            allocation,
            weekly_budget_usd,
            aims: vec![],
        }
    }

    /// The same plan with these aims.
    pub fn with_aims(self, aims: Vec<Aim>) -> Self {
        Self { aims, ..self }
    }
}

/// Percent of a team's effort for each kind of work. The five add up to 100.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Allocation {
    pub new_feature: u32,
    pub improvement: u32,
    pub maintenance: u32,
    pub debt: u32,
    pub incident: u32,
}

impl Allocation {
    pub fn total(&self) -> u64 {
        [
            self.new_feature,
            self.improvement,
            self.maintenance,
            self.debt,
            self.incident,
        ]
        .into_iter()
        .map(u64::from)
        .sum()
    }
}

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
    pub at: String,
}

pub type SignedOrg = Signed<OrgDefinition>;

/// The answer of the versions route: an org definition's versions after a given one, oldest first.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Versions {
    pub versions: Vec<SignedOrg>,
}

/// Whether this is a node origin: http or https with a host and port only.
pub fn is_node_origin(raw: &str) -> bool {
    let rest = raw
        .strip_prefix("https://")
        .or_else(|| raw.strip_prefix("http://"));
    rest.is_some_and(|host| {
        !host.is_empty()
            && host.len() <= 253
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-:[]".contains(&b))
    })
}

/// A label: 1 to 80 characters, none of them a control character. Every version, old or new, is checked
/// with this rule, so that nodes old and new agree on which versions are valid.
pub fn label_ok(label: &str) -> bool {
    let count = label.chars().count();
    (1..=80).contains(&count) && !label.chars().any(char::is_control)
}

/// A label this node may write into a new version or record now: a `label_ok` one with no character that
/// could reorder or hide how a line reads (`is_hidden_char`). Versions signed before keep their labels.
pub fn label_ok_to_write(label: &str) -> bool {
    label_ok(label) && !label.chars().any(is_hidden_char)
}

/// A control character (Unicode Cc), a line or paragraph separator (U+2028, U+2029), a bidirectional control
/// (U+061C, U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069), or a format character (Cf) that is invisible or
/// changes how a line is laid out: the soft hyphen (U+00AD), the Mongolian vowel separator (U+180E), the word
/// joiner and the invisible and deprecated format characters from U+2060 to U+206F, the zero-width space
/// (U+200B), the byte-order mark (U+FEFF), the interlinear annotation marks (U+FFF9 to U+FFFB) and the language
/// tag (U+E0001). The joiners U+200C and U+200D, which Persian, Indic scripts and emoji need, the emoji tag
/// characters, and the format characters that belong to a script's own text (the Arabic, Syriac and Kaithi
/// number and end-of-verse signs, and the hieroglyph, shorthand and musical format controls) stay: none of them
/// hides or reorders a line. `testdata/label-hidden-chars.json` is the set for every client.
pub fn is_hidden_char(c: char) -> bool {
    const HIDDEN: &[(u32, u32)] = &[
        (0x00AD, 0x00AD),
        (0x061C, 0x061C),
        (0x180E, 0x180E),
        (0x200B, 0x200B),
        (0x200E, 0x200F),
        (0x2028, 0x2029),
        (0x202A, 0x202E),
        (0x2060, 0x206F),
        (0xFEFF, 0xFEFF),
        (0xFFF9, 0xFFFB),
        (0xE0001, 0xE0001),
    ];
    let code = u32::from(c);
    c.is_control()
        || HIDDEN
            .iter()
            .any(|(low, high)| (*low..=*high).contains(&code))
}

/// Text from someone else made safe to print on a terminal or in a prompt: every `is_hidden_char` becomes
/// `?`.
pub fn printable(text: &str) -> String {
    text.chars()
        .map(|c| if is_hidden_char(c) { '?' } else { c })
        .collect()
}

/// Text an agent or a person wrote, with more in it than a name (a request's title, a note, the words of a change), made safe to
/// print on a terminal: `printable`, except that a tab and a line break are the text's own and stay. Each other control
/// character, and each that reorders or hides how a line reads, becomes `?`.
pub fn printable_text(text: &str) -> String {
    text.chars()
        .map(|c| {
            if is_hidden_char(c) && !matches!(c, '\t' | '\n' | '\r') {
                '?'
            } else {
                c
            }
        })
        .collect()
}

pub(crate) fn unique<'a>(ids: impl Iterator<Item = &'a Id>) -> bool {
    let mut seen = HashSet::new();
    ids.into_iter().all(|id| seen.insert(id))
}

fn unique_keys<'a>(keys: impl Iterator<Item = &'a PublicKey>) -> bool {
    let mut seen = HashSet::new();
    keys.into_iter().all(|key| seen.insert(key))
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
            at,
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
    fn node_keys(&self) -> HashSet<&PublicKey> {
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

    /// A recovery key that is also the root key or an account key would be kept on a node, which defeats it; a
    /// new root key a started recovery names is no account key either.
    fn are_recovery_keys_apart(&self) -> bool {
        let root = &self.root;
        let pending = root.pending.as_ref();
        let new_root = pending.and_then(|one| one.public_key.as_ref());
        let accounts: HashSet<&PublicKey> = self
            .people
            .iter()
            .filter_map(|p| p.public_key.as_ref())
            .collect();
        let held: HashSet<&PublicKey> = accounts
            .iter()
            .copied()
            .chain([Some(&root.public_key), new_root].into_iter().flatten())
            .collect();
        let recovery_keys = [
            root.recovery.as_ref(),
            pending.and_then(|one| one.recovery.as_ref()),
        ];
        let is_recovery_apart = recovery_keys
            .into_iter()
            .flatten()
            .all(|key| !held.contains(key));
        is_recovery_apart && new_root.is_none_or(|key| !accounts.contains(key))
    }

    /// Device ids are unique per person; device keys are unique in the org, are not account or root
    /// keys, and are not revoked.
    fn validate_devices(&self) -> Result<(), String> {
        let node_keys = self.node_keys();
        let devices: Vec<&Device> = self.people.iter().flat_map(|p| &p.devices).collect();
        let is_usable = |device: &&Device| {
            label_ok(&device.label)
                && !node_keys.contains(&device.public_key)
                && !self.revoked.contains(&device.public_key)
        };
        if !devices.iter().all(is_usable)
            || !unique_keys(devices.iter().map(|d| &d.public_key))
            || !self
                .people
                .iter()
                .all(|p| unique(p.devices.iter().map(|d| &d.id)))
        {
            return Err("a device has a malformed label, a repeated id or key, or a key that is an account, root, or revoked key".into());
        }
        Ok(())
    }

    /// Checks the definition: label lengths, duplicate ids, keys, and that its units, heads, people and teams refer
    /// to each other correctly, in whichever shape it is written.
    pub fn validate(&self) -> Result<(), String> {
        self.validate_any_shape()
    }

    /// `validate`, for either shape.
    pub(crate) fn validate_any_shape(&self) -> Result<(), String> {
        if !label_ok(&self.label) || self.version == 0 || (self.version == 1) != self.prev.is_none()
        {
            return Err("malformed org label or version".into());
        }
        if !unique(self.people.iter().map(|p| &p.id))
            || !unique(self.people.iter().map(|p| &p.account))
        {
            return Err("a person or an account appears twice".into());
        }
        let are_node_keys_ed25519 = self.node_keys().into_iter().all(PublicKey::is_ed25519);
        if !self.are_recovery_keys_apart() {
            return Err(
                "a recovery key, or a key a started recovery names, is the root key or an account key"
                    .into(),
            );
        }
        if !are_node_keys_ed25519 {
            return Err("account and root keys must be Ed25519".into());
        }
        self.validate_hosted()?;
        if !self.people.iter().all(|p| label_ok(&p.label)) {
            return Err("malformed person label".into());
        }
        match self.shape {
            None => self.validate_departments_and_teams()?,
            Some(crate::org_units::UNIT_SHAPE) => crate::org_units::validate(self)?,
            Some(other) => return Err(format!("unknown shape {other}")),
        }
        let plans: Vec<TeamPlan> = self.teams().filter_map(|t| t.plan).collect();
        if !plans.iter().all(|plan| plan.allocation.total() == 100) {
            return Err("a team's plan allocation does not add up to 100".into());
        }
        crate::outcome::validate(self)?;
        crate::seat::validate(self)?;
        crate::unit_keys::validate(self)?;
        self.validate_devices()
    }

    /// The structure of a definition written with departments and teams, which holds none of the fields of one
    /// written in units: the two shapes never mix.
    fn validate_departments_and_teams(&self) -> Result<(), String> {
        let has_unit_fields = self.head.is_some()
            || !self.units.is_empty()
            || !self.agents.is_empty()
            || self
                .people
                .iter()
                .any(|p| p.unit.is_some() || p.kind.is_some())
            || self.seats.iter().any(|seat| seat.unit.is_some());
        if has_unit_fields {
            return Err(
                "a definition with no shape has a field of one written in units (units, agents, head, unit, kind)"
                    .into(),
            );
        }
        if !unique(self.departments.iter().map(|d| &d.id))
            || !unique(self.teams.iter().map(|t| &t.id))
        {
            return Err("a department or a team appears twice".into());
        }
        let departments: HashSet<_> = self.departments.iter().map(|d| &d.id).collect();
        let people: HashSet<_> = self.people.iter().map(|p| &p.id).collect();
        let is_known_department =
            |id: &Option<Id>| id.as_ref().is_none_or(|one| departments.contains(one));
        if !self.departments.iter().all(|d| {
            label_ok(&d.label)
                && is_known_department(&d.parent)
                && d.head.as_ref().is_none_or(|h| people.contains(h))
        }) {
            return Err("malformed department label, or its parent or head is missing".into());
        }
        if self.has_department_cycle() {
            return Err("a department is under itself".into());
        }
        if !self
            .people
            .iter()
            .all(|p| is_known_department(&p.department))
        {
            return Err("a person's department is missing".into());
        }
        if !self.teams.iter().all(|t| {
            label_ok(&t.label) && is_known_department(&t.department) && is_node_origin(&t.node)
        }) {
            return Err("malformed team label, department, or node URL".into());
        }
        Ok(())
    }

    /// A member has an account key exactly when it is not hosted. A hosted member's account is its member id,
    /// it has at least one device (its only way to act), and it is never the root's account, whose node holds
    /// the root key.
    fn validate_hosted(&self) -> Result<(), String> {
        for person in &self.people {
            if person.public_key.is_some() == person.is_hosted() {
                return Err(format!(
                    "member {} must have an account key, or be hosted with none",
                    person.id
                ));
            }
            let is_hosted_well = person.account == person.id
                && !person.devices.is_empty()
                && person.account != self.root.account;
            if person.is_hosted() && !is_hosted_well {
                return Err(format!(
                    "hosted member {} needs its member id as its account, a device, and not to be the root",
                    person.id
                ));
            }
        }
        Ok(())
    }

    /// Whether following parents from some department leads back to it. Departments form a tree.
    fn has_department_cycle(&self) -> bool {
        let parent_of = |id: &Id| {
            self.departments
                .iter()
                .find(|one| &one.id == id)
                .and_then(|one| one.parent.as_ref())
        };
        self.departments.iter().any(|start| {
            let mut at = start.parent.as_ref();
            for _ in 0..self.departments.len() {
                match at {
                    Some(id) if id == &start.id => return true,
                    Some(id) => at = parent_of(id),
                    None => return false,
                }
            }
            at.is_some()
        })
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

/// Version 1: signed by the root key and well formed.
pub fn verify_genesis(doc: &SignedOrg) -> Result<(), String> {
    let body = &doc.body;
    // An org starts with departments and teams, and moves to units by a version the root signs once every node
    // of the org reads units (`unitShape`): a version 1 in units would reach nodes that were never checked.
    if body.is_in_units() {
        return Err("an org starts with departments and teams, and moves to units later".into());
    }
    if body.version != 1
        || doc.signer != body.root.account
        || !doc.verify(Kind::Org, &body.root.public_key)
    {
        return Err("the signature of version 1 does not match".into());
    }
    body.validate()
}

/// Who may sign the next version, and what it then may change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Succession {
    /// Signed by the root key: anything but the recovery key (which it may only add while there is
    /// none), and never a pending recovery, so it cancels one that waits.
    Root,
    /// Signed by the recovery key, starting a recovery: it only sets `root.pending`.
    RecoveryStart,
    /// Signed by the recovery key, finishing a recovery: it only applies `root.pending`. A node takes it
    /// only after holding the start for `RECOVERY_WAIT_SECONDS` by its own clock.
    RecoveryFinish,
    /// Signed by the key of `unit`'s delegation and marked by the sequencer key: it changes only what is below
    /// that unit (`unit_keys`).
    Unit { unit: Id },
}

/// Whether `next` is the next version of `now`: one version higher, linked to its fingerprint, signed
/// by the current root key or recovery key, and changing only what that key may change.
pub fn verify_successor(current: &SignedOrg, next: &SignedOrg) -> Result<Succession, String> {
    let (now, body) = (&current.body, &next.body);
    if body.org != now.org
        || body.version != now.version + 1
        || body.prev.as_deref() != Some(current.digest().as_str())
    {
        return Err(format!(
            "not the next version after version {} of {}",
            now.version, now.org
        ));
    }
    let succession = succession(current, next)?;
    crate::org_units::check_shape_change(now, body)?;
    body.validate()?;
    Ok(succession)
}

/// Whether `next` is the next version of `now` signed by the root key. A node that asked the root's
/// node for a change (a join, a device) takes only this from its answer; a recovery comes by gossip,
/// where the node counts its wait.
pub fn verify_root_successor(current: &SignedOrg, next: &SignedOrg) -> Result<(), String> {
    match verify_successor(current, next)? {
        Succession::Root => Ok(()),
        _ => Err("not signed by the current root key".into()),
    }
}

fn succession(current: &SignedOrg, next: &SignedOrg) -> Result<Succession, String> {
    // A version that names a unit is a unit's key's, and only its rule takes it; every other version is checked
    // with `verify`, which refuses a document that names a unit or carries a mark.
    if next.unit.is_some() {
        return crate::unit_keys::succession(current, next);
    }
    let (now, body) = (&current.body.root, &next.body.root);
    let is_signed_by = |key: &PublicKey| next.signer == now.account && next.verify(Kind::Org, key);
    if is_signed_by(&now.public_key) {
        if body.pending.is_some() {
            return Err("the root key does not start a recovery".into());
        }
        if now.recovery.is_some() && body.recovery != now.recovery {
            return Err("only the recovery key replaces the recovery key".into());
        }
        return Ok(Succession::Root);
    }
    if !now.recovery.as_ref().is_some_and(is_signed_by) {
        return Err("not signed by the current root key".into());
    }
    let mut expected = OrgDefinition::successor_of(current, next.body.at.clone());
    let succession = match &now.pending {
        None => {
            let pending = body
                .pending
                .as_ref()
                .ok_or("a recovery start names no change")?;
            if pending.public_key.is_none()
                && pending.recovery.is_none()
                && pending.sequencer.is_none()
            {
                return Err("a recovery start names no change".into());
            }
            expected.root.pending = Some(pending.clone());
            Succession::RecoveryStart
        }
        Some(pending) => {
            // A finished recovery sets the sequencer key its start named, and none when it named none, and clears
            // every delegation: the root that handed them out, and the node that held the old sequencer key, are
            // the ones being replaced.
            expected.root = Root {
                account: now.account.clone(),
                public_key: pending.public_key.clone().unwrap_or(now.public_key.clone()),
                recovery: pending.recovery.clone().or(now.recovery.clone()),
                pending: None,
                sequencer: pending.sequencer.clone(),
                delegations: vec![],
            };
            Succession::RecoveryFinish
        }
    };
    if expected != next.body {
        return Err("the recovery key changes nothing but the root".into());
    }
    Ok(succession)
}
