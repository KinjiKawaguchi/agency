//! The code a refusal carries beside its sentence (docs/protocol.md, "Refusals"): a 400, a 401 or a 409 of the Client
//! API names why in a closed list, and so do a few refusals with a 403 or a 404, so that a client says the reason in the
//! viewer's language and keeps the node's sentence only for a code it does not know. The names are protocol, not screen
//! words.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Why a request was refused. `Invalid` and `Conflict` are the codes of every 400 and 409
/// that has no reason of its own in this list; the others are the reasons the clients' screens show today. Every 401
/// has a reason of its own, so that a client tells a sign-in that is gone from a signature it cannot take. A 403 or a 404
/// has a code only for the reasons listed here, all of them about a message to an agent, and any other has none.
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
    // 401
    /// The request carries no sign-in the node can verify: none, or one that is expired, for another audience or
    /// issuer, signed by a key the provider does not publish, or whose signature does not match. The person signs in
    /// again; no 403 is ever answered for a sign-in the node could not verify.
    SignInAgain,
    /// A signed body names as its signer no device the definition lists for its account: a device that was removed, or
    /// one that was never added. Signing in again changes nothing.
    DeviceNotListed,
    /// A signed body's signature does not verify with the key of the device it names. Signing in again changes nothing.
    SignatureDoesNotMatch,
    // 403
    /// This node does not send the message: whoever is signed in is not the node's owner, or the message is another
    /// account's. Sending it again changes nothing.
    MessageNotAllowed,
    // 404
    /// The agent has left the org: a version of the org this node keeps had it, and the current one does not.
    AgentGone,
    /// The team has left the org (a version of the org this node keeps had it, and the current one does not), or this
    /// node holds no such org.
    TeamGone,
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
    /// Nobody can know whether the decision took effect: the team's node stopped while it was applying it, or a try was
    /// handed over whose end is not known.
    EnvelopeCutShort,
    /// A claim link was asked for the node owner's own address.
    ClaimEmailIsOwner,
    /// A claim link was asked for an address that is a guest already.
    ClaimEmailIsGuest,
    /// The org's root key is asked for at a terminal only (a passphrase), so the change is made there.
    RootKeyAtTerminal,
    /// The machine that holds the root key shows a prompt already, of this or another change.
    PromptUp,
    /// The machine that holds the root key puts up no prompt for a while: one was refused, or many went up.
    PromptPaused,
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
        Self::SignInAgain,
        Self::DeviceNotListed,
        Self::SignatureDoesNotMatch,
        Self::MessageNotAllowed,
        Self::AgentGone,
        Self::TeamGone,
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
        Self::EnvelopeCutShort,
        Self::ClaimEmailIsOwner,
        Self::ClaimEmailIsGuest,
        Self::RootKeyAtTerminal,
        Self::PromptUp,
        Self::PromptPaused,
    ];

    /// The HTTP status this code goes with: 400 for the codes of an input the node cannot take, 401 for those of a
    /// sign-in or a signature it cannot take, 403 for what the caller may not do, 404 for what is gone, 409 for those of a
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
            Self::SignInAgain | Self::DeviceNotListed | Self::SignatureDoesNotMatch => 401,
            Self::MessageNotAllowed => 403,
            Self::AgentGone | Self::TeamGone => 404,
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
            | Self::TeamMovedAway
            | Self::EnvelopeCutShort
            | Self::ClaimEmailIsOwner
            | Self::ClaimEmailIsGuest
            | Self::RootKeyAtTerminal
            | Self::PromptUp
            | Self::PromptPaused => 409,
        }
    }

    /// The code of a refusal with no reason of its own, for a 400 or a 409; none for any other status (a 401 always
    /// has a reason of its own).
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
            Self::SignInAgain => "signInAgain",
            Self::DeviceNotListed => "deviceNotListed",
            Self::SignatureDoesNotMatch => "signatureDoesNotMatch",
            Self::MessageNotAllowed => "messageNotAllowed",
            Self::AgentGone => "agentGone",
            Self::TeamGone => "teamGone",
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
            Self::EnvelopeCutShort => "envelopeCutShort",
            Self::ClaimEmailIsOwner => "claimEmailIsOwner",
            Self::ClaimEmailIsGuest => "claimEmailIsGuest",
            Self::RootKeyAtTerminal => "rootKeyAtTerminal",
            Self::PromptUp => "promptUp",
            Self::PromptPaused => "promptPaused",
        }
    }

    /// The code a text names, or none for one this list does not hold.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|code| code.as_str() == text)
    }
}

/// The body of a refusal: the node's sentence, and the code when it has one. `code` is a text, not a `RefusalCode`, so that a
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
