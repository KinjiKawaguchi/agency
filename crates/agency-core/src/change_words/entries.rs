//! The entries of one list in the definition, and the lines each of them has: one for what is added or removed, and one for
//! each thing that changed.
use super::places::unit_name;
use super::says::{agent_of, person_of, unit_of, Says};
use super::{added, change, changed, removed, Change};
use agency_proto::history::{ChangeOutcome, ChangeStep, ChangeSubject, HistoryChange, NamedId};
use agency_proto::{Id, OrgDefinition};
use serde::Serialize;

pub(super) use crate::owner_changes::quoted;

/// What a line is about: the kind it is counted by, how a sentence names it ("team app"), and its fields.
pub(super) struct Entry {
    kind: &'static str,
    words: String,
    fields: HistoryChange,
}

impl Entry {
    pub(super) fn new(kind: &'static str, words: String, fields: HistoryChange) -> Self {
        Self {
            kind,
            words,
            fields,
        }
    }

    /// The entry `id` of a list, as the version after names it.
    pub(super) fn listed(kind: &'static str, about: ChangeSubject, id: &Id, label: &str) -> Self {
        let fields = changed(about).with_id(id).with_name(label);
        Self::new(kind, format!("{kind} {id}"), fields)
    }

    pub(super) fn words(&self) -> &str {
        &self.words
    }

    /// A line whose sentence says what it became, and no more than that.
    pub(super) fn line(&self, says: Says, words: String) -> Change {
        change(self.kind, self.fields.clone(), says, words)
    }

    /// A line whose sentence says from what it changed, too.
    pub(super) fn value_changed(
        &self,
        was: ChangeOutcome,
        now: ChangeOutcome,
        words: String,
    ) -> Change {
        let fields = self.fields.clone().with_was(was);
        change(self.kind, fields, Says::Value(now), words)
    }

    pub(super) fn renamed(&self, was: &str, now: &str) -> Option<Change> {
        (was != now).then(|| {
            let words = format!(
                "rename {} from {} to {}",
                self.words,
                quoted(was),
                quoted(now)
            );
            self.value_changed(ChangeOutcome::name(was), ChangeOutcome::name(now), words)
        })
    }

    /// The unit it is in now and the one it was in, or the one it was taken out of.
    pub(super) fn moved(
        &self,
        [before, after]: [&OrgDefinition; 2],
        was: Option<&Id>,
        now: Option<&Id>,
    ) -> Option<Change> {
        let named = |definition: &OrgDefinition, id: &Id| {
            ChangeOutcome::unit(unit_name(definition, id).as_deref().unwrap_or(id.as_str()))
        };
        let of = &self.words;
        let was_in = |unit: &Id| ChangeOutcome::InUnit(unit_of(before, unit));
        let is_in = |unit: &Id| {
            (
                Says::Value(named(after, unit)),
                self.fields.clone().with_unit(unit.clone()),
            )
        };
        match (was, now) {
            (was, now) if was == now => None,
            (Some(old), Some(new)) => {
                let (says, fields) = is_in(new);
                let words = format!("move {of} from unit {old} to unit {new}");
                Some(change(self.kind, fields.with_was(was_in(old)), says, words))
            }
            (None, Some(new)) => {
                let (says, fields) = is_in(new);
                Some(change(
                    self.kind,
                    fields,
                    says,
                    format!("move {of} to unit {new}"),
                ))
            }
            (Some(old), None) => {
                let fields = self.fields.clone().with_was(was_in(old));
                let says = Says::step(ChangeStep::NoUnit);
                let words = format!("take {of} out of unit {old}");
                Some(change(self.kind, fields, says, words))
            }
            (None, None) => None,
        }
    }

    /// What to ask it about. The text is somebody's own and can be long, so the line says that it is another one.
    pub(super) fn asked(&self, was: &[String], now: &[String]) -> Option<Change> {
        let (verb, step) = match (was, now) {
            (was, now) if was == now => return None,
            (_, []) => ("clear", ChangeStep::AskAboutCleared),
            ([], _) => ("say", ChangeStep::AskAboutGiven),
            _ => ("change", ChangeStep::AskAboutChanged),
        };
        let words = format!("{verb} what to ask {} about", self.words);
        Some(self.line(Says::step(step), words))
    }

    /// Who may answer for it. Where it names no one, the owner of the team that asks does.
    pub(super) fn answered(
        &self,
        [before, after]: [&OrgDefinition; 2],
        was: &[Id],
        now: &[Id],
    ) -> Option<Change> {
        if was == now {
            return None;
        }
        let words = format!(
            "let {} answer for {}, in place of {}",
            answerers(now),
            self.words,
            answerers(was)
        );
        Some(self.value_changed(answered_by(before, was), answered_by(after, now), words))
    }

    /// Who may answer for it, of something that is added. Where it names no one, the owner of the team that asks does, and
    /// there is no line.
    pub(super) fn first_answered(&self, after: &OrgDefinition, now: &[Id]) -> Option<Change> {
        (!now.is_empty()).then(|| {
            let words = format!("let {} answer for {}", answerers(now), self.words);
            self.line(Says::Value(answered_by(after, now)), words)
        })
    }

    /// Which agent is said to have added it, which decides what that agent's key may change and take back.
    pub(super) fn added_by(
        &self,
        after: &OrgDefinition,
        was: Option<&Id>,
        now: Option<&Id>,
    ) -> Option<Change> {
        if was == now {
            return None;
        }
        Some(match now {
            None => {
                let words = format!("say that no agent added {}", self.words);
                self.line(Says::step(ChangeStep::NoAdder), words)
            }
            Some(agent) => {
                let words = format!("say that agent {agent} added {}", self.words);
                self.line(
                    Says::Value(ChangeOutcome::AddedBy(agent_of(after, agent))),
                    words,
                )
            }
        })
    }

    /// A line for what differs in its signed fields beside `said`, those that have lines of their own: nothing where
    /// those are all. A field added to the definition later is said here until it has its words.
    pub(super) fn beside<T: Serialize>(&self, said: &[&str], was: &T, now: &T) -> Option<Change> {
        let rest = |one: &T| {
            let mut value = serde_json::to_value(one).expect("an entry of a definition is JSON");
            if let Some(fields) = value.as_object_mut() {
                fields.retain(|field, _| !said.contains(&field.as_str()));
            }
            value
        };
        (rest(was) != rest(now)).then(|| self.changed_otherwise())
    }

    /// Something of it that no other line says.
    pub(super) fn changed_otherwise(&self) -> Change {
        let says = Says::SentenceOnly("it says that something changed, and not what");
        self.line(says, format!("change {}", self.words))
    }
}

/// The field that says which unit a member or a seat is in, in a definition of the shape of `definition`.
pub(super) fn unit_field(definition: &OrgDefinition) -> &'static str {
    if definition.is_in_units() {
        "unit"
    } else {
        "department"
    }
}

fn answered_by(definition: &OrgDefinition, ids: &[Id]) -> ChangeOutcome {
    if ids.is_empty() {
        return ChangeOutcome::Step(ChangeStep::TeamOwnerAnswers);
    }
    let named = |id: &Id| -> NamedId { person_of(definition, id) };
    ChangeOutcome::AnsweredBy(ids.iter().map(named).collect())
}

fn answerers(ids: &[Id]) -> String {
    if ids.is_empty() {
        return "the team's owner".to_owned();
    }
    ids.iter().map(Id::as_str).collect::<Vec<_>>().join(", ")
}

/// The name of something that is added, and the unit it is put in, as `put_in` wrote it in `fields`.
pub(super) fn named_in(label: &str, fields: &HistoryChange) -> String {
    let unit = fields.unit.as_ref();
    let unit = unit.map_or_else(String::new, |unit| format!(" to unit {unit}"));
    format!("({}){unit}", quoted(label))
}

/// How a list of the definition is read: the kind and the subject of its entries, their id and their name.
pub(super) struct List<T> {
    pub kind: &'static str,
    pub about: ChangeSubject,
    pub id_of: fn(&T) -> &Id,
    pub label_of: fn(&T) -> &str,
}

impl<T> List<T> {
    pub(super) fn entry(&self, one: &T) -> Entry {
        Entry::listed(
            self.kind,
            self.about,
            (self.id_of)(one),
            (self.label_of)(one),
        )
    }

    /// The lines of the list: `place` gives one that is added the unit it is in, `brings` the lines of what comes with it,
    /// and `lines_of` the lines of one that both versions have.
    pub(super) fn compare(
        &self,
        before: &[T],
        after: &[T],
        place: impl Fn(HistoryChange, &T) -> HistoryChange,
        brings: impl Fn(&Entry, &T) -> Vec<Change>,
        lines_of: impl Fn(&Entry, &T, &T) -> Vec<Change>,
        changes: &mut Vec<Change>,
    ) {
        let Self { kind, about, .. } = *self;
        let (id_of, label_of) = (self.id_of, self.label_of);
        for entry in after {
            let id = id_of(entry);
            match before.iter().find(|one| id_of(one) == id) {
                None => {
                    let fields = added(about).with_id(id).with_name(label_of(entry));
                    let fields = place(fields, entry);
                    let words = format!("add {kind} {id} {}", named_in(label_of(entry), &fields));
                    changes.push(change(kind, fields, Says::InFields, words));
                    changes.extend(brings(&self.entry(entry), entry));
                }
                Some(old) => changes.extend(lines_of(&self.entry(entry), old, entry)),
            }
        }
        for entry in before {
            let id = id_of(entry);
            if !after.iter().any(|one| id_of(one) == id) {
                let fields = removed(about).with_id(id).with_name(label_of(entry));
                let words = format!("remove {kind} {id}");
                changes.push(change(kind, fields, Says::InFields, words));
            }
        }
    }
}
