//! How agents and teams work, in words (agency#4633): a job, a brief, what an agent runs on, and a team's practices.
//! A brief and practices are words an agent is started with, so the prompt names each change of them, whatever else the
//! version does, and never quotes them: the owner reads them on the screens.
//!
//! A team's working settings (agency#5253) are named by section: which sections a version sets, changes or takes away,
//! never their values, which the node does not read.
use super::entries::quoted;
use super::says::Says;
use super::{change, changed, Change};
use agency_proto::agent_settings::RunsOn;
use agency_proto::history::{ChangeOutcome, ChangeStep, ChangeSubject};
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
        // Of an agent that is added, each of these is a first one.
        let old = before.agents().iter().find(|one| one.id == agent.id);
        let old_job = old.and_then(|one| one.job.as_ref());
        let old_brief = old.and_then(|one| one.brief.as_ref());
        let old_runs_on = old.and_then(|one| one.runs_on.as_ref());
        let id = &agent.id;
        let of = || {
            changed(ChangeSubject::Agent)
                .with_id(id)
                .with_name(&agent.label)
        };
        if old_job != agent.job.as_ref() {
            let words = agent.job.as_deref().map_or_else(
                || format!("clear the job of agent {id}"),
                |job| format!("make agent {id} {}", quoted(job)),
            );
            let says = agent.job.as_deref().map_or_else(
                || Says::step(ChangeStep::NoJob),
                |job| Says::Value(ChangeOutcome::job(job)),
            );
            changes.push(change(SETTINGS, of(), says, words));
        }
        if old_brief != agent.brief.as_ref() {
            let (verb, step) = match (old_brief, &agent.brief) {
                (_, None) => ("clear", ChangeStep::BriefCleared),
                (None, Some(_)) => ("set", ChangeStep::BriefGiven),
                (Some(_), Some(_)) => ("change", ChangeStep::BriefChanged),
            };
            let words = format!("{verb} the brief of agent {id}");
            changes.push(change(SETTINGS, of(), Says::step(step), words));
        }
        if old_runs_on != agent.runs_on.as_ref() {
            let words = agent.runs_on.as_ref().map_or_else(
                || format!("clear what agent {id} runs on"),
                |runs_on| format!("run agent {id} on {}", runs_on_words(runs_on)),
            );
            let says = agent
                .runs_on
                .clone()
                .map_or(Says::step(ChangeStep::NoRunsOn), |runs_on| {
                    Says::Value(ChangeOutcome::RunsOn(runs_on))
                });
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
            let (verb, step) = if old.is_none() {
                ("set", ChangeStep::PracticesGiven)
            } else if new.is_some() {
                ("change", ChangeStep::PracticesChanged)
            } else {
                ("clear", ChangeStep::PracticesCleared)
            };
            let words = format!("{verb} the practices of team {}", unit.id);
            changes.push(change(SETTINGS, of(), Says::step(step), words));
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
            let says = Says::Value(ChangeOutcome::WorkingSections(sections));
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
