//! The settings a team's harness takes from the org's definition (`applySettings` in agency-runtime/1, agency#4218):
//! who answers for the team, which participant of the harness is which member or agent, who may write to its agents,
//! and the team's plan. The node works them out from the definition it holds and hands them over, with that
//! definition, when a version changes them and when it starts; the harness brings its own configuration to them and
//! answers with the version it applied, so that nobody edits the harness's files for a change the org signed.
//!
//! A harness that lists the feature `agentSettings` is also handed how its team and its agents work (agency#4633): the
//! team's practices and each agent's job, brief and what it runs on, so that the files on its machine are no longer
//! where they are written. A harness that does not list it is handed the settings without them, as before.
//!
//! A harness that lists the feature `workingSettings` is also handed its team's working settings (agency#5253): the
//! sections of `units[].team.workingSettings` as the definition says them, which the harness checks section by section,
//! and the node does not read inside. A harness that does not list it is handed none.
use crate::agent_settings::RunsOn;
use crate::conversation::HandedDefinition;
use crate::ids::Id;
use crate::org::{Custody, TeamPlan};
use crate::org_units::Agent;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The optional runtime operation that takes `ApplySettings`, listed in `Describe::ops`.
pub const APPLY_SETTINGS_OP: &str = "applySettings";

/// The feature, in `Describe::features`, of a harness that takes a team's practices and its agents' settings in
/// `applySettings`. Only such a harness is handed them: one that does not list it refuses a field it does not know.
pub const AGENT_SETTINGS_FEATURE: &str = "agentSettings";

/// The feature, in `Describe::features`, of a harness that takes its team's working settings in `applySettings`. Only
/// such a harness is handed them: one that does not list it refuses a field it does not know.
pub const WORKING_SETTINGS_FEATURE: &str = "workingSettings";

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
    /// The working rules every agent of the team follows (`units[].team.practices`). Left out when the definition says
    /// none, and always for a harness that does not list `AGENT_SETTINGS_FEATURE`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub practices: Option<String>,
    /// The team's working settings (`units[].team.workingSettings`), each section as the definition says it, which the
    /// harness checks and the node does not read inside. Left out when the definition says none, and always for a
    /// harness that does not list `WORKING_SETTINGS_FEATURE`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    #[ts(optional, type = "Record<string, unknown>")]
    pub working_settings: crate::working_settings::WorkingSettings,
}

/// One participant of the harness: its name there, and the member or agent of the org it is.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct SettingsParticipant {
    pub name: String,
    pub kind: ParticipantKind,
    /// The member's or the agent's id in the definition.
    pub id: Id,
    /// For an agent, what it is there for (`agents[].job`). Left out when the definition says nothing, for a member, and
    /// always for a harness that does not list `AGENT_SETTINGS_FEATURE`; so are `brief` and `runs_on`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<String>,
    /// For an agent, the words it is started with (`agents[].brief`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brief: Option<String>,
    /// For an agent, the product, model and effort that run it (`agents[].runsOn`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runs_on: Option<RunsOn>,
}

impl SettingsParticipant {
    /// The participant `name`, the member or agent `id`, with no settings of an agent.
    pub fn new(name: impl Into<String>, kind: ParticipantKind, id: Id) -> Self {
        Self {
            name: name.into(),
            kind,
            id,
            job: None,
            brief: None,
            runs_on: None,
        }
    }

    /// The same participant with the job, brief and what runs it that `agent`'s entry in the definition gives.
    pub fn with_settings_of(self, agent: &Agent) -> Self {
        Self {
            job: agent.job.clone(),
            brief: agent.brief.clone(),
            runs_on: agent.runs_on.clone(),
            ..self
        }
    }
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
