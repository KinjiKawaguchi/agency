//! A team's harness brought to the settings the org's definition gives it (agency#4218, `applySettings` in
//! agency-runtime/1). The node works out each team's settings from the definition it holds (`settings_of`) and hands
//! them to the team's runtime when they differ from the ones it last handed, and once after each start, since what it
//! keeps of the answers is in memory only. A version that changes nothing of a team's settings is not handed to it.
//!
//! The harness answers the version it applied, or why it could not; the node keeps that answer for each team
//! (`Answers`), for the app to show which version each harness runs (agency#4221). A failure is handed again later:
//! a refusal, which the same settings would get again, only after `AFTER_REFUSAL`, in case the harness was mended.
//!
//! The owner and the participant names are the ones `Node::hosted` gives: the definition's when it names them, the
//! node's own `teams[].owner` and `teams[].people` only for a team it does not describe yet (agency#4217). Only the
//! participants whose id the definition has, as a member or as an agent, are handed.
//!
//! A harness whose `describe` lists `agentSettings` is also handed its team's practices and each agent's job, brief and
//! what it runs on, from the same definition (agency#4633). Whether it lists it is read before the settings are worked
//! out, so a harness that starts listing it is handed them at the next pass, as for any other change of its settings.
//!
//! A harness whose `describe` lists `workingSettings` is also handed its team's working settings, the sections of the
//! definition's `units[].team.workingSettings` as they are (agency#5253), in the same way: a version that changes a
//! section changes the settings, so the harness is handed them with no one running a command.
use crate::config::HostedTeam;
use crate::node::Node;
use agency_proto::clock::{Duration, OffsetDateTime};
use agency_proto::conversation::HandedDefinition;
use agency_proto::org::{printable, OrgDefinition, SignedOrg};
use agency_proto::runtime::{is_reserved_name, RuntimeError};
use agency_proto::team_settings::{
    ApplySettings, ParticipantKind, SettingsParticipant, TeamSettings, AGENT_SETTINGS_FEATURE,
    APPLY_SETTINGS_OP, WORKING_SETTINGS_FEATURE,
};
use agency_proto::Id;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// How long after a failure that is not a refusal (the harness could not act, did not answer) the same settings are
/// handed again.
pub const AFTER_FAILURE: Duration = Duration::minutes(1);
/// How long after a refusal the same settings are handed again.
pub const AFTER_REFUSAL: Duration = Duration::minutes(30);
/// How long after a harness that does not list `applySettings` it is looked at again.
pub const AFTER_NOT_TAKEN: Duration = Duration::minutes(5);
/// The most characters of a harness's reason that the node keeps.
pub const MOST_REASON_CHARS: usize = 300;

/// What became of the settings the node last worked out for a team.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The harness answered that it runs with them.
    Applied,
    /// The harness, or the call of it, said why it does not: `is_refusal` when the harness refused them (400 or 404),
    /// which the same settings would get again.
    NotApplied { reason: String, is_refusal: bool },
    /// The harness does not list `applySettings`: its configuration is still changed by hand.
    NotTaken,
    /// The node could not work the settings out, and handed nothing (its own `talk` setting for the team is wrong).
    NotWorkedOut(String),
}

/// What the node keeps of a team's harness and its settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// The version of the definition the settings were worked out from.
    pub version: u64,
    /// When the harness answered, or the node gave up on the call.
    pub at: OffsetDateTime,
    pub outcome: Outcome,
    /// The settings handed (none when they could not be worked out): what tells whether a new version changes them.
    pub settings: Option<TeamSettings>,
}

impl Answer {
    /// Whether the settings `now_settings` are to be handed at `now`, after this answer for the team.
    pub fn is_due(&self, now_settings: Option<&TeamSettings>, now: OffsetDateTime) -> bool {
        if self.settings.as_ref() != now_settings {
            return true;
        }
        let wait = match &self.outcome {
            Outcome::Applied | Outcome::NotWorkedOut(_) => return false,
            Outcome::NotApplied { is_refusal, .. } if *is_refusal => AFTER_REFUSAL,
            Outcome::NotApplied { .. } => AFTER_FAILURE,
            Outcome::NotTaken => AFTER_NOT_TAKEN,
        };
        now >= self.at + wait
    }
}

/// The answers of every team's harness this node runs, by org and team, since the node started.
#[derive(Debug, Default)]
pub struct Answers(Mutex<HashMap<(Id, Id), Answer>>);

impl Answers {
    /// What the node keeps of the harness of `org`/`team`: none before it first handed it settings.
    pub fn of(&self, org: &Id, team: &Id) -> Option<Answer> {
        self.held().get(&(org.clone(), team.clone())).cloned()
    }

    fn keep(&self, org: &Id, team: &Id, answer: Answer) {
        self.held().insert((org.clone(), team.clone()), answer);
    }

    fn held(&self) -> std::sync::MutexGuard<'_, HashMap<(Id, Id), Answer>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// What the harness takes beyond the settings every harness that lists `applySettings` takes: a team's practices and
/// its agents' settings (`AGENT_SETTINGS_FEATURE`), and the team's working settings (`WORKING_SETTINGS_FEATURE`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Handed {
    pub agent_settings: bool,
    pub working_settings: bool,
}

impl Handed {
    /// Nothing beyond the settings every such harness takes.
    pub const NONE: Self = Self {
        agent_settings: false,
        working_settings: false,
    };
    /// A team's practices and its agents' settings.
    pub const AGENT_SETTINGS: Self = Self {
        agent_settings: true,
        working_settings: false,
    };
    /// The team's working settings.
    pub const WORKING_SETTINGS: Self = Self {
        agent_settings: false,
        working_settings: true,
    };
}

/// The settings of `hosted` as `definition` gives them, or why the node cannot work them out. The talk custody is the
/// one the node itself takes messages by (`HostedTeam::talk_custody`), so that node and harness hold one setting. The
/// team's practices and its agents' settings are in them only when `handed` says the agents' settings, and the team's
/// working settings only when it says those.
pub fn settings_of(
    hosted: &HostedTeam,
    definition: &OrgDefinition,
    handed: Handed,
) -> Result<TeamSettings, String> {
    let talk_custody = hosted.talk_custody(Some(definition))?;
    // `people` is ordered by name, so the participants are too, and equal settings are equal lists.
    let participants = hosted
        .people
        .iter()
        .filter_map(|(name, id)| participant(definition, name, id, handed.agent_settings))
        .collect();
    let practices = handed
        .agent_settings
        .then(|| definition.team_practices(&hosted.team).map(str::to_owned))
        .flatten();
    let working_settings = handed
        .working_settings
        .then(|| definition.team_working_settings(&hosted.team).cloned())
        .flatten()
        .unwrap_or_default();
    Ok(TeamSettings {
        owner: hosted.owner.clone(),
        participants,
        talk_custody,
        plan: definition.team(&hosted.team).and_then(|team| team.plan),
        practices,
        working_settings,
    })
}

/// The participant `name` is, when it is no reserved name and `id` is a member or an agent of the definition. An account
/// that only hosts teams is neither: it is no one on the org's chart, and a harness that took it for a member would let
/// it decide. An agent carries its entry's settings when `has_agent_settings`.
fn participant(
    definition: &OrgDefinition,
    name: &str,
    id: &Id,
    has_agent_settings: bool,
) -> Option<SettingsParticipant> {
    let reserved = Id::parse(name).is_ok_and(|as_id| is_reserved_name(&as_id));
    if reserved {
        return None;
    }
    // An id that is both is a member's, as for an agent key (`agent_keys::may_act_as`): a member decides, an agent never.
    let people = || definition.people.iter().filter(|person| &person.id == id);
    if people().any(|person| !person.is_node()) {
        return Some(SettingsParticipant::new(
            name,
            ParticipantKind::Member,
            id.clone(),
        ));
    }
    if people().next().is_some() {
        return None;
    }
    let agent = definition.agents().iter().find(|agent| &agent.id == id)?;
    let handed = SettingsParticipant::new(name, ParticipantKind::Agent, id.clone());
    Some(if has_agent_settings {
        handed.with_settings_of(agent)
    } else {
        handed
    })
}

/// One pass over the teams this node runs: each team whose settings are due is handed them, all at once, so a harness
/// that does not answer holds back no other team. Answers the lines to log: a harness that could not apply its
/// settings, said once for each answer.
pub async fn hand_due(node: &Node) -> Vec<String> {
    let teams: Vec<HostedTeam> = node.served_teams().teams;
    let passes = teams.iter().map(|hosted| hand_if_due(node, hosted));
    futures_util::future::join_all(passes)
        .await
        .into_iter()
        .flatten()
        .collect()
}

/// Hands `hosted` its settings when they are due, keeps the answer, and says a failure.
async fn hand_if_due(node: &Node, hosted: &HostedTeam) -> Option<String> {
    let definition = node.store().load_org_shared(&hosted.org).ok().flatten()?;
    let worked_out = settings_of(hosted, &definition.body, handed_of(node, hosted).await);
    let now = node.now();
    let kept = node.harness_settings().of(&hosted.org, &hosted.team);
    if kept.is_some_and(|kept| !kept.is_due(worked_out.as_ref().ok(), now)) {
        return None;
    }
    let version = definition.body.version;
    let (outcome, settings) = match worked_out {
        Ok(settings) => (
            hand(node, hosted, &settings, &definition).await,
            Some(settings),
        ),
        Err(reason) => (Outcome::NotWorkedOut(reason), None),
    };
    let line = failure_line(hosted, version, &outcome);
    let answer = Answer {
        version,
        at: node.now(),
        outcome,
        settings,
    };
    node.harness_settings()
        .keep(&hosted.org, &hosted.team, answer);
    line
}

/// What the team's harness takes beyond the settings every harness takes, as the node keeps its `describe`: a harness
/// that cannot be described is handed none of it, and its call fails on the same `describe` in `hand`.
async fn handed_of(node: &Node, hosted: &HostedTeam) -> Handed {
    match node.runtime().described(hosted).await {
        Ok(described) => Handed {
            agent_settings: described.has_feature(AGENT_SETTINGS_FEATURE),
            working_settings: described.has_feature(WORKING_SETTINGS_FEATURE),
        },
        Err(_) => Handed::NONE,
    }
}

/// One call of the team's `applySettings`, when its runtime lists it.
async fn hand(
    node: &Node,
    hosted: &HostedTeam,
    settings: &TeamSettings,
    definition: &Arc<SignedOrg>,
) -> Outcome {
    match node.runtime().described(hosted).await {
        Ok(described) if !described.supports(APPLY_SETTINGS_OP) => return Outcome::NotTaken,
        Ok(_) => {}
        Err(error) => return not_applied(&error),
    }
    let call = ApplySettings {
        settings: settings.clone(),
        definition: HandedDefinition(SignedOrg::clone(definition)),
    };
    let version = call.version();
    match node.runtime().apply_settings(hosted, call).await {
        Ok(answered) if answered.applied == version => Outcome::Applied,
        Ok(answered) => Outcome::NotApplied {
            reason: format!(
                "the harness answered that it applied version {} when it was handed version {version}",
                answered.applied
            ),
            is_refusal: false,
        },
        Err(error) => not_applied(&error),
    }
}

/// A runtime's error as the node keeps it: its message made printable and cut to `MOST_REASON_CHARS`.
fn not_applied(error: &RuntimeError) -> Outcome {
    Outcome::NotApplied {
        reason: printable(&error.message)
            .chars()
            .take(MOST_REASON_CHARS)
            .collect(),
        is_refusal: error.is_refusal(),
    }
}

/// The line to log for an outcome that is not the harness running with its settings: none for one that is, and for a
/// harness that does not take them (an older one is no fault).
fn failure_line(hosted: &HostedTeam, version: u64, outcome: &Outcome) -> Option<String> {
    let team = format!("{}/{}", hosted.org, hosted.team);
    match outcome {
        Outcome::Applied | Outcome::NotTaken => None,
        Outcome::NotApplied { reason, .. } => Some(format!(
            "the harness of {team} did not apply the settings of version {version}: {reason}"
        )),
        Outcome::NotWorkedOut(reason) => Some(format!(
            "the settings of {team} for version {version} are not handed to its harness: {reason}"
        )),
    }
}

#[cfg(test)]
mod tests;
