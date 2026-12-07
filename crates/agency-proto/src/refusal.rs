//! The code a refusal carries beside its sentence (docs/protocol.md, "Refusals"): a 400 or a 409 of the Client
//! API names why in a closed list, so that a client says the reason in the viewer's language and keeps the node's
//! sentence only for a code it does not know. The names are protocol, not screen words.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Why a request was refused with a 400 or a 409. `Invalid` and `Conflict` are the codes of every refusal that
/// has no reason of its own in this list; the others are the reasons the clients' screens show today.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RefusalCode {
    // 400
    /// Any 400 with no reason of its own below.
    Invalid,
    /// The envelope names another org or team than the one it was sent to.
    EnvelopeElsewhere,
    /// The envelope's time is out of range: it expired, or is too far ahead.
    EnvelopeExpired,
    /// The envelope was made before the team came to this node.
    EnvelopeBeforeTeamHere,
    /// A later decision for the ticket was already applied.
    NewerDecisionApplied,
    /// A number's date is more than a day ahead or more than ten years back.
    NumberDateOutOfRange,
    /// A weekly budget is above the most the node takes.
    BudgetAboveLimit,
    // 409
    /// Any 409 with no reason of its own below.
    Conflict,
    /// A KPI already keeps as many observations as it may.
    ObservationsFull,
    /// The unit already has the weekly budget that was asked for.
    BudgetAlreadySet,
    /// The unit has no weekly budget to take away.
    BudgetNotSet,
    /// The org already has a KPI with that id.
    KpiExists,
    /// The KPI is already as the change makes it.
    KpiUnchanged,
    /// A team still aims an epic at the KPI.
    KpiStillAimed,
    /// A unit still has the KPI as a target.
    KpiStillTargeted,
    /// The team has no plan to aim from.
    PlanMissing,
    /// The team aims no such epic at that KPI.
    AimMissing,
    /// The team already has that aim.
    AimExists,
    /// The team already has as many aims as it may.
    AimsFull,
    /// A change names a KPI the org does not list.
    KpiUnlisted,
    /// The unit already has that target.
    TargetExists,
    /// The org already has as many targets as it may.
    TargetsFull,
    /// The unit has no such target.
    TargetMissing,
    /// The device's key was removed from an org of the account (it is in that org's revoked list), so it cannot be added again.
    DeviceKeyRevoked,
    /// The team's current version places it on another node than this one, which held it before.
    TeamMovedAway,
}

impl RefusalCode {
    /// Every code, in the order the protocol lists them.
    pub const ALL: &'static [RefusalCode] = &[
        Self::Invalid,
        Self::EnvelopeElsewhere,
        Self::EnvelopeExpired,
        Self::EnvelopeBeforeTeamHere,
        Self::NewerDecisionApplied,
        Self::NumberDateOutOfRange,
        Self::BudgetAboveLimit,
        Self::Conflict,
        Self::ObservationsFull,
        Self::BudgetAlreadySet,
        Self::BudgetNotSet,
        Self::KpiExists,
        Self::KpiUnchanged,
        Self::KpiStillAimed,
        Self::KpiStillTargeted,
        Self::PlanMissing,
        Self::AimMissing,
        Self::AimExists,
        Self::AimsFull,
        Self::KpiUnlisted,
        Self::TargetExists,
        Self::TargetsFull,
        Self::TargetMissing,
        Self::DeviceKeyRevoked,
        Self::TeamMovedAway,
    ];

    /// The HTTP status this code goes with: 400 for the codes of an input the node cannot take, 409 for those of a
    /// state it cannot change from.
    pub const fn status(self) -> u16 {
        match self {
            Self::Invalid
            | Self::EnvelopeElsewhere
            | Self::EnvelopeExpired
            | Self::EnvelopeBeforeTeamHere
            | Self::NewerDecisionApplied
            | Self::NumberDateOutOfRange
            | Self::BudgetAboveLimit => 400,
            Self::Conflict
            | Self::ObservationsFull
            | Self::BudgetAlreadySet
            | Self::BudgetNotSet
            | Self::KpiExists
            | Self::KpiUnchanged
            | Self::KpiStillAimed
            | Self::KpiStillTargeted
            | Self::PlanMissing
            | Self::AimMissing
            | Self::AimExists
            | Self::AimsFull
            | Self::KpiUnlisted
            | Self::TargetExists
            | Self::TargetsFull
            | Self::TargetMissing
            | Self::DeviceKeyRevoked
            | Self::TeamMovedAway => 409,
        }
    }

    /// The code of a refusal with no reason of its own, for a 400 or a 409; none for any other status.
    pub const fn for_status(status: u16) -> Option<Self> {
        match status {
            400 => Some(Self::Invalid),
            409 => Some(Self::Conflict),
            _ => None,
        }
    }

    /// The code's name on the wire: the variant's name with a small first letter.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Invalid => "invalid",
            Self::EnvelopeElsewhere => "envelopeElsewhere",
            Self::EnvelopeExpired => "envelopeExpired",
            Self::EnvelopeBeforeTeamHere => "envelopeBeforeTeamHere",
            Self::NewerDecisionApplied => "newerDecisionApplied",
            Self::NumberDateOutOfRange => "numberDateOutOfRange",
            Self::BudgetAboveLimit => "budgetAboveLimit",
            Self::Conflict => "conflict",
            Self::ObservationsFull => "observationsFull",
            Self::BudgetAlreadySet => "budgetAlreadySet",
            Self::BudgetNotSet => "budgetNotSet",
            Self::KpiExists => "kpiExists",
            Self::KpiUnchanged => "kpiUnchanged",
            Self::KpiStillAimed => "kpiStillAimed",
            Self::KpiStillTargeted => "kpiStillTargeted",
            Self::PlanMissing => "planMissing",
            Self::AimMissing => "aimMissing",
            Self::AimExists => "aimExists",
            Self::AimsFull => "aimsFull",
            Self::KpiUnlisted => "kpiUnlisted",
            Self::TargetExists => "targetExists",
            Self::TargetsFull => "targetsFull",
            Self::TargetMissing => "targetMissing",
            Self::DeviceKeyRevoked => "deviceKeyRevoked",
            Self::TeamMovedAway => "teamMovedAway",
        }
    }

    /// The code a text names, or none for one this list does not hold.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|code| code.as_str() == text)
    }
}

/// The body of a 400 or a 409: the node's sentence, and the code. `code` is a text, not a `RefusalCode`, so that a
/// client that reads a code a newer node added still has the sentence: it takes the text as a `RefusalCode` only
/// when it is one it knows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct Refusal {
    pub error: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

impl Refusal {
    /// The body of a refusal with `status`: `reason` when it is a code of that status, and otherwise the generic code
    /// of the status (a code of the other status would tell a client the wrong thing). No code for any other status.
    pub fn of(status: u16, message: &str, reason: Option<RefusalCode>) -> Self {
        let code = reason
            .filter(|code| code.status() == status)
            .or_else(|| RefusalCode::for_status(status));
        Self {
            error: message.to_owned(),
            code: code.map(|code| code.as_str().to_owned()),
        }
    }

    /// The code of this refusal, when the list holds it.
    pub fn known_code(&self) -> Option<RefusalCode> {
        self.code.as_deref().and_then(RefusalCode::parse)
    }

    /// What a client with words for the codes it knows says: those words for a known code, and this node's sentence
    /// for anything else.
    pub fn say(&self, words_of: impl Fn(RefusalCode) -> Option<String>) -> String {
        self.known_code()
            .and_then(words_of)
            .unwrap_or_else(|| self.error.clone())
    }
}
