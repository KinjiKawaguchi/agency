//! How agents and teams work, in words (agency#4633): a job, a brief, what an agent runs on, and a team's practices.
//! A brief and practices are words an agent is started with, so the prompt names each change of them, whatever else the
//! version does, and never quotes them: the owner reads them on the screens.
//!
//! A team's working settings (agency#5253) are named by section: which sections a version sets, changes or takes away,
//! never their values, which the node does not read.
use super::says::Says;
use super::{change, changed, Change};
use agency_proto::agent_settings::RunsOn;
use agency_proto::history::ChangeSubject;
use agency_proto::org::printable;
use agency_proto::working_settings::WorkingSettings;
use agency_proto::OrgDefinition;

/// The kind of a change to how an agent or a team works: never only counted.
pub(super) const SETTINGS: &str = "settings";

pub(super) fn settings_changes(
    before: &OrgDefinition,
    after: &OrgDefinition,
    changes: &mut Vec<Change>,
) {
    for agent in after.agents() {
        let Some(old) = before.agents().iter().find(|one| one.id == agent.id) else {
            continue;
        };
        let id = &agent.id;
        let of = || {
            changed(ChangeSubject::Agent)
                .with_id(id)
                .with_name(&agent.label)
        };
        if old.job != agent.job {
            let words = agent.job.as_deref().map_or_else(
                || format!("clear the job of agent {id}"),
                |job| format!("make agent {id} {}", printable(job)),
            );
            let says = Says::SentenceOnly("it says the job");
            changes.push(change(SETTINGS, of(), says, words));
        }
        if old.brief != agent.brief {
            let verb = if agent.brief.is_some() {
                "change"
            } else {
                "clear"
            };
            let words = format!("{verb} the brief of agent {id}");
            let says = Says::SentenceOnly("it says that the brief changed or was cleared");
            changes.push(change(SETTINGS, of(), says, words));
        }
        if old.runs_on != agent.runs_on {
            let words = agent.runs_on.as_ref().map_or_else(
                || format!("clear what agent {id} runs on"),
                |runs_on| format!("run agent {id} on {}", runs_on_words(runs_on)),
            );
            let says = Says::SentenceOnly("it says what the agent runs on");
            changes.push(change(SETTINGS, of(), says, words));
        }
    }
    for unit in after.units().filter(|unit| unit.team.is_some()) {
        let of = || {
            changed(ChangeSubject::Team)
                .with_id(&unit.id)
                .with_name(&unit.label)
        };
        let (old, new) = (
            before.team_practices(&unit.id),
            after.team_practices(&unit.id),
        );
        if old != new {
            let verb = if new.is_some() { "change" } else { "clear" };
            let words = format!("{verb} the practices of team {}", unit.id);
            let says = Says::SentenceOnly("it says that the practices changed or were cleared");
            changes.push(change(SETTINGS, of(), says, words));
        }
        let (old, new) = (
            before.team_working_settings(&unit.id),
            after.team_working_settings(&unit.id),
        );
        let sections = changed_sections(old, new);
        if !sections.is_empty() {
            let words = format!(
                "change the working settings of team {}: {}",
                unit.id,
                sections.join(", ")
            );
            let says = Says::SentenceOnly("it names the sections that changed");
            changes.push(change(SETTINGS, of(), says, words));
        }
    }
}

/// The names of the sections that one of `old` and `new` has and the other has not, or that differ, in their order. A
/// section's name is a short token (`working_settings`), so it is said as it is.
fn changed_sections(old: Option<&WorkingSettings>, new: Option<&WorkingSettings>) -> Vec<String> {
    let section = |settings: Option<&WorkingSettings>, name: &String| {
        settings.and_then(|settings| settings.get(name)).cloned()
    };
    let names: std::collections::BTreeSet<&String> = old
        .into_iter()
        .chain(new)
        .flat_map(|settings| settings.keys())
        .collect();
    names
        .into_iter()
        .filter(|name| section(old, name) != section(new, name))
        .cloned()
        .collect()
}

/// `claude-code`, `claude-code claude-opus-5-5`, `claude-code claude-opus-5-5 (high)`.
fn runs_on_words(runs_on: &RunsOn) -> String {
    let mut words = runs_on.product.clone();
    if let Some(model) = &runs_on.model {
        words.push(' ');
        words.push_str(model);
    }
    if let Some(effort) = &runs_on.effort {
        words.push_str(&format!(" ({effort})"));
    }
    words
}

#[cfg(test)]
mod tests;
