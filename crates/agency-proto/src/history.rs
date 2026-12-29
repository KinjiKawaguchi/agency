//! An org's change history in words (docs/protocol.md, "Org definition"): every version a node keeps, which key
//! signed it, and what it changed. `agency audit --json` prints one `HistoryEntry` per line and
//! `GET /api/orgs/<org>/history` answers them as `OrgHistory`; both are worked out by the same function of the
//! node, so the two never disagree.
use crate::org::{printable, Role};
use crate::Id;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Whether a version's signature was checked, and what it showed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SignatureCheck {
    /// Made by the root key or the recovery key of the version just before it (of the version itself, for the first).
    Valid,
    /// Made by no key the version just before it names: the version was changed after it was signed, or never signed
    /// by the org's root.
    Invalid,
    /// Not checked: the version just before it is not kept here, so which keys could sign it is not known (the missing
    /// versions may have moved the root).
    NotChecked,
}

/// What a change did to what it is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ChangeKind {
    Added,
    Changed,
    Removed,
}

/// What a change is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ChangeSubject {
    /// The org itself: its name, who heads it, its shape, and a change no other subject names.
    Org,
    /// The root: its key, the account that holds it, and a recovery of it.
    Root,
    RecoveryKey,
    SequencerKey,
    /// The key a unit is delegated to.
    UnitKey,
    /// Keys the version revokes.
    RevokedKeys,
    Member,
    /// One of a member's browsers and apps.
    Device,
    Department,
    Team,
    /// The weekly budget a unit carries of its own.
    WeeklyBudget,
    Kpi,
    Seat,
    ExternalParty,
    Agent,
    Node,
}

/// What a change of the org's root is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RootStep {
    /// The root moved to another key.
    NewKey,
    /// A recovery began, which the root key can still cancel.
    RecoveryStarted,
    RecoveryCancelled,
}

/// What a change made of what it is about, where one value says the whole of the sentence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ChangeOutcome {
    /// The weekly budget the unit has now, in whole US dollars.
    WeeklyBudgetUsd(u32),
    /// The name of the unit it moved to, when nothing else of it changed.
    Unit(String),
    /// The name of the node the team moved to; its origin where the org gives it no name, or one that could mean another
    /// node.
    Node(String),
    /// What the member is now, or was added as.
    Role(Role),
    Root(RootStep),
}

impl ChangeOutcome {
    pub fn unit(name: &str) -> Self {
        Self::Unit(printable(name))
    }

    pub fn node(name: &str) -> Self {
        Self::Node(printable(name))
    }
}

/// One change of a version as fields: the change that the sentence of `changes` at the same place words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct HistoryChange {
    pub kind: ChangeKind,
    pub about: ChangeSubject,
    /// The id of what it is about, where it has one: a member, a device, a unit (also for a unit's key and weekly
    /// budget), a KPI, a seat, an external party, an agent, or a node's origin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Its name, made printable; of a removed one, the name the version before gave it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The member a device is of; for the root and a unit's key, the member who holds it after the change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member: Option<Id>,
    /// The name of what it was put in: of something added, the unit it is in; of a device, its member; of the sentence
    /// that places an added team, its node. As the version itself names it, made printable. Absent where it is in nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// What it became. Absent where one value does not say the whole of the change: its sentence says it then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub became: Option<ChangeOutcome>,
}

impl HistoryChange {
    pub fn new(kind: ChangeKind, about: ChangeSubject) -> Self {
        Self {
            kind,
            about,
            id: None,
            name: None,
            member: None,
            place: None,
            became: None,
        }
    }

    pub fn with_id(mut self, id: impl std::fmt::Display) -> Self {
        self.id = Some(printable(&id.to_string()));
        self
    }

    pub fn with_name(mut self, name: &str) -> Self {
        self.name = Some(printable(name));
        self
    }

    pub fn with_member(mut self, member: Id) -> Self {
        self.member = Some(member);
        self
    }

    pub fn with_place(mut self, name: &str) -> Self {
        self.place = Some(printable(name));
        self
    }

    pub fn with_outcome(mut self, became: ChangeOutcome) -> Self {
        self.became = Some(became);
        self
    }
}

/// Which kind of key signed a version.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SignerKey {
    Root,
    Recovery,
    /// A person's key that a unit is delegated to.
    Unit,
    /// An agent's key that a unit is delegated to.
    Agent,
}

/// Who signed a version, as fields: what `signedBy` words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct HistorySigner {
    pub key: SignerKey,
    /// The member who holds the key: of a root key, the member of the root's account; of a unit's key, the member of
    /// the account the unit is delegated to. Absent for a recovery key and an agent's key, and when the org has no
    /// member of that account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member: Option<Id>,
    /// The name of that member, or of the agent (whose id is the entry's `agent`), as the version that says which keys
    /// may sign this one named it, made printable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// One version of the org as the history shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct HistoryEntry {
    #[ts(type = "number")]
    pub version: u64,
    /// When the root signed it (`at`); absent for a version this node does not keep.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// What its signature showed; absent for a version this node does not keep.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<SignatureCheck>,
    /// Which key signed it, as the node names it, when the signature is valid. The root's key or the recovery key is
    /// `root key <fingerprint>` or `recovery key <fingerprint>`. A unit's key (a person's) is `<account>, with key
    /// <fingerprint> of unit <unit>, marked by the root's node`. An agent's key is `agent <agent>, with key <fingerprint>
    /// of unit <unit>, marked by the root's node`, followed by `, asked as "<note>"` when the agent wrote a note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_by: Option<String>,
    /// What `signed_by` words, as fields; given when `signed_by` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signer: Option<HistorySigner>,
    /// Whether its `prev` is the digest of the version just before it (a version with another `prev` is a fork of the
    /// org's history); absent when that version is not kept here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<bool>,
    /// The version its changes are counted from, when that is not the one just before it: after versions this node does
    /// not keep, the changes are those of all of them together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number")]
    pub compared_with: Option<u64>,
    /// The unit whose key signed it, when a unit's key did (a person's or an agent's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<Id>,
    /// The agent that holds the key that signed it, when that key is an agent's: the version is the agent's, and the
    /// owner can see and undo it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<Id>,
    /// What the agent said it was asked, as it wrote it with the version (made printable): the words of whoever asked
    /// the agent, which decide nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// What it changed, in words, from the version it is compared with.
    pub changes: Vec<String>,
    /// Each of `changes` as fields, in the same order; given for a version this node keeps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_details: Option<Vec<HistoryChange>>,
    /// Whether this node keeps the version. One it does not keep is listed, so that a gap is never silent.
    pub is_kept: bool,
}

/// The entries a read of the history returns when it names no `limit`.
pub const DEFAULT_LIMIT: usize = 200;
/// The most entries a read of the history may ask for.
pub const MOST_LIMIT: usize = 1000;

/// `GET /api/orgs/<org>/history`: the entries `agency audit --json` prints, oldest first, at most `limit` of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct OrgHistory {
    pub entries: Vec<HistoryEntry>,
    /// Entries after the last one were left out because of `limit`: ask again with `after` set to its `version`.
    /// Left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, type = "boolean")]
    pub more: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const SAMPLE: &str = include_str!("../../../testdata/history.sample.json");

    #[test]
    fn the_sample_survives_a_round_trip_and_leaves_out_what_has_no_value() {
        let history: OrgHistory = serde_json::from_str(SAMPLE).unwrap();
        let again = serde_json::to_value(&history).unwrap();
        assert_eq!(again, serde_json::from_str::<Value>(SAMPLE).unwrap());
        assert!(
            !SAMPLE.contains("null"),
            "an optional field is left out, never null"
        );
    }

    #[test]
    fn the_sample_has_a_kept_version_a_gap_and_a_version_compared_across_it() {
        let history: OrgHistory = serde_json::from_str(SAMPLE).unwrap();
        let entries = &history.entries;
        assert_eq!(entries[0].signature, Some(SignatureCheck::Valid));
        assert!(!entries[1].is_kept && entries[1].at.is_none());
        assert_eq!(entries[2].signature, Some(SignatureCheck::NotChecked));
        assert_eq!(entries[2].compared_with, Some(1));
    }

    #[test]
    fn an_agents_version_names_its_unit_agent_and_note_and_a_plain_one_names_none() {
        let history: OrgHistory = serde_json::from_str(SAMPLE).unwrap();
        let plain = serde_json::to_value(&history.entries[0]).unwrap();
        for field in ["unit", "agent", "note"] {
            assert!(plain.get(field).is_none(), "{field}");
        }
        let agents = HistoryEntry {
            unit: Some(Id::parse("ops").unwrap()),
            agent: Some(Id::parse("scout").unwrap()),
            note: Some("hire a tester".into()),
            ..history.entries[0].clone()
        };
        let written = serde_json::to_value(&agents).unwrap();
        assert_eq!(written["unit"], "ops");
        assert_eq!(written["agent"], "scout");
        assert_eq!(written["note"], "hire a tester");
        assert_eq!(
            serde_json::from_value::<HistoryEntry>(written).unwrap(),
            agents
        );
    }

    #[test]
    fn a_change_and_a_signer_are_written_in_camel_case_and_leave_out_what_they_have_not() {
        let change = HistoryChange::new(ChangeKind::Removed, ChangeSubject::Device)
            .with_id("laptop")
            .with_name("Lap\ntop")
            .with_member(Id::parse("bob").unwrap());
        assert_eq!(
            serde_json::to_value(&change).unwrap(),
            serde_json::json!({
                "kind": "removed", "about": "device", "id": "laptop",
                "name": printable("Lap\ntop"), "member": "bob"
            })
        );
        let bare = HistoryChange::new(ChangeKind::Added, ChangeSubject::RecoveryKey);
        assert_eq!(
            serde_json::to_value(&bare).unwrap(),
            serde_json::json!({ "kind": "added", "about": "recoveryKey" })
        );
        let signer = HistorySigner {
            key: SignerKey::Recovery,
            member: None,
            name: None,
        };
        assert_eq!(
            serde_json::to_value(&signer).unwrap(),
            serde_json::json!({ "key": "recovery" })
        );
    }

    #[test]
    fn what_a_change_became_is_one_named_value_and_its_names_are_printable() {
        let written = |became| {
            let change = HistoryChange::new(ChangeKind::Changed, ChangeSubject::Team)
                .with_place("Pro\nduct")
                .with_outcome(became);
            let value = serde_json::to_value(&change).unwrap();
            assert_eq!(value["place"], printable("Pro\nduct"));
            assert_eq!(
                serde_json::from_value::<HistoryChange>(value.clone()).unwrap(),
                change
            );
            value["became"].clone()
        };
        for (became, expected) in [
            (
                ChangeOutcome::WeeklyBudgetUsd(50),
                serde_json::json!({ "weeklyBudgetUsd": 50 }),
            ),
            (
                ChangeOutcome::unit("Scr\neens"),
                serde_json::json!({ "unit": printable("Scr\neens") }),
            ),
            (
                ChangeOutcome::node("La\nb"),
                serde_json::json!({ "node": printable("La\nb") }),
            ),
            (
                ChangeOutcome::Role(Role::Answerer),
                serde_json::json!({ "role": "answerer" }),
            ),
            (
                ChangeOutcome::Root(RootStep::RecoveryStarted),
                serde_json::json!({ "root": "recoveryStarted" }),
            ),
        ] {
            assert_eq!(written(became), expected);
        }
    }

    #[test]
    fn more_is_written_only_when_there_is_more() {
        let history: OrgHistory = serde_json::from_str(SAMPLE).unwrap();
        assert!(history.more);
        let none = OrgHistory {
            more: false,
            ..history
        };
        assert!(serde_json::to_value(&none).unwrap().get("more").is_none());
    }

    #[test]
    fn a_signature_check_is_written_in_camel_case() {
        assert_eq!(
            serde_json::to_value(SignatureCheck::NotChecked).unwrap(),
            "notChecked"
        );
    }
}
