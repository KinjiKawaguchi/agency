//! A team's working settings, as the org's definition says them (agency#5253, capability `teamWorkingSettings`):
//! `units[].team.workingSettings`, named sections, each a JSON value, that the team's runtime reads (story points,
//! staffing, alerts, how work is handed out, thresholds). They are signed with the rest of the definition, so the root
//! key, or a key the root delegated a unit to for the teams in its reach, changes them, and no machine's file does.
//!
//! The node does not read inside a section: what a section means, and whether it is well formed, is the runtime's to
//! say when it is handed them (`applySettings`). The node checks only what keeps every node and every reader in
//! agreement about the bytes: how many sections and how they are named, how many bytes and how deep they are, and that
//! each value is one canonical JSON writes the same in every language (whole numbers within plus or minus 2^53 - 1, and
//! no null, which canonical JSON leaves out of an object).
use crate::org::OrgDefinition;
use serde_json::Value;
use std::collections::BTreeMap;

/// A team's working settings: each section's name and its value.
pub type WorkingSettings = BTreeMap<String, Value>;

/// The most sections a team's working settings have.
pub const MAX_SECTIONS: usize = 32;
/// The most bytes of a section's name.
pub const MAX_SECTION_NAME_BYTES: usize = 40;
/// The most bytes of a team's working settings, written as canonical JSON.
pub const MAX_WORKING_SETTINGS_BYTES: usize = 16 * 1024;
/// How deep a section's value nests: a value that is no array and no object is at depth 1.
pub const MAX_DEPTH: usize = 8;
/// The largest whole number a value holds, and its negative the smallest: what every reader holds exactly.
pub const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;

/// Whether `settings` are working settings a team may have.
pub fn check_working_settings(settings: &WorkingSettings) -> Result<(), String> {
    if settings.len() > MAX_SECTIONS {
        return Err(format!(
            "a team's working settings have at most {MAX_SECTIONS} sections"
        ));
    }
    for (name, value) in settings {
        check_section_name(name)?;
        check_value(value, 1).map_err(|why| format!("section {name}: {why}"))?;
    }
    let bytes = crate::canonical::canonical_of(settings)
        .map_err(|_| "a team's working settings are not JSON".to_owned())?
        .len();
    if bytes > MAX_WORKING_SETTINGS_BYTES {
        return Err(format!(
            "a team's working settings are at most {MAX_WORKING_SETTINGS_BYTES} bytes"
        ));
    }
    Ok(())
}

/// A section's name: a lowercase ASCII letter first, then ASCII letters, digits, `-` and `_`, at most
/// `MAX_SECTION_NAME_BYTES` in all (`storyPoints`, `ticket-sessions`).
fn check_section_name(name: &str) -> Result<(), String> {
    let bytes = name.as_bytes();
    let is_name_byte = |b: &u8| b.is_ascii_alphanumeric() || *b == b'-' || *b == b'_';
    let is_ok = bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes.len() <= MAX_SECTION_NAME_BYTES
        && bytes.iter().all(is_name_byte);
    if is_ok {
        Ok(())
    } else {
        Err(format!(
            "a section's name is 1 to {MAX_SECTION_NAME_BYTES} ASCII letters, digits, '-' and '_', a lowercase letter first"
        ))
    }
}

/// A value at `depth`: no deeper than `MAX_DEPTH`, no null, and every number a whole one within `MAX_SAFE_INTEGER`.
fn check_value(value: &Value, depth: usize) -> Result<(), String> {
    if depth > MAX_DEPTH {
        return Err(format!("a value nests at most {MAX_DEPTH} deep"));
    }
    match value {
        Value::Null => Err("a value holds no null".into()),
        Value::Number(number) => {
            let is_safe = number
                .as_i64()
                .is_some_and(|whole| (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&whole));
            if is_safe {
                Ok(())
            } else {
                Err(format!(
                    "a number is a whole one from -{MAX_SAFE_INTEGER} to {MAX_SAFE_INTEGER}"
                ))
            }
        }
        Value::Array(items) => items
            .iter()
            .try_for_each(|item| check_value(item, depth + 1)),
        Value::Object(members) => members
            .values()
            .try_for_each(|member| check_value(member, depth + 1)),
        Value::Bool(_) | Value::String(_) => Ok(()),
    }
}

impl OrgDefinition {
    /// The working settings of the team `team`: none when the unit is no team or its team says none.
    pub fn team_working_settings(&self, team: &crate::Id) -> Option<&WorkingSettings> {
        self.units
            .iter()
            .find(|unit| &unit.id == team)?
            .team
            .as_ref()
            .map(|team| &team.working_settings)
            .filter(|settings| !settings.is_empty())
    }
}

#[cfg(test)]
mod tests;
