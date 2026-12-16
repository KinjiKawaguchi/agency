//! How agents and teams work, in words (agency#4633): a job, a brief, what an agent runs on, and a team's practices.
//! A brief and practices are words an agent is started with, so the prompt names each change of them, whatever else the
//! version does, and never quotes them: the owner reads them on the screens.
use super::{change, Change};
use agency_proto::agent_settings::RunsOn;
use agency_proto::org::printable;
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
        if old.job != agent.job {
            let words = agent.job.as_deref().map_or_else(
                || format!("clear the job of agent {id}"),
                |job| format!("make agent {id} {}", printable(job)),
            );
            changes.push(change(SETTINGS, words));
        }
        if old.brief != agent.brief {
            let verb = if agent.brief.is_some() {
                "change"
            } else {
                "clear"
            };
            changes.push(change(SETTINGS, format!("{verb} the brief of agent {id}")));
        }
        if old.runs_on != agent.runs_on {
            let words = agent.runs_on.as_ref().map_or_else(
                || format!("clear what agent {id} runs on"),
                |runs_on| format!("run agent {id} on {}", runs_on_words(runs_on)),
            );
            changes.push(change(SETTINGS, words));
        }
    }
    for unit in after.units().filter(|unit| unit.team.is_some()) {
        let (old, new) = (
            before.team_practices(&unit.id),
            after.team_practices(&unit.id),
        );
        if old != new {
            let verb = if new.is_some() { "change" } else { "clear" };
            let words = format!("{verb} the practices of team {}", unit.id);
            changes.push(change(SETTINGS, words));
        }
    }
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
