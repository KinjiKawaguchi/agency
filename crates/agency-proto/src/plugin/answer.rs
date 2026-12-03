//! Reading what a plugin's command answered: a `read` as the explanation's parts without `mock`, and a `describe`.
//! Any breach makes the whole answer bad: the node shows the reason `badAnswer`, never the plugin's words.
use super::settings::check_setting;
use super::{Description, Measure, ReadAnswer, MAX_LABEL, MAX_MEASURES, MAX_RULES, MAX_SETTINGS};
use super::{MAX_VERSION, PROTOCOL};
use crate::explanation::{limits, Part, PART_TYPES};
use crate::org::printable;
use serde_json::Value;
use std::collections::HashSet;

/// The most bytes of an answer the node reads.
pub const MAX_ANSWER_BYTES: usize = 256 * 1024;

/// Why an answer was not taken. Each is the reason `badAnswer` to a reader; the node logs `KeyInAnswer` naming the
/// plugin. No variant holds a text of the answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BadAnswer {
    TooLarge,
    NotJson,
    /// What does not parse, in the node's words.
    Malformed(String),
    Mock,
    /// Which limit was passed, in the node's words.
    OverLimit(String),
    /// A text, as read, held the value of a key the node gave the command.
    KeyInAnswer,
}

/// A `read` answer, with `keys` the values of the keys the node gave the command. The tripwire looks at every text
/// and every member name as read (JSON escapes undone) before anything else; then every text is made printable, the
/// parts of types this release does not know are left out, and the limits are checked.
pub fn read_answer(bytes: &[u8], keys: &[&str]) -> Result<ReadAnswer, BadAnswer> {
    let value = parse(bytes)?;
    if holds_a_key(&value, keys) {
        return Err(BadAnswer::KeyInAnswer);
    }
    let value = made_printable(value);
    let parts = known_parts(value.get("parts"))?;
    let measures: Vec<Measure> = match value.get("measures") {
        Some(measures) => serde_json::from_value(measures.clone())
            .map_err(|error| BadAnswer::Malformed(format!("the measures: {error}")))?,
        None => return Err(BadAnswer::Malformed("no measures".into())),
    };
    check_parts(&parts)?;
    check_measures(&measures)?;
    Ok(ReadAnswer { parts, measures })
}

fn parse(bytes: &[u8]) -> Result<Value, BadAnswer> {
    if bytes.len() > MAX_ANSWER_BYTES {
        return Err(BadAnswer::TooLarge);
    }
    let value: Value = serde_json::from_slice(bytes).map_err(|_| BadAnswer::NotJson)?;
    if !value.is_object() {
        return Err(BadAnswer::Malformed("the answer is not an object".into()));
    }
    Ok(value)
}

/// Whether any text or member name in `value` holds one of `keys` as it is.
fn holds_a_key(value: &Value, keys: &[&str]) -> bool {
    let holds = |text: &str| keys.iter().any(|key| text.contains(key));
    match value {
        Value::String(text) => holds(text),
        Value::Array(items) => items.iter().any(|item| holds_a_key(item, keys)),
        Value::Object(members) => members
            .iter()
            .any(|(name, member)| holds(name) || holds_a_key(member, keys)),
        _ => false,
    }
}

/// `value` with every text made printable, as a label from a runtime is.
fn made_printable(value: Value) -> Value {
    match value {
        Value::String(text) => Value::String(printable(&text)),
        Value::Array(items) => Value::Array(items.into_iter().map(made_printable).collect()),
        Value::Object(members) => Value::Object(
            members
                .into_iter()
                .map(|(name, member)| (name, made_printable(member)))
                .collect(),
        ),
        other => other,
    }
}

/// The parts of the types the node knows, but `mock`: a `mock` or a known part that does not parse makes the answer
/// bad, a part of another type is left out.
fn known_parts(parts: Option<&Value>) -> Result<Vec<Part>, BadAnswer> {
    let Some(parts) = parts else {
        return Err(BadAnswer::Malformed("no parts".into()));
    };
    let Some(parts) = parts.as_array() else {
        return Err(BadAnswer::Malformed("the parts are not a list".into()));
    };
    let mut known = Vec::new();
    for part in parts {
        let kind = part
            .get("type")
            .and_then(Value::as_str)
            .ok_or_else(|| BadAnswer::Malformed("a part has no type".into()))?;
        if kind == "mock" {
            return Err(BadAnswer::Mock);
        }
        if PART_TYPES.contains(&kind) {
            let read = serde_json::from_value(part.clone())
                .map_err(|error| BadAnswer::Malformed(format!("a {kind} part: {error}")))?;
            known.push(read);
        }
    }
    Ok(known)
}

fn check_parts(parts: &[Part]) -> Result<(), BadAnswer> {
    if parts.len() > limits::PARTS {
        return Err(BadAnswer::OverLimit(format!(
            "more than {} parts",
            limits::PARTS
        )));
    }
    parts
        .iter()
        .try_for_each(Part::check_limits)
        .map_err(BadAnswer::OverLimit)?;
    let whole = crate::canonical::canonical_of(&parts.to_vec())
        .map_err(|error| BadAnswer::Malformed(format!("the parts do not encode: {error}")))?;
    if whole.chars().count() > limits::WHOLE {
        return Err(BadAnswer::OverLimit(format!(
            "the parts are longer than {} characters",
            limits::WHOLE
        )));
    }
    Ok(())
}

fn check_measures(measures: &[Measure]) -> Result<(), BadAnswer> {
    if measures.len() > MAX_MEASURES {
        return Err(BadAnswer::OverLimit(format!(
            "more than {MAX_MEASURES} measures"
        )));
    }
    let mut seen = HashSet::new();
    if !measures.iter().all(|measure| seen.insert(&measure.id)) {
        return Err(BadAnswer::Malformed("a measure is given twice".into()));
    }
    Ok(())
}

/// A `describe` answer, its texts made printable and its limits checked. Whether it speaks `agency-plugin/1` is
/// `speaks_protocol`: a node lists a plugin that does not, and does not run it.
pub fn read_describe(bytes: &[u8]) -> Result<Description, BadAnswer> {
    let value = made_printable(parse(bytes)?);
    let description: Description = serde_json::from_value(value)
        .map_err(|error| BadAnswer::Malformed(format!("the description: {error}")))?;
    description.check().map_err(BadAnswer::OverLimit)?;
    Ok(description)
}

impl Description {
    /// Whether the command lists the exchange this node speaks.
    pub fn speaks_protocol(&self) -> bool {
        self.plugins.iter().any(|plugin| plugin == PROTOCOL)
    }

    fn check(&self) -> Result<(), String> {
        if let Some(version) = &self.version {
            if version.chars().count() > MAX_VERSION {
                return Err(format!("a version is longer than {MAX_VERSION} characters"));
            }
        }
        if self.settings.len() > MAX_SETTINGS || self.rules.len() > MAX_RULES {
            return Err(format!(
                "more than {MAX_SETTINGS} settings or {MAX_RULES} rules"
            ));
        }
        let mut names = HashSet::new();
        for setting in &self.settings {
            label(&setting.label)?;
            if !names.insert(&setting.name) {
                return Err("a setting is named twice".into());
            }
            setting.check_choices()?;
            if let Some(default) = &setting.default {
                check_setting(setting, default)?;
            }
        }
        let mut ids = HashSet::new();
        for rule in &self.rules {
            label(&rule.label)?;
            if !ids.insert(&rule.id) {
                return Err("a rule is named twice".into());
            }
        }
        Ok(())
    }
}

/// A setting's or a rule's label: 1 to 80 characters.
fn label(text: &str) -> Result<(), String> {
    match text.chars().count() {
        0 => Err("a label is empty".into()),
        count if count > MAX_LABEL => Err(format!("a label is longer than {MAX_LABEL} characters")),
        _ => Ok(()),
    }
}
