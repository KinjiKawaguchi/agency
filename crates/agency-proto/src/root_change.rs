//! Root signatures that someone else asked for (a join, a device change), held by a root's node whose root
//! key needs the owner's presence until the owner signs them together (docs/protocol.md, "Pending root
//! changes").
use crate::history::HistoryChange;
use crate::ids::Id;
use crate::org::SignedOrg;
use crate::outcome::{Currency, GoodWhen, Kpi, KpiKind, KpiUnit};
use crate::target::TargetValue;
use crate::timestamp::Date;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How long a held change waits for the owner before it is dropped.
pub const PENDING_ROOT_DAYS: i64 = 7;

/// The answer `202 Accepted` carries: the handle of the held change, and what to tell the person who asked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PendingRootAnswer {
    /// 32 random bytes as unpadded base64url. For a join, the joiner fetches the signed version with it.
    pub pending: String,
    pub message: String,
}

/// What the root's node answered to a join or a device change.
#[derive(Clone, Debug, PartialEq)]
pub enum RootAnswer {
    /// It signed the next version at once.
    Signed(Box<SignedOrg>),
    /// It holds the change for the owner to sign.
    Pending(PendingRootAnswer),
}

/// A held change, as the owner's desk shows it. A client words it from `kind` and the fields in the screen's
/// language, and shows `what` only for a kind it does not know.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct RootChangeRef {
    pub id: String,
    pub org: Id,
    pub kind: RootChangeKind,
    /// The member it is for: the joiner (`addMember`), or the device's owner.
    pub member: Id,
    /// The new member's name (`addMember`), or the device's label (`addDevice`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The device's id (`addDevice`, `removeDevice`), so a client knows the device it approved is held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<Id>,
    /// The key the change puts in the org: a joiner's account key (`addMember`), the key of a device added
    /// (`addDevice`) or of a seat's claiming device (`claimSeat`). An approval binds it (`held_approval`), so an approval
    /// of "add device "iPhone"" is good for that key only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<crate::keys::PublicKey>,
    /// Where that key is kept, as the device says (`addDevice`, `claimSeat`): an approval of a device of a better custody
    /// needs a device of that custody (`held_approval::rank_needed`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_custody: Option<crate::org::Custody>,
    /// The team an aim is of (`setAim`, `clearAim`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<Id>,
    /// The project an aim is of, as the team's plan has it (`setAim`, `clearAim`): printable text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub epic: Option<String>,
    /// The KPI an aim is at, or that it is taken off (`setAim`, `clearAim`); the KPI of a target (`setTarget`,
    /// `clearTarget`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kpi: Option<Id>,
    /// The KPI a `setAim` moves the aim away from, when it changes one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<Id>,
    /// The unit a target is of (`setTarget`, `clearTarget`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<Id>,
    /// The value a `setTarget` gives the target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<TargetValue>,
    /// The date by which a `setTarget` says the value is reached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Date>,
    /// The weekly budget a `setUnitBudget` gives the unit, in whole US dollars.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weekly_budget_usd: Option<u32>,
    /// The version a held `unitChange` was signed after: it is taken only while that is still the newest version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number")]
    pub after: Option<u64>,
    /// What a held `unitChange` does, one change to a line, written by the node from the difference between the
    /// versions and never from the holder's words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub changes: Vec<String>,
    /// Each of `changes` as fields, in the same order (capability `heldChangeDetails`), as the history gives them; left
    /// out as a whole where the node cannot say them of every line, and the lines are then the node's sentences alone.
    /// The digest of an approval leaves them out, so no device approves a change that carries them
    /// (`held_approval::rank_needed`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_details: Option<Vec<HistoryChange>>,
    /// The custodies a `setTalkCustody` lets write to the agents of `team`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custody: Option<Vec<crate::org::Custody>>,
    /// The KPI an `addKpi` states, whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_kpi: Option<Kpi>,
    /// What it changes, in English words: `add member carol ("Carol")`, `add device "iPhone" for bob`.
    pub what: String,
    pub received_at: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RootChangeKind {
    AddMember,
    AddDevice,
    RemoveDevice,
    /// A device of a member gets a new label (docs/protocol.md, "Devices"): `member` is the person, `device` the
    /// device's id, and `label` the new label.
    RenameDevice,
    /// A seat becomes a member the root's node hosts, with the device of the person who claimed it: `member` is the
    /// seat's id, `label` the device's label, and `device` its id.
    ClaimSeat,
    /// The owner's app states that a team's plan aims a project at a KPI (docs/protocol.md, "An aim, from the
    /// owner's client"): `member` is the owner, and `team`, `epic`, `kpi` (and `replaces`) say what.
    SetAim,
    /// The owner's app takes an aim out of a team's plan.
    ClearAim,
    /// The owner's app sets or changes a unit's target (docs/protocol.md, "A target, from the owner's client"):
    /// `member` is the owner, and `unit`, `kpi`, `value` and `by` say what.
    SetTarget,
    /// The owner's app takes a unit's target out: `unit` and `kpi` say which.
    ClearTarget,
    /// The owner's app sets or changes a unit's weekly budget (docs/protocol.md, "A unit's budget, from the owner's
    /// client"): `member` is the owner, and `unit` and `weeklyBudgetUsd` say what.
    SetUnitBudget,
    /// The owner's app takes a unit's weekly budget away: `unit` says which.
    ClearUnitBudget,
    /// A version the agent that holds a unit's key signed, held for the owner because it arms or removes more than the
    /// delegation allows (docs/protocol.md, "An agent-held delegation"): `member` is the holder, and `unit`, `after`
    /// and `changes` say what.
    UnitChange,
    /// The owner's app says which devices may write to a team's agents (docs/protocol.md, "Who may write, from the
    /// owner's client"): `member` is the owner, and `team` and `custody` say what.
    SetTalkCustody,
    /// The owner's app states a new KPI of the org (docs/protocol.md, "A KPI, from the owner's client"): `member` is the
    /// owner, and `newKpi` says what.
    AddKpi,
}

/// The body of `POST /api/orgs/<org>/teams/<team>/aims` and `…/aims/clear`: a project's aim, as the team's plan
/// has it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct AimInput {
    /// The project: an item reference. A `setAim` takes only one under an envelope target's rule.
    pub epic: String,
    /// The KPI of the org the project aims at, or the aim to take out.
    pub kpi: Id,
    /// Only for stating an aim: the KPI the project's aim is moved away from, in the same version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<Id>,
}

/// The answer to an aim change the root's key signed at once: the version that carries it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AimChanged {
    pub org: Id,
    pub team: Id,
    #[ts(type = "number")]
    pub version: u64,
}

/// What a KPI counts, as a client names it; `money` names its currency beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum KpiUnitName {
    Money,
    Percent,
    Count,
    Ratio,
    Seconds,
}

/// The body of `POST /api/orgs/<org>/kpis`: a KPI the org starts to state, with what `agency kpi-add` takes. Whether
/// a team is shown its number is not asked here: it is not.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct KpiInput {
    pub id: Id,
    pub label: String,
    pub kind: KpiKind,
    pub unit: KpiUnitName,
    /// The ISO 4217 code of a money KPI, and of no other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<Currency>,
    pub good_when: GoodWhen,
}

impl KpiInput {
    /// The KPI it states, or why its unit and its currency do not go together.
    pub fn into_kpi(self) -> Result<Kpi, &'static str> {
        let unit = match (self.unit, self.currency) {
            (KpiUnitName::Money, Some(currency)) => KpiUnit::Money { currency },
            (KpiUnitName::Money, None) => return Err("a money KPI names its currency"),
            (_, Some(_)) => return Err("only a money KPI names a currency"),
            (KpiUnitName::Percent, None) => KpiUnit::Percent,
            (KpiUnitName::Count, None) => KpiUnit::Count,
            (KpiUnitName::Ratio, None) => KpiUnit::Ratio,
            (KpiUnitName::Seconds, None) => KpiUnit::Seconds,
        };
        Ok(Kpi {
            id: self.id,
            label: self.label,
            kind: self.kind,
            unit,
            good_when: self.good_when,
            shown_to_teams: false,
        })
    }
}

/// The answer to a new KPI the root's key signed at once: the version that states it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KpiAdded {
    pub org: Id,
    pub kpi: Id,
    #[ts(type = "number")]
    pub version: u64,
}

/// What the owner is told while a change waits for the root key's node.
pub fn waiting_message() -> String {
    "Approved here; it takes effect once the root key's node signs it: run `agency root-sign` there.".into()
}

/// The body of `POST /api/orgs/<org>/units/<unit>/targets`: the target the unit gets for a KPI, which replaces the one
/// it has for that KPI.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct TargetInput {
    pub kpi: Id,
    pub value: TargetValue,
    pub by: Date,
}

/// The body of `POST /api/orgs/<org>/units/<unit>/targets/clear`: the KPI whose target the unit loses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct TargetClearInput {
    pub kpi: Id,
}

/// The body of `POST /api/orgs/<org>/units/<unit>/budget`: the unit's weekly budget, in whole US dollars.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct UnitBudgetInput {
    pub weekly_budget_usd: u32,
}

/// The answer to a unit's budget change the root's key signed at once: the version that carries it, and the units
/// (the one changed, the one above it) whose units directly below are now given more than they have. Told, never
/// refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UnitBudgetChanged {
    pub org: Id,
    pub unit: Id,
    #[ts(type = "number")]
    pub version: u64,
    pub exceeded: Vec<Id>,
}

/// The answer to a unit's budget change held for the root key's presence: the handle, what the owner is told, and the
/// units the change leaves given more than they have once it is signed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UnitBudgetHeld {
    pub pending: String,
    pub message: String,
    pub exceeded: Vec<Id>,
}

/// The answer to a target change the root's key signed at once: the version that carries it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TargetChanged {
    pub org: Id,
    pub unit: Id,
    #[ts(type = "number")]
    pub version: u64,
}

/// The body of `POST /api/orgs/<org>/teams/<team>/talk-custody`: the custodies that may write to the team's agents,
/// `["hardware"]` or `["hardware", "browser"]` (`team_talk::check_talk_custody`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct TalkCustodyInput {
    pub custody: Vec<crate::org::Custody>,
}

/// The answer to a change of who may write to a team's agents that the root's key signed at once: the version that
/// carries it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TalkCustodyChanged {
    pub org: Id,
    pub team: Id,
    #[ts(type = "number")]
    pub version: u64,
}
