//! Reading what a plugin's command answered: a `read` as the explanation's parts without `mock`, and a `describe`.
//! Any breach makes the whole answer bad: the node shows the reason `badAnswer`, never the plugin's words.
use super::numbers::{check_outputs, is_one_a_day};
use super::settings::check_setting;
use super::{
    Description, Measure, MeasureItem, PluginNumber, ReadAnswer, Translations, MAX_ITEM_NAME,
    MAX_LABEL, MAX_MEASURES, MAX_MEASURE_ITEMS, MAX_NUMBERS, MAX_RULES, MAX_SETTINGS,
};
use super::{MAX_OUTPUTS, MAX_VERSION, PROTOCOL};
use crate::explanation::{limits, Part, PART_TYPES};
use crate::ids::Id;
use crate::org::{printable, printable_text};
use serde::Serialize;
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

/// A key shorter than this is never given to a command, so the tripwire never looks for one: an empty key would be
/// in every text.
pub const MIN_KEY_CHARS: usize = 8;

/// A `read` answer, with `keys` the values of the keys the node gave the command. The tripwire looks at every text
/// and every member name as read (JSON escapes undone) before anything else; then every text is made printable, the
/// parts of types this release does not know are left out, and the limits are checked; then the tripwire looks again
/// at what would be kept, since a text made printable is not the text that was read. The words of a bad answer are
/// the node's own and hold no text of the answer.
pub fn read_answer(bytes: &[u8], keys: &[&str]) -> Result<ReadAnswer, BadAnswer> {
    let value = tripped(parse(bytes)?, keys)?;
    let parts = rendering(value.get("parts"))?;
    let translations = translations_of(&value)?;
    let measures: Vec<Measure> = match value.get("measures") {
        Some(measures) => serde_json::from_value(measures.clone()).map_err(|_| {
            BadAnswer::Malformed(
                "the measures are not a list of an id, a value in its one form and items of a name and such a value".into(),
            )
        })?,
        None => return Err(BadAnswer::Malformed("no measures".into())),
    };
    let measures = measures
        .into_iter()
        .map(with_printable_names)
        .collect::<Vec<_>>();
    check_measures(&measures)?;
    let numbers = numbers_of(&value)?;
    let unread = outputs_of(&value, "unread")?;
    let nothing_to_count = outputs_of(&value, "nothingToCount")?;
    let counted_elsewhere = outputs_of(&value, "countedElsewhere")?;
    let no_team_or_repository = outputs_of(&value, "noTeamOrRepository")?;
    let shared_repository = outputs_of(&value, "sharedRepository")?;
    kept(
        ReadAnswer {
            parts,
            translations,
            measures,
            numbers,
            unread,
            nothing_to_count,
            counted_elsewhere,
            no_team_or_repository,
            shared_repository,
        },
        keys,
    )
}

/// The `numbers` of an answer, none when it has no such member.
fn numbers_of(value: &Value) -> Result<Vec<PluginNumber>, BadAnswer> {
    let Some(numbers) = value.get("numbers") else {
        return Ok(vec![]);
    };
    let numbers: Vec<PluginNumber> = serde_json::from_value(numbers.clone()).map_err(|_| {
        BadAnswer::Malformed(
            "the numbers are not a list of an output, a date and a value in its one form".into(),
        )
    })?;
    if numbers.len() > MAX_NUMBERS {
        return Err(BadAnswer::OverLimit(format!(
            "more than {MAX_NUMBERS} numbers"
        )));
    }
    if !is_one_a_day(&numbers) {
        return Err(BadAnswer::Malformed(
            "an output has two numbers for one day".into(),
        ));
    }
    Ok(numbers)
}

/// The list of outputs under `name`, none when the answer has no such member.
fn outputs_of(value: &Value, name: &str) -> Result<Vec<Id>, BadAnswer> {
    let Some(listed) = value.get(name) else {
        return Ok(vec![]);
    };
    let listed: Vec<Id> = serde_json::from_value(listed.clone())
        .map_err(|_| BadAnswer::Malformed(format!("{name} is not a list of ids of outputs")))?;
    if listed.len() > MAX_OUTPUTS {
        return Err(BadAnswer::OverLimit(format!(
            "more than {MAX_OUTPUTS} outputs in {name}"
        )));
    }
    Ok(listed)
}

/// A `read` answer of a command: as `read_answer` reads one, but with no `translations`, which only a plugin built
/// into the node gives, so that a command's parts stay as the command wrote them for every reader.
pub fn read_command_answer(bytes: &[u8], keys: &[&str]) -> Result<ReadAnswer, BadAnswer> {
    let answer = read_answer(bytes, keys)?;
    if answer.translations.is_some() {
        return Err(BadAnswer::Malformed(
            "only a plugin built into the node gives translations".into(),
        ));
    }
    Ok(answer)
}

/// One rendering of the parts, read and checked on its own: made printable, the parts it knows, its limits.
fn rendering(parts: Option<&Value>) -> Result<Vec<Part>, BadAnswer> {
    let parts = known_parts(parts.cloned().map(printable_parts))?;
    check_parts(&parts)?;
    Ok(parts)
}

/// The `translations` of an answer, each rendering checked on its own: the only language is `ja`, and a member of
/// another name is a bad answer.
fn translations_of(value: &Value) -> Result<Option<Translations>, BadAnswer> {
    let Some(translations) = value.get("translations") else {
        return Ok(None);
    };
    let Some(members) = translations.as_object() else {
        return Err(BadAnswer::Malformed(
            "the translations are not an object".into(),
        ));
    };
    if members.keys().any(|language| language != "ja") {
        return Err(BadAnswer::Malformed(
            "the translations hold a language this version does not have".into(),
        ));
    }
    Ok(Some(Translations {
        ja: rendering(members.get("ja"))?,
    }))
}

/// `answer`, or `KeyInAnswer` when what would be kept of it holds one of `keys`.
fn kept<T: Serialize>(answer: T, keys: &[&str]) -> Result<T, BadAnswer> {
    let value = serde_json::to_value(&answer)
        .map_err(|_| BadAnswer::Malformed("the answer cannot be written back".into()))?;
    tripped(value, keys)?;
    Ok(answer)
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

/// `value`, or `KeyInAnswer` when any text, member name or number in it holds one of `keys` as it is.
fn tripped(value: Value, keys: &[&str]) -> Result<Value, BadAnswer> {
    let given: Vec<&str> = keys
        .iter()
        .copied()
        .filter(|key| key.chars().count() >= MIN_KEY_CHARS)
        .collect();
    if holds_a_key(&value, &given) {
        return Err(BadAnswer::KeyInAnswer);
    }
    Ok(value)
}

/// Whether any text, member name or number (as its decimal text) in `value` holds one of `keys` as it is.
fn holds_a_key(value: &Value, keys: &[&str]) -> bool {
    let holds = |text: &str| keys.iter().any(|key| text.contains(key));
    match value {
        Value::String(text) => holds(text),
        Value::Number(number) => holds(&number.to_string()),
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

/// The parts with their texts made printable: the text of a `text` or a `caution` part is a paragraph, as an
/// explanation's is, and keeps its line breaks (`\r\n` read as one); every other text is one line.
fn printable_parts(parts: Value) -> Value {
    let Value::Array(parts) = parts else {
        return made_printable(parts);
    };
    let paragraph = |part: Value| {
        let Value::Object(members) = part else {
            return made_printable(part);
        };
        let has_paragraph = matches!(
            members.get("type").and_then(Value::as_str),
            Some("text" | "caution")
        );
        Value::Object(
            members
                .into_iter()
                .map(
                    |(name, member)| match (&member, has_paragraph && name == "text") {
                        (Value::String(text), true) => {
                            (name, Value::String(printable_paragraph(text)))
                        }
                        _ => (name, made_printable(member)),
                    },
                )
                .collect(),
        )
    };
    Value::Array(parts.into_iter().map(paragraph).collect())
}

/// A paragraph made printable: its line breaks stay, and every other hidden character, a tab and a lone `\r`
/// included, becomes `?`, which is what an explanation's paragraph takes.
fn printable_paragraph(text: &str) -> String {
    printable_text(&text.replace("\r\n", "\n"))
        .chars()
        .map(|c| if matches!(c, '\t' | '\r') { '?' } else { c })
        .collect()
}

/// The parts of the types the node knows, but `mock`: a `mock` or a known part that does not parse makes the answer
/// bad, a part of another type is left out.
fn known_parts(parts: Option<Value>) -> Result<Vec<Part>, BadAnswer> {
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
            let read = serde_json::from_value(part.clone()).map_err(|_| {
                BadAnswer::Malformed(format!("a {kind} part does not have the shape of one"))
            })?;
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
        .map_err(|_| BadAnswer::Malformed("the parts do not encode".into()))?;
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
    measures.iter().try_for_each(check_items)
}

/// A measure's items with their names made printable, as every text of an answer is.
fn with_printable_names(measure: Measure) -> Measure {
    let items = measure
        .items
        .iter()
        .map(|item| MeasureItem::new(printable(&item.name), item.value.clone()))
        .collect();
    measure.with_items(items)
}

/// At most `MAX_MEASURE_ITEMS` items, each named by 1 to `MAX_ITEM_NAME` characters and once: an item that is given
/// twice would be counted twice by a rule that names the items that break it.
fn check_items(measure: &Measure) -> Result<(), BadAnswer> {
    if measure.items.len() > MAX_MEASURE_ITEMS {
        return Err(BadAnswer::OverLimit(format!(
            "more than {MAX_MEASURE_ITEMS} items under a measure"
        )));
    }
    let mut names = HashSet::new();
    for item in &measure.items {
        let length = item.name.chars().count();
        if length == 0 || length > MAX_ITEM_NAME {
            return Err(BadAnswer::OverLimit(format!(
                "an item's name is not 1 to {MAX_ITEM_NAME} characters"
            )));
        }
        if !names.insert(item.name.as_str()) {
            return Err(BadAnswer::Malformed(
                "an item is given twice under a measure".into(),
            ));
        }
    }
    Ok(())
}

/// A `describe` answer, with `keys` the values of the keys the command runs with: the same tripwire first, as for a
/// `read`, then its texts made printable and its limits checked. Whether it speaks `agency-plugin/1` is
/// `speaks_protocol`: a node lists a plugin that does not, and does not run it.
pub fn read_describe(bytes: &[u8], keys: &[&str]) -> Result<Description, BadAnswer> {
    let value = made_printable(tripped(parse(bytes)?, keys)?);
    let description: Description = serde_json::from_value(value).map_err(|_| {
        BadAnswer::Malformed("the description does not have the shape of a describe".into())
    })?;
    description.check().map_err(BadAnswer::OverLimit)?;
    kept(description, keys)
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
                check_setting(setting, default)
                    .map_err(|_| "a setting's default does not fit its spec".to_owned())?;
            }
        }
        let mut ids = HashSet::new();
        for rule in &self.rules {
            label(&rule.label)?;
            if !ids.insert(&rule.id) {
                return Err("a rule is named twice".into());
            }
        }
        check_outputs(&self.outputs)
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
