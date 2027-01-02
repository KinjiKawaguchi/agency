//! An org's change history in words (docs/protocol.md, "Org definition"): every version a node keeps, which key
//! signed it, and what it changed. `agency audit --json` prints one `HistoryEntry` per line and
//! `GET /api/orgs/<org>/history` answers them as `OrgHistory`; both are worked out by the same function of the
//! node, so the two never disagree.
use crate::agent_settings::RunsOn;
use crate::org::{printable, Allocation, Custody, Role};
use crate::org_nodes::NodeProofMode;
use crate::outcome::{GoodWhen, KpiKind, KpiUnit};
use crate::Id;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

mod key_terms;
mod plan_terms;
pub use key_terms::{KeyBound, KeyReach, KeyTerm};
pub use plan_terms::{EpicAim, KpiTarget, Participant};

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

/// What a change did that needs no value beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ChangeStep {
    /// The org is written in units from this version on.
    MovedToUnits,
    /// The version differs in something the node has no words for.
    Unnamed,
    /// The unit stays, and is a team or a department now: with the team or the department that goes, and with the one
    /// that comes.
    UnitTurned,
    /// The team, which is added, runs on a node now: the change's `place`.
    Placed,
    /// The member or the device has another key.
    NewKey,
    /// The member has a key, and had none: the root's node hosted them.
    FirstKey,
    /// The member has no key any more: the root's node hosts them.
    NoKey,
    /// The member is an account that only hosts teams.
    HostsTeams,
    /// The member is a person, and no longer an account that only hosts teams.
    Person,
    /// No one heads the org or the unit.
    NoHead,
    /// No member owns the team.
    NoOwner,
    /// No agent is said to have added the unit.
    NoAdder,
    /// No rule says who may write to the team's agents.
    NoTalkCustody,
    /// The team, or the teams of the node, are no longer asked for a node's proof.
    NoNodeProof,
    /// The agent has no job any more.
    NoJob,
    /// The agent has a brief, and had none. Its text is not in the history.
    BriefGiven,
    /// The agent's brief is another one. Its text is not in the history.
    BriefChanged,
    BriefCleared,
    /// Nothing says any more what the agent runs on.
    NoRunsOn,
    /// The agent's id is never used again.
    IdRetired,
    /// The agent's id, which was retired, may be used again.
    IdFreeAgain,
    /// The team has practices, and had none. Their text is not in the history.
    PracticesGiven,
    /// The team's practices are others. Their text is not in the history.
    PracticesChanged,
    PracticesCleared,
    /// Nothing says any more which runtime the teams of the node run with.
    NoRuntime,
    NoSevenDayThreshold,
    /// It is in no unit any more.
    NoUnit,
    /// Nothing says where the device's key is kept.
    NoCustody,
    /// The owner of the team that asks answers for the seat, since it names no one who does.
    TeamOwnerAnswers,
    /// The org says what to ask the member, the seat or the external party about, and did not before. The text is not in
    /// the history.
    AskAboutGiven,
    /// What to ask the member, the seat or the external party about is another text. It is not in the history.
    AskAboutChanged,
    AskAboutCleared,
    /// The root's node hosts the member, who has no node.
    HostedByRoot,
    NotHostedByRoot,
    /// The org states no plan for the team any more.
    NoPlan,
    /// A team that aims at the KPI may see its latest number.
    ShownToTeams,
    NotShownToTeams,
}

/// A person, an agent, a unit, an external party or a seat of the org, by its id and its name: the one the later
/// version gives it, and for what that version no longer has, the one of the version before.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct NamedId {
    pub id: Id,
    /// Made printable. Absent where the org has no one thing of this id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl NamedId {
    pub fn new(id: Id, name: Option<&str>) -> Self {
        Self {
            id,
            name: name.map(printable),
        }
    }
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
    /// The unit it was in, of something that moved or is in no unit any more (`was`).
    InUnit(NamedId),
    /// The name of the node the team moved to; its origin where the org gives it no name, or one that could mean another
    /// node.
    Node(String),
    /// What the member is now, or was added as.
    Role(Role),
    Root(RootStep),
    /// The account that holds the root now.
    Account(Id),
    Step(ChangeStep),
    /// The name it has now, when the sentence says that it was renamed.
    Name(String),
    /// Who heads the org or the unit now.
    Head(NamedId),
    /// The member who owns the team now.
    Owner(NamedId),
    /// The agent that is said to have added the unit.
    AddedBy(NamedId),
    /// The custodies whose keys may write to the team's agents.
    TalkCustody(Vec<Custody>),
    /// The id a member takes: what was addressed to it reaches that member. Its name is that of the seat it was, and is
    /// absent where the id is no seat.
    Takes(NamedId),
    /// The id a member gives up.
    GivesUp(NamedId),
    /// The team is asked for its node's proof, and was not before; of a node, its teams are asked for it in this mode.
    NodeProof(NodeProofMode),
    /// The proof asked of the team changed: its mode, its keys or its node. This is the mode now.
    NodeProofChanged(NodeProofMode),
    /// What the unit's key gives and where it stops: of a person's key and of a new one of an agent every term, of a
    /// changed one of an agent the terms that changed, as they are now.
    KeyTerms(Vec<KeyTerm>),
    /// How many keys are revoked, or are no longer.
    Keys(u32),
    /// The agent's job now.
    Job(String),
    /// What the agent runs on now.
    RunsOn(RunsOn),
    /// The names of the sections of the team's working settings that were set, changed or taken away, all of them. The
    /// node does not read what a section says, so its values are not in the history.
    WorkingSections(Vec<String>),
    /// The runtime that the teams of the node run with now.
    Runtime(String),
    /// The node's 7-day threshold now, in percent.
    SevenDayThreshold(u8),
    /// A member who may read the node's funding now.
    FundingReader(NamedId),
    /// A member who reads the node's funding, with another key than before.
    FundingReaderKey(NamedId),
    /// A member who may no longer read the node's funding.
    NoFundingReader(NamedId),
    /// A key that is taken for the node's proof now, in full.
    ProofKey(String),
    /// A key that is no longer taken for the node's proof, in full.
    NoProofKey(String),
    /// Where the device's key is kept now.
    Custody(Custody),
    /// When the device was added, as the definition says now.
    AddedAt(String),
    /// The members who may answer for the seat or the external party now, in order of preference, all of them.
    AnsweredBy(Vec<NamedId>),
    /// The weekly budget of the team's plan now, in whole US dollars.
    PlannedWeeklyBudgetUsd(u32),
    /// The percent of the team's work for each kind, as its plan says now.
    PlannedShares(Allocation),
    /// An aim the team's plan has now, and did not have before.
    Aim(EpicAim),
    /// An aim the team's plan no longer has.
    NoAim(EpicAim),
    KpiKind(KpiKind),
    KpiUnit(KpiUnit),
    GoodWhen(GoodWhen),
    /// The unit's target for a KPI now.
    Target(KpiTarget),
    /// The KPI the unit has no target for any more.
    NoTarget(NamedId),
    /// Whom the org knows a participant of the team as now.
    TakesPart(Participant),
    /// The name of a participant that the org no longer says anything of.
    TakesNoPart(Id),
}

impl ChangeOutcome {
    pub fn unit(name: &str) -> Self {
        Self::Unit(printable(name))
    }

    pub fn node(name: &str) -> Self {
        Self::Node(printable(name))
    }

    pub fn name(name: &str) -> Self {
        Self::Name(printable(name))
    }

    pub fn job(job: &str) -> Self {
        Self::Job(printable(job))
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
    /// The agent a unit's key is for. Absent for a person's key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<NamedId>,
    /// The name of what it was put in: of something added, the unit it is in; of a device, its member; of the sentence
    /// that places an added team, its node. As the version itself names it, made printable. Absent where it is in nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// The id of the unit that something was put in or moved to, which `place` or `became.unit` names: two units may have
    /// one name. Absent where it is in none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<Id>,
    /// What it became. Absent where one value does not say the whole of the change: its sentence says it then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub became: Option<ChangeOutcome>,
    /// What it was before, written as `became` is. Given where the sentence says from what it changed, and where something
    /// with a value of its own was taken away.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<ChangeOutcome>,
    /// Whether these fields say all that the sentence says. Where it is `false`, the sentence says more, and a reader
    /// shows it. Absent from a node older than the field, of whose lines this is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub says_all: Option<bool>,
}

impl HistoryChange {
    pub fn new(kind: ChangeKind, about: ChangeSubject) -> Self {
        Self {
            kind,
            about,
            id: None,
            name: None,
            member: None,
            agent: None,
            place: None,
            unit: None,
            became: None,
            was: None,
            says_all: None,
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

    pub fn with_agent(mut self, agent: NamedId) -> Self {
        self.agent = Some(agent);
        self
    }

    pub fn with_place(mut self, name: &str) -> Self {
        self.place = Some(printable(name));
        self
    }

    pub fn with_unit(mut self, unit: Id) -> Self {
        self.unit = Some(unit);
        self
    }

    pub fn with_outcome(mut self, became: ChangeOutcome) -> Self {
        self.became = Some(became);
        self
    }

    pub fn with_was(mut self, was: ChangeOutcome) -> Self {
        self.was = Some(was);
        self
    }

    pub fn with_says_all(mut self, says_all: bool) -> Self {
        self.says_all = Some(says_all);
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

/// The most changes that an answer of the history lists of one version, the line that counts the rest included. An
/// installed app refuses a page with a version that lists more (the Android app's `MOST_CHANGES`), so the number never
/// grows.
pub const MOST_CHANGES: usize = 200;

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
        for says_all in [true, false] {
            let marked = serde_json::to_value(change.clone().with_says_all(says_all)).unwrap();
            assert_eq!(marked["saysAll"], says_all, "written whichever it is");
        }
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
            (
                ChangeOutcome::Step(ChangeStep::HostsTeams),
                serde_json::json!({ "step": "hostsTeams" }),
            ),
            (
                ChangeOutcome::name("Ac\nme"),
                serde_json::json!({ "name": printable("Ac\nme") }),
            ),
            (
                ChangeOutcome::Head(NamedId::new(Id::parse("bob").unwrap(), Some("B\nob"))),
                serde_json::json!({ "head": { "id": "bob", "name": printable("B\nob") } }),
            ),
            (
                ChangeOutcome::GivesUp(NamedId::new(Id::parse("dan").unwrap(), None)),
                serde_json::json!({ "givesUp": { "id": "dan" } }),
            ),
            (
                ChangeOutcome::TalkCustody(vec![Custody::Hardware]),
                serde_json::json!({ "talkCustody": ["hardware"] }),
            ),
            (
                ChangeOutcome::NodeProofChanged(NodeProofMode::Require),
                serde_json::json!({ "nodeProofChanged": "require" }),
            ),
            (
                ChangeOutcome::job("Wri\nter"),
                serde_json::json!({ "job": printable("Wri\nter") }),
            ),
            (
                ChangeOutcome::KeyTerms(vec![
                    KeyTerm::PairingCode("3f2a-9c01-77be".into()),
                    KeyTerm::Reach(KeyReach {
                        whole_subtree: false,
                        units: vec![NamedId::new(Id::parse("qa").unwrap(), Some("Q\nA"))],
                        agents: vec![],
                    }),
                    KeyTerm::VersionsPerDay(3),
                    KeyTerm::Without(KeyBound::Until),
                ]),
                serde_json::json!({ "keyTerms": [
                    { "pairingCode": "3f2a-9c01-77be" },
                    { "reach": { "wholeSubtree": false, "units": [{ "id": "qa", "name": printable("Q\nA") }], "agents": [] } },
                    { "versionsPerDay": 3 },
                    { "without": "until" },
                ] }),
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
