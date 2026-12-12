//! The settings a team's harness takes from the org's definition (`applySettings` in agency-runtime/1, agency#4218):
//! who answers for the team, which participant of the harness is which member or agent, who may write to its agents,
//! and the team's plan. The node works them out from the definition it holds and hands them over, with that
//! definition, when a version changes them and when it starts; the harness brings its own configuration to them and
//! answers with the version it applied, so that nobody edits the harness's files for a change the org signed.
use crate::conversation::HandedDefinition;
use crate::ids::Id;
use crate::org::{Custody, TeamPlan};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The optional runtime operation that takes `ApplySettings`, listed in `Describe::ops`.
pub const APPLY_SETTINGS_OP: &str = "applySettings";

/// The input of `applySettings`: the team's settings, and the definition they were worked out from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ApplySettings {
    pub settings: TeamSettings,
    /// The version of the org's definition the settings come from, as the node holds it (signed by the root key, or
    /// by a key the root delegated a unit to): the harness checks it under the root key it pins, as it does a
    /// message's, before it takes who may write to its agents from it.
    pub definition: HandedDefinition,
}

impl ApplySettings {
    /// The version of the definition the settings come from: the one the harness answers it applied.
    pub fn version(&self) -> u64 {
        self.definition.0.body.version
    }
}

/// What a team is, as its harness takes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct TeamSettings {
    /// The member who answers for the team: the harness's `owner`, whom a request without an addressee goes to.
    pub owner: Id,
    /// The harness's participants other than `owner`, by name, each once and in the order of their names.
    pub participants: Vec<SettingsParticipant>,
    /// The key custodies a device may have to write to the team's agents.
    pub talk_custody: Vec<Custody>,
    /// What the org intends for the team. Left out when it states nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub plan: Option<TeamPlan>,
}

/// One participant of the harness: its name there, and the member or agent of the org it is.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct SettingsParticipant {
    pub name: String,
    pub kind: ParticipantKind,
    /// The member's or the agent's id in the definition.
    pub id: Id,
}

/// Whether a participant is a member of the org, who decides, or one of its agents, which never does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ParticipantKind {
    Member,
    Agent,
}

/// The answer of `applySettings`: the version of the definition whose settings the harness now runs with. It is
/// always the version it was handed; an error answers why it could not apply them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SettingsApplied {
    #[ts(type = "number")]
    pub applied: u64,
}
