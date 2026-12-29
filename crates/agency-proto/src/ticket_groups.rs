//! What a team's tickets are gathered under, besides their epic (docs/protocol.md, "Tickets"): the milestones and the
//! iterations of the board, the service that keeps the board, and the ticket right above each one. The runtime reads
//! them from its tracker; this module says what an answer holds, and leaves out a name that leads nowhere in the same
//! answer.
use crate::org::{has_hidden, printable};
use crate::tickets::{Epic, Ticket, Tickets};
use crate::timestamp::Date;
use crate::view::limits;
use crate::work_parents::ChildCount;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{HashMap, HashSet};
use ts_rs::TS;

/// How many milestones, and how many iterations, one answer may list.
pub const MAX_GROUPS: usize = 500;

/// A milestone of the team's board: what a number of tickets are to be done for, by a day where the board has one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct Milestone {
    /// What a ticket's `milestone` names: a string the runtime chooses, the same in the answer of every team that
    /// reads the same board, and of no other milestone on any board. Nothing parses it.
    pub id: String,
    pub title: String,
    /// The day it is due. Left out when the board has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due: Option<Date>,
    /// How many tickets it has and how many of them are closed, as the tracker counts them, so that those this answer
    /// does not list are counted too. Left out when the tracker gives no count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tasks: Option<ChildCount>,
}

/// An iteration of the team's board: a stretch of days that comes round, with the tickets planned for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct Iteration {
    /// What a ticket's `iteration` names, as `Milestone.id`.
    pub id: String,
    pub title: String,
    pub start: Date,
    /// Its last day, which belongs to it.
    pub end: Date,
    /// As `Milestone.tasks`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tasks: Option<ChildCount>,
}

/// The service a team's board is on (docs/glossary.md, "Tracker"). A client says a milestone and an iteration in that
/// service's own words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Tracker {
    Github,
    Gitlab,
    Linear,
    Jira,
}

/// A service this release knows, else none: a newer runtime may name one more, which must not make the team's tickets
/// unreadable.
pub(crate) fn known_tracker<'de, D>(deserializer: D) -> Result<Option<Tracker>, D::Error>
where
    D: Deserializer<'de>,
{
    let named = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(named).ok())
}

/// What a check needs of a milestone and of an iteration alike.
trait Group {
    fn id(&self) -> &str;
    fn title(&self) -> &str;
    fn tasks(&self) -> Option<ChildCount>;
}

impl Group for Milestone {
    fn id(&self) -> &str {
        &self.id
    }
    fn title(&self) -> &str {
        &self.title
    }
    fn tasks(&self) -> Option<ChildCount> {
        self.tasks
    }
}

impl Group for Iteration {
    fn id(&self) -> &str {
        &self.id
    }
    fn title(&self) -> &str {
        &self.title
    }
    fn tasks(&self) -> Option<ChildCount> {
        self.tasks
    }
}

fn check_groups<G: Group>(what: &str, groups: &[G]) -> Result<(), String> {
    if groups.len() > MAX_GROUPS {
        return Err(format!("reported more than {MAX_GROUPS} {what}s"));
    }
    let mut seen = HashSet::new();
    for group in groups {
        let id = group.id();
        if id.is_empty() || id.chars().count() > limits::NAME || has_hidden(id) {
            return Err(format!("reported a {what} without a usable id"));
        }
        if !seen.insert(id) {
            return Err(format!("reported the {what} {id} twice"));
        }
        if group.title().chars().count() > limits::TITLE {
            return Err(format!("the title of the {what} {id} is too long"));
        }
        if group.tasks().is_some_and(|tasks| tasks.done > tasks.total) {
            return Err(format!("the {what} {id} has more done than it has"));
        }
    }
    Ok(())
}

impl Tickets {
    /// The milestones and the iterations are within the limits, each listed once, and no iteration ends before it starts.
    pub(crate) fn check_groups(&self) -> Result<(), String> {
        check_groups("milestone", self.milestones.as_deref().unwrap_or_default())?;
        let iterations = self.iterations.as_deref().unwrap_or_default();
        check_groups("iteration", iterations)?;
        // A `Date` is always `YYYY-MM-DD`, so its text is in the order of the days.
        match iterations
            .iter()
            .find(|one| one.end.as_str() < one.start.as_str())
        {
            Some(one) => Err(format!("the iteration {} ends before it starts", one.id)),
            None => Ok(()),
        }
    }

    /// The answer without the names that lead nowhere in it: a ticket's `milestone` or `iteration` that the answer does
    /// not list, and a child's `parent` that is neither its epic nor another child of that epic, or that is part of a
    /// loop. An epic and a ticket in no epic have no parent. A milestone and an iteration that no ticket of the answer
    /// names are left out too. A node serves an answer only this way, so a client that follows the parents always ends at
    /// the epic, and nobody reads the name of a ticket, or of a milestone, that no ticket they read leads to.
    #[must_use]
    pub fn settled(self) -> Self {
        let milestones = ids(self.milestones.as_deref());
        let iterations = ids(self.iterations.as_deref());
        let grouped = |ticket: Ticket| Ticket {
            milestone: ticket.milestone.filter(|id| milestones.contains(id)),
            iteration: ticket.iteration.filter(|id| iterations.contains(id)),
            ..ticket
        };
        let alone = |ticket: Ticket| Ticket {
            parent: None,
            ..grouped(ticket)
        };
        let epics: Vec<Epic> = self
            .epics
            .into_iter()
            .map(|epic| {
                let kept = parents_within(&epic);
                let child = |ticket: Ticket| Ticket {
                    parent: kept.get(&ticket.reference).cloned(),
                    ..grouped(ticket)
                };
                Epic {
                    children: epic.children.into_iter().map(child).collect(),
                    ticket: alone(epic.ticket),
                    ..epic
                }
            })
            .collect();
        let without_epic: Vec<Ticket> = self.without_epic.into_iter().map(alone).collect();
        let settled = Self {
            epics,
            without_epic,
            ..self
        };
        let named = |of: fn(&Ticket) -> Option<&String>| -> HashSet<String> {
            settled.all().into_iter().filter_map(of).cloned().collect()
        };
        let milestones = named(|ticket| ticket.milestone.as_ref());
        let iterations = named(|ticket| ticket.iteration.as_ref());
        Self {
            milestones: settled.milestones.map(|all| only(all, &milestones)),
            iterations: settled.iterations.map(|all| only(all, &iterations)),
            ..settled
        }
    }
}

/// Those of `groups` that `named` holds, in their order.
fn only<G: Group>(groups: Vec<G>, named: &HashSet<String>) -> Vec<G> {
    groups
        .into_iter()
        .filter(|group| named.contains(group.id()))
        .collect()
}

/// The ids a list has. A ticket names one of these or none.
fn ids<G: Group>(groups: Option<&[G]>) -> HashSet<String> {
    let groups = groups.unwrap_or_default();
    groups.iter().map(|group| group.id().to_owned()).collect()
}

/// The parent of each child of `epic` that a node keeps: the epic itself, or another of its children, where following
/// the parents does not lead back to the child.
fn parents_within(epic: &Epic) -> HashMap<String, String> {
    let top = epic.ticket.reference.as_str();
    let children: HashSet<&str> = epic
        .children
        .iter()
        .map(|child| child.reference.as_str())
        .collect();
    let links: HashMap<&str, &str> = epic
        .children
        .iter()
        .filter_map(|child| Some((child.reference.as_str(), child.parent.as_deref()?)))
        .filter(|(_, parent)| *parent == top || children.contains(parent))
        .collect();
    let looped = on_a_loop(&links);
    links
        .iter()
        .filter(|(child, _)| !looped.contains(*child))
        .map(|(child, parent)| ((*child).to_owned(), (*parent).to_owned()))
        .collect()
}

/// Those of `links` (each from a ticket to its parent) that lead back to themselves. The tickets that no other names
/// as its parent are taken away until none is left to take: what stays is the loops. Each link is looked at once.
fn on_a_loop<'a>(links: &HashMap<&'a str, &'a str>) -> HashSet<&'a str> {
    let mut named: HashMap<&str, usize> = HashMap::new();
    for parent in links.values() {
        *named.entry(*parent).or_default() += 1;
    }
    let mut left: HashSet<&str> = links.keys().copied().collect();
    let mut free: Vec<&str> = left
        .iter()
        .copied()
        .filter(|child| !named.contains_key(child))
        .collect();
    while let Some(child) = free.pop() {
        left.remove(child);
        let Some(parent) = links.get(child) else {
            continue;
        };
        if let Some(count) = named.get_mut(parent) {
            *count -= 1;
            if *count == 0 {
                free.push(*parent);
            }
        }
    }
    left
}

impl Milestone {
    pub(crate) fn printable(self) -> Self {
        Self {
            title: printable(&self.title),
            ..self
        }
    }
}

impl Iteration {
    pub(crate) fn printable(self) -> Self {
        Self {
            title: printable(&self.title),
            ..self
        }
    }
}
