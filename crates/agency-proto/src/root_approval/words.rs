//! The root's node's words for a draft (`draft_words`) (docs/protocol.md, "An approval from the owner's device"): every field the draft
//! changes from the newest version, one to a line, with what it was and what it becomes. The owner's device shows these
//! lines before it signs, and the approval binds their digest, so a line must leave nothing out and name what it changes:
//! "change team app" would read the same for a new label and for a team moved to another node.
//!
//! The lines are worked out from the two bodies' JSON, never from a list of the kinds of change, so that a field a later
//! release adds is said like any other:
//! - an object is followed key by key: `units[app].label: "App" → "Mobile app"`;
//! - a list whose entries all have an `id`, unique in it, is followed entry by entry under that id
//!   (`people[bob]: add {...}`, `agents[scout]: remove {...}`), and one line says their order when the entries both
//!   versions have stand in another one (`units: order ["a","b"] → ["b","a"]`);
//! - any other value that differs is said whole, before and after, as canonical JSON.
//!
//! A key or an id with anything but letters, digits, `-` and `_` is written as a JSON string, so that none reads as more of
//! the path.
//!
//! `version`, `prev` and `at` are left out: every draft changes them, and the approval binds the version it follows. Each
//! line is made printable (`printable`): a character that could reorder or hide how a line reads is shown as `?`.
use crate::canonical::canonical_of;
use crate::org::{printable, OrgDefinition};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

/// The fields every next version changes, which no line says.
const SUCCESSION: [&str; 3] = ["version", "prev", "at"];

/// Every field `draft` changes from `newest`, one to a line, in the order of the bodies' keys and the lists' ids. Empty
/// only when the two bodies are equal but for `SUCCESSION`.
pub fn draft_words(newest: &OrgDefinition, draft: &OrgDefinition) -> Vec<String> {
    let (Ok(Value::Object(mut before)), Ok(Value::Object(mut after))) =
        (serde_json::to_value(newest), serde_json::to_value(draft))
    else {
        return vec!["change something that cannot be read".to_owned()];
    };
    for key in SUCCESSION {
        before.remove(key);
        after.remove(key);
    }
    let mut lines = vec![];
    objects("", &before, &after, &mut lines);
    lines
}

/// The lines of the differences from `before` to `after`, two JSON values at `path`.
fn value_words(path: &str, before: &Value, after: &Value, lines: &mut Vec<String>) {
    if before == after {
        return;
    }
    match (before, after) {
        (Value::Object(before), Value::Object(after)) => objects(path, before, after, lines),
        (Value::Array(before), Value::Array(after)) => match (by_id(before), by_id(after)) {
            (Some(before), Some(after)) => entries(path, &before, &after, lines),
            _ => lines.push(changed(
                path,
                &Value::Array(before.clone()),
                &Value::Array(after.clone()),
            )),
        },
        _ => lines.push(changed(path, before, after)),
    }
}

fn objects(
    path: &str,
    before: &Map<String, Value>,
    after: &Map<String, Value>,
    lines: &mut Vec<String>,
) {
    let keys: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    for key in keys {
        let at = if path.is_empty() {
            name(key)
        } else {
            format!("{path}.{}", name(key))
        };
        side_by_side(
            &at,
            before.get(key.as_str()),
            after.get(key.as_str()),
            lines,
        );
    }
}

fn entries(
    path: &str,
    before: &[(String, &Value)],
    after: &[(String, &Value)],
    lines: &mut Vec<String>,
) {
    let ids: BTreeSet<&String> = before.iter().chain(after).map(|(id, _)| id).collect();
    for id in ids {
        side_by_side(
            &format!("{path}[{}]", name(id)),
            find(before, id),
            find(after, id),
            lines,
        );
    }
    let (was, is) = (shared(before, after), shared(after, before));
    if was != is {
        lines.push(line(&format!(
            "{path}: order {} → {}",
            text(&was),
            text(&is)
        )));
    }
}

/// The ids of `list` that `other` has too, in the order of `list`.
fn shared(list: &[(String, &Value)], other: &[(String, &Value)]) -> Value {
    let ids = list
        .iter()
        .filter(|(id, _)| find(other, id).is_some())
        .map(|(id, _)| Value::String(id.clone()));
    Value::Array(ids.collect())
}

/// The entry of `list` under `id`.
fn find<'a>(list: &[(String, &'a Value)], id: &str) -> Option<&'a Value> {
    list.iter()
        .find(|(one, _)| one == id)
        .map(|(_, value)| *value)
}

fn side_by_side(
    path: &str,
    before: Option<&Value>,
    after: Option<&Value>,
    lines: &mut Vec<String>,
) {
    match (before, after) {
        (Some(before), Some(after)) => value_words(path, before, after, lines),
        (None, Some(after)) => lines.push(line(&format!("{path}: add {}", text(after)))),
        (Some(before), None) => lines.push(line(&format!("{path}: remove {}", text(before)))),
        (None, None) => {}
    }
}

/// The entries of a list under their ids, when every entry is an object with a string `id` and no id comes twice.
fn by_id(list: &[Value]) -> Option<Vec<(String, &Value)>> {
    let mut seen = BTreeSet::new();
    let mut entries = vec![];
    for entry in list {
        let id = entry.as_object()?.get("id")?.as_str()?;
        if !seen.insert(id) {
            return None;
        }
        entries.push((id.to_owned(), entry));
    }
    Some(entries)
}

/// A key or an id in a path: as it is when it holds only letters, digits, `-` and `_`, else as a JSON string, so that no
/// key or id can read as more of the path or as a value.
fn name(raw: &str) -> String {
    let is_plain = !raw.is_empty()
        && raw
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if is_plain {
        raw.to_owned()
    } else {
        text(&Value::String(raw.to_owned()))
    }
}

fn changed(path: &str, before: &Value, after: &Value) -> String {
    line(&format!("{path}: {} → {}", text(before), text(after)))
}

/// A value as canonical JSON.
fn text(value: &Value) -> String {
    canonical_of(value).unwrap_or_else(|_| value.to_string())
}

fn line(words: &str) -> String {
    printable(words)
}

#[cfg(test)]
mod tests;
