//! How an agent works and how a team works, as the org's definition says it (agency#4633, capability
//! `agentSettings`): an agent's job, its brief, the product, model and effort it runs on (`agents[].job`,
//! `agents[].brief`, `agents[].runsOn`), and the practices of a team (`units[].team.practices`). They are signed with
//! the rest of the definition, so the same agent is described the same way on every node, and a key the root delegated
//! a unit to changes them only for what is in its reach, as it does any other part of an agent or a unit.
//!
//! A brief and a team's practices go into an agent's prompt, so each holds only text a person reads as it is: no
//! character that hides or reorders a line (`text::printable_text` leaves it as it is), and at most a fixed number of
//! bytes. Every version is checked with these rules, old or new, so that nodes agree on which versions are valid.
use crate::org::{printable_text, OrgDefinition};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The most bytes of an agent's brief.
pub const MAX_BRIEF_BYTES: usize = 16 * 1024;
/// The most bytes of a team's practices.
pub const MAX_PRACTICES_BYTES: usize = 32 * 1024;
/// The most bytes of a product's name.
pub const MAX_PRODUCT_BYTES: usize = 40;
/// The most bytes of a model's name.
pub const MAX_MODEL_BYTES: usize = 80;
/// The most bytes of an effort's name.
pub const MAX_EFFORT_BYTES: usize = 20;

/// What runs an agent: the product, and the model and effort as that product names them.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct RunsOn {
    /// The product that runs the agent, for example `claude-code` or `codex`: a lowercase ASCII letter first, then
    /// lowercase letters, digits and `-`.
    pub product: String,
    /// The model, as the product names it. Left out for the product's own default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// How hard the model thinks, as the product names it (`low`, `high`, ...). Left out for the product's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
}

impl RunsOn {
    /// The product with its own default model and effort.
    pub fn new(product: impl Into<String>) -> Self {
        Self {
            product: product.into(),
            model: None,
            effort: None,
        }
    }

    pub fn with_model(self, model: Option<String>) -> Self {
        Self { model, ..self }
    }

    pub fn with_effort(self, effort: Option<String>) -> Self {
        Self { effort, ..self }
    }
}

/// Whether `job` is one an agent may have: what a label may be (1 to 80 characters, no control character), with no
/// character that hides or reorders a line.
pub fn check_job(job: &str) -> Result<(), String> {
    if crate::org::label_ok_to_write(job) {
        Ok(())
    } else {
        Err("a job is 1 to 80 characters, with no control or hidden character".into())
    }
}

/// Whether `brief` is one an agent may be started with.
pub fn check_brief(brief: &str) -> Result<(), String> {
    check_text("a brief", brief, MAX_BRIEF_BYTES)
}

/// Whether `practices` is what a team may work by.
pub fn check_practices(practices: &str) -> Result<(), String> {
    check_text("a team's practices", practices, MAX_PRACTICES_BYTES)
}

/// A text that reaches an agent's prompt: not blank, at most `max` bytes, and each character one a person sees as it
/// is (a tab and a line break are the text's own).
fn check_text(what: &str, text: &str, max: usize) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err(format!("{what} is blank"));
    }
    if text.len() > max {
        return Err(format!("{what} is at most {max} bytes"));
    }
    if printable_text(text) != text {
        return Err(format!(
            "{what} holds a control character or one that hides or reorders a line"
        ));
    }
    Ok(())
}

/// Whether `runs_on` names a product, a model and an effort in the forms they are written in.
pub fn check_runs_on(runs_on: &RunsOn) -> Result<(), String> {
    let is_product_char = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-';
    if !is_token(&runs_on.product, MAX_PRODUCT_BYTES, is_product_char)
        || !runs_on.product.as_bytes()[0].is_ascii_lowercase()
    {
        return Err(format!(
            "a product is 1 to {MAX_PRODUCT_BYTES} lowercase letters, digits and '-', a letter first"
        ));
    }
    let is_model_char = |c: u8| c.is_ascii_alphanumeric() || b"._:-".contains(&c);
    let model_ok = runs_on.model.as_deref().is_none_or(|model| {
        is_token(model, MAX_MODEL_BYTES, is_model_char)
            && model.as_bytes()[0].is_ascii_alphanumeric()
    });
    if !model_ok {
        return Err(format!(
            "a model is 1 to {MAX_MODEL_BYTES} ASCII letters, digits, '.', '_', ':' and '-', a letter or digit first"
        ));
    }
    let effort_ok = runs_on
        .effort
        .as_deref()
        .is_none_or(|effort| is_token(effort, MAX_EFFORT_BYTES, |c| c.is_ascii_lowercase()));
    if !effort_ok {
        return Err(format!(
            "an effort is 1 to {MAX_EFFORT_BYTES} lowercase letters"
        ));
    }
    Ok(())
}

fn is_token(raw: &str, max: usize, allowed: impl Fn(u8) -> bool) -> bool {
    (1..=max).contains(&raw.len()) && raw.bytes().all(allowed)
}

impl OrgDefinition {
    /// The practices of team `team` as the definition says them: `None` when it says none (a team with no
    /// `practices`, a definition written with departments and teams, which has no place for them, or a team the org
    /// does not have).
    pub fn team_practices(&self, team: &crate::Id) -> Option<&str> {
        self.units
            .iter()
            .find(|unit| &unit.id == team)?
            .team
            .as_ref()?
            .practices
            .as_deref()
    }
}

/// The settings of one agent in a definition: each that it has is in its form.
pub(crate) fn check_agent(agent: &crate::org_units::Agent) -> Result<(), String> {
    let id = &agent.id;
    let named = |why: String| format!("agent {id}: {why}");
    if let Some(job) = &agent.job {
        check_job(job).map_err(named)?;
    }
    if let Some(brief) = &agent.brief {
        check_brief(brief).map_err(named)?;
    }
    if let Some(runs_on) = &agent.runs_on {
        check_runs_on(runs_on).map_err(named)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
