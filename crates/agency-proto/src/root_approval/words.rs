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

/// One step of the way to a field in a body's JSON.
#[derive(Clone, Debug)]
enum Step {
    Key(String),
    /// The entry of a list under this `id`.
    Entry(String),
}

/// Where a difference is: as a line says it, and as the steps that lead there.
#[derive(Clone, Default)]
struct Place {
    text: String,
    steps: Vec<Step>,
}

impl Place {
    fn key(&self, key: &str) -> Self {
        let text = if self.text.is_empty() {
            name(key)
        } else {
            format!("{}.{}", self.text, name(key))
        };
        self.with(text, Step::Key(key.to_owned()))
    }

    fn entry(&self, id: &str) -> Self {
        let text = format!("{}[{}]", self.text, name(id));
        self.with(text, Step::Entry(id.to_owned()))
    }

    fn with(&self, text: String, step: Step) -> Self {
        let steps = self.steps.iter().cloned().chain([step]).collect();
        Self { text, steps }
    }
}

/// One field a draft changes: the line that says it, and the change itself, so that it can be weighed alone.
pub(super) struct Difference {
    pub line: String,
    edit: Edit,
}

enum Edit {
    Put(Vec<Step>, Value),
    Remove(Vec<Step>),
    /// The entries of a list change places, or the bodies cannot be read: never made alone.
    Whole,
}

impl Difference {
    /// Whether the field itself was replaced or removed, rather than an entry below it.
    pub(super) fn at(&self, path: &[&str]) -> bool {
        let steps = match &self.edit {
            Edit::Put(steps, _) | Edit::Remove(steps) => steps,
            Edit::Whole => return false,
        };
        steps.len() == path.len()
            && steps
                .iter()
                .zip(path)
                .all(|(step, name)| matches!(step, Step::Key(key) if key == name))
    }

    /// `newest` with this change and no other, or `None` when it makes no body alone.
    pub(super) fn alone(&self, newest: &OrgDefinition) -> Option<OrgDefinition> {
        let mut body = serde_json::to_value(newest).ok()?;
        match &self.edit {
            Edit::Put(steps, value) => put(&mut body, steps, Some(value))?,
            Edit::Remove(steps) => put(&mut body, steps, None)?,
            Edit::Whole => return None,
        }
        serde_json::from_value(body).ok()
    }
}

/// Sets what `steps` lead to in `body` to `value`, or takes it out for `None`.
fn put(body: &mut Value, steps: &[Step], value: Option<&Value>) -> Option<()> {
    let (last, way) = steps.split_last()?;
    let holder = way.iter().try_fold(body, |at, step| match step {
        Step::Key(key) => at.as_object_mut()?.get_mut(key),
        Step::Entry(id) => at.as_array_mut()?.iter_mut().find(|one| has_id(one, id)),
    })?;
    match (last, value) {
        (Step::Key(key), Some(value)) => {
            holder.as_object_mut()?.insert(key.clone(), value.clone());
        }
        (Step::Key(key), None) => {
            holder.as_object_mut()?.remove(key);
        }
        (Step::Entry(id), value) => {
            let list = holder.as_array_mut()?;
            list.retain(|one| !has_id(one, id));
            list.extend(value.cloned());
        }
    }
    Some(())
}

fn has_id(entry: &Value, id: &str) -> bool {
    entry.get("id").and_then(Value::as_str) == Some(id)
}

/// Every field `draft` changes from `newest`, one to a line, in the order of the bodies' keys and the lists' ids. Empty
/// only when the two bodies are equal but for `SUCCESSION`.
pub fn draft_words(newest: &OrgDefinition, draft: &OrgDefinition) -> Vec<String> {
    differences(newest, draft)
        .into_iter()
        .map(|one| one.line)
        .collect()
}

/// What `draft_words` says, each line with its change.
pub(super) fn differences(newest: &OrgDefinition, draft: &OrgDefinition) -> Vec<Difference> {
    let (Ok(Value::Object(mut before)), Ok(Value::Object(mut after))) =
        (serde_json::to_value(newest), serde_json::to_value(draft))
    else {
        return vec![Difference {
            line: "change something that cannot be read".to_owned(),
            edit: Edit::Whole,
        }];
    };
    for key in SUCCESSION {
        before.remove(key);
        after.remove(key);
    }
    let mut found = vec![];
    objects(&Place::default(), &before, &after, &mut found);
    found
}

/// The differences from `before` to `after`, two JSON values at `place`.
fn values(place: &Place, before: &Value, after: &Value, found: &mut Vec<Difference>) {
    if before == after {
        return;
    }
    match (before, after) {
        (Value::Object(before), Value::Object(after)) => objects(place, before, after, found),
        (Value::Array(was), Value::Array(is)) => match (by_id(was), by_id(is)) {
            (Some(was), Some(is)) => entries(place, &was, &is, found),
            _ => found.push(changed(place, before, after)),
        },
        _ => found.push(changed(place, before, after)),
    }
}

fn objects(
    place: &Place,
    before: &Map<String, Value>,
    after: &Map<String, Value>,
    found: &mut Vec<Difference>,
) {
    let keys: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    for key in keys {
        let (was, is) = (before.get(key.as_str()), after.get(key.as_str()));
        side_by_side(&place.key(key), was, is, found);
    }
}

fn entries(
    place: &Place,
    before: &[(String, &Value)],
    after: &[(String, &Value)],
    found: &mut Vec<Difference>,
) {
    let ids: BTreeSet<&String> = before.iter().chain(after).map(|(id, _)| id).collect();
    for id in ids {
        side_by_side(&place.entry(id), find(before, id), find(after, id), found);
    }
    let (was, is) = (shared(before, after), shared(after, before));
    if was != is {
        let words = format!("{}: order {} → {}", place.text, text(&was), text(&is));
        found.push(Difference {
            line: printable(&words),
            edit: Edit::Whole,
        });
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
    place: &Place,
    before: Option<&Value>,
    after: Option<&Value>,
    found: &mut Vec<Difference>,
) {
    let (words, edit) = match (before, after) {
        (Some(before), Some(after)) => return values(place, before, after, found),
        (None, Some(after)) => (
            format!("add {}", text(after)),
            Edit::Put(place.steps.clone(), after.clone()),
        ),
        (Some(before), None) => (
            format!("remove {}", text(before)),
            Edit::Remove(place.steps.clone()),
        ),
        (None, None) => return,
    };
    found.push(Difference {
        line: printable(&format!("{}: {words}", place.text)),
        edit,
    });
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

fn changed(place: &Place, before: &Value, after: &Value) -> Difference {
    let words = format!("{}: {} → {}", place.text, text(before), text(after));
    Difference {
        line: printable(&words),
        edit: Edit::Put(place.steps.clone(), after.clone()),
    }
}

/// A value as canonical JSON.
fn text(value: &Value) -> String {
    canonical_of(value).unwrap_or_else(|_| value.to_string())
}

#[cfg(test)]
mod tests;
