//! A setting's value against its spec, which the node checks before it keeps or sends one (400 over the API, a refusal
//! to start for an entry of `config.json`).
use super::{SettingKind, SettingSpec, SettingValue};
use crate::org::printable;

/// The most characters of a `text`, the most lines of a `lines`, the largest `integer`, and the longest `url`.
pub const MAX_TEXT: usize = 200;
pub const MAX_LINES: usize = 50;
pub const MAX_INTEGER: i64 = 999_999_999;
pub const MAX_URL: usize = 2_048;
/// The most `choices` of a `choice` setting, and the most characters of each.
pub const MAX_CHOICES: usize = 20;

/// Whether `value` is one that `spec` takes, and what is wrong when it is not. The words name the spec's kind, never
/// the value.
pub fn check_setting(spec: &SettingSpec, value: &SettingValue) -> Result<(), String> {
    let name = &spec.name;
    let fits = match (spec.kind, value) {
        (SettingKind::Text, SettingValue::Text(text)) => is_text(text),
        (SettingKind::Integer, SettingValue::Integer(number)) => {
            number.unsigned_abs() <= MAX_INTEGER.unsigned_abs()
        }
        (SettingKind::Lines, SettingValue::Lines(lines)) => {
            lines.len() <= MAX_LINES && lines.iter().all(|line| is_text(line))
        }
        (SettingKind::Url, SettingValue::Text(url)) => is_url(url),
        (SettingKind::Choice, SettingValue::Text(choice)) => {
            spec.choices.iter().flatten().any(|one| one == choice)
        }
        _ => false,
    };
    if fits {
        Ok(())
    } else {
        Err(format!(
            "the setting {name} takes a {} it can read",
            word(spec.kind)
        ))
    }
}

fn word(kind: SettingKind) -> &'static str {
    match kind {
        SettingKind::Text => "text of one line of at most 200 characters",
        SettingKind::Integer => "whole number of at most 9 digits",
        SettingKind::Lines => "list of at most 50 such texts",
        SettingKind::Url => "https address with a host and no user, at most 2,048 characters,",
        SettingKind::Choice => "value of its choices",
    }
}

/// One line of at most 200 characters, with no character that hides or reorders how it reads.
fn is_text(text: &str) -> bool {
    text.chars().count() <= MAX_TEXT && printable(text) == text
}

/// `https://`, then a host with no user information, then nothing or a path, a query or a port; at most 2,048
/// characters, all printable, with no white space.
fn is_url(url: &str) -> bool {
    if url.chars().count() > MAX_URL || printable(url) != url || url.contains(char::is_whitespace) {
        return false;
    }
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.split(':').next().unwrap_or_default();
    !authority.contains('@') && !host.is_empty()
}

impl SettingSpec {
    /// A `choice` lists 1 to 20 choices, each a text; no other kind lists any.
    pub(super) fn check_choices(&self) -> Result<(), String> {
        match (self.kind, &self.choices) {
            (SettingKind::Choice, Some(choices))
                if !choices.is_empty()
                    && choices.len() <= MAX_CHOICES
                    && choices
                        .iter()
                        .all(|choice| !choice.is_empty() && is_text(choice)) =>
            {
                Ok(())
            }
            (SettingKind::Choice, _) => Err(format!(
                "the choice {} lists no choices it can read",
                self.name
            )),
            (_, Some(_)) => Err(format!(
                "the setting {} lists choices but is not a choice",
                self.name
            )),
            (_, None) => Ok(()),
        }
    }
}
