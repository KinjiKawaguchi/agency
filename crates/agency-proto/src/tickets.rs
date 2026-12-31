//! A team's tickets (`tickets` in agency-runtime/1): the epics the team answers for with every child, open
//! and closed, and its tickets that belong to no epic, with what the board says of each (docs/protocol.md,
//! "Tickets"). The runtime reads the board; this module only says what an answer holds and checks it.
//! An optional field is left out when absent, never written as `null`.
use crate::envelope::is_target;
use crate::evaluation::is_repository;
use crate::evaluation::TeamUnavailable;
use crate::ids::Id;
use crate::org::{has_hidden, printable};
use crate::ticket_change::is_assignee;
use crate::ticket_groups::{known_tracker, Iteration, Milestone, Tracker};
use crate::timestamp::Timestamp;
use crate::view::{limits, Blocked, WorkStatus};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use ts_rs::TS;

/// How many epics one answer may hold, as a view's `epics`.
pub const MAX_EPICS: usize = limits::EPICS;
/// How many tickets one answer may hold in all (epics, their children, and the tickets in no epic), as a
/// view's `work`.
pub const MAX_TICKETS: usize = limits::WORK;
/// How many open pull requests one ticket may list.
pub const MAX_PULL_REQUESTS: usize = 50;
/// The most names a team's `assignees` can hold.
pub const MAX_ASSIGNEES: usize = 100;

/// What a team's runtime says of its tickets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Tickets {
    pub org: Id,
    pub team: Id,
    pub generated_at: Timestamp,
    /// The target a `createTicket` names to make a ticket in no epic, under an envelope target's rule. Given
    /// only when the runtime can make a ticket there; a client offers to create one only then and never derives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub create_with: Option<String>,
    /// The epics whose board Team is this team, each with every child, whatever the child's own Team.
    pub epics: Vec<Epic>,
    /// The team's tickets that belong to no epic.
    pub without_epic: Vec<Ticket>,
    /// The names the board takes and the team may give work to: the choices of an `assign`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub assignees: Vec<String>,
    /// The milestones that the tickets of this answer name. An empty list says that they name none; left out, the
    /// runtime does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub milestones: Option<Vec<Milestone>>,
    /// The iterations that the tickets of this answer name, as `milestones`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub iterations: Option<Vec<Iteration>>,
    /// The service the board is on, for the words a client says a milestone and an iteration in. Left out when it is
    /// none of those, or the runtime does not say.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "known_tracker"
    )]
    #[ts(optional)]
    pub tracker: Option<Tracker>,
}

/// `GET /api/orgs/<org>/tickets`: the tickets of every team of the org that could answer, in the
/// definition's order, and the teams that could not, with the reason, so that one of them does not blank
/// the others.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OrgTickets {
    pub org: Id,
    pub generated_at: Timestamp,
    /// Each team's answer, which names its team.
    pub teams: Vec<Tickets>,
    pub unavailable: Vec<TeamUnavailable>,
    /// The teams of `teams` whose tickets carry no target for a priority (`prioritizeWith`), because the team's node was read lately
    /// and does not list the capability `prioritize`, each with the reason (its release, and that it needs an
    /// update). Left out when there is none, and by a node that does not know of it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<TeamUnavailable>>", optional)]
    pub prioritize_unavailable: Vec<TeamUnavailable>,
    /// The teams of `teams` whose tickets carry no `createWith`, because the team's node was read lately and does
    /// not list the capability `createTicket`, each with the reason, as `prioritize_unavailable` has it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<TeamUnavailable>>", optional)]
    pub create_unavailable: Vec<TeamUnavailable>,
    /// The teams of `teams` whose tickets carry no `statusWith`, because the team's node was read lately and does
    /// not list the capability `setStatus`, each with the reason.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<TeamUnavailable>>", optional)]
    pub status_unavailable: Vec<TeamUnavailable>,
    /// The same for `assignWith` and the capability `assign`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<TeamUnavailable>>", optional)]
    pub assign_unavailable: Vec<TeamUnavailable>,
}

/// An epic: a ticket of its own, and its children, open and closed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Epic {
    #[serde(flatten)]
    #[ts(flatten)]
    pub ticket: Ticket,
    pub children: Vec<Ticket>,
    /// The target a `createTicket` names to make a ticket that becomes a child of this epic (as `Tickets::create_with`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub create_with: Option<String>,
}

/// One ticket, as the board has it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct Ticket {
    /// The ticket's item reference (see "TeamView" in docs/protocol.md). Nothing parses it.
    #[serde(rename = "ref")]
    #[ts(rename = "ref")]
    pub reference: String,
    pub title: String,
    /// Its board status; a closed ticket is `done`.
    pub status: WorkStatus,
    /// The board's Team option, as text. It is the board's own value, not an org team id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
    /// Who holds it: a name of the team's runtime, as a work item's `assignee`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assignee: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<u32>,
    /// The ticket's own priority on the board.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<Priority>,
    /// What its work is ordered by: its own priority, else its epic's. The runtime works it out, since its
    /// dispatch orders work by the same rule; a node passes it on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_priority: Option<Priority>,
    /// The target a priority decision names, under an envelope target's rule. Given only when the runtime
    /// can take a priority for the ticket; a client offers one only then and never derives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prioritize_with: Option<String>,
    /// The target an agent's move of the ticket to another status names (agency#4632), under an envelope target's
    /// rule. Given only when the runtime can move the ticket; the node moves one only then and never derives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub move_with: Option<String>,
    /// The target a `setStatus` decision names, under an envelope target's rule. Given only when the runtime can
    /// write the status of the ticket; a client offers the change only then and never derives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_with: Option<String>,
    /// The target an `assign` decision names, under the same rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assign_with: Option<String>,
    /// The ref of the ticket right above it: its epic, or another child of the same epic. Left out on an epic, on a
    /// ticket in no epic, and where the runtime does not say, when a client draws the ticket right under its epic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Why it cannot go on, and since when, as a work item's `blocked`. Left out when it is not blocked, or the
    /// runtime does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked: Option<Blocked>,
    /// The `id` of one of `Tickets.milestones`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub milestone: Option<String>,
    /// The `id` of one of `Tickets.iterations`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iteration: Option<String>,
    /// Its open pull requests.
    pub pull_requests: Vec<OpenPullRequest>,
}

/// The order in which work is handed out (docs/glossary.md, "Priority"). `deferred` is not handed out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Priority {
    Highest,
    High,
    Medium,
    Low,
    Deferred,
}

/// An open pull request of a ticket, named as GitHub names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OpenPullRequest {
    /// `owner/name` on GitHub.
    pub repo: String,
    #[ts(type = "number")]
    pub number: u64,
    pub title: String,
}

impl Tickets {
    /// Checks that this is a well-formed answer of the team that was asked, within the limits, with each
    /// ticket listed once.
    pub fn check(&self, org: &Id, team: &Id) -> Result<(), String> {
        if &self.org != org || &self.team != team {
            return Err(format!(
                "reported the tickets of {}/{} instead of {org}/{team}",
                self.org, self.team
            ));
        }
        if self.epics.len() > MAX_EPICS {
            return Err(format!("reported more than {MAX_EPICS} epics"));
        }
        let places = std::iter::once(&self.create_with)
            .chain(self.epics.iter().map(|epic| &epic.create_with));
        if places.flatten().any(|target| !is_target(target)) {
            return Err("named a place for a new ticket that is malformed".into());
        }
        if self.assignees.len() > MAX_ASSIGNEES {
            return Err(format!("reported more than {MAX_ASSIGNEES} assignees"));
        }
        if !self.assignees.iter().all(|name| is_assignee(name)) {
            return Err("named an assignee that is malformed".into());
        }
        self.check_groups()?;
        let all = self.all();
        if all.len() > MAX_TICKETS {
            return Err(format!("reported more than {MAX_TICKETS} tickets"));
        }
        let mut seen = HashSet::new();
        for ticket in all {
            ticket.check()?;
            if !seen.insert(ticket.reference.as_str()) {
                return Err(format!("reported {} twice", ticket.reference));
            }
        }
        Ok(())
    }

    /// The answer with every text the board's people wrote (the titles of tickets, pull requests, milestones and
    /// iterations, Team options, assignees) made printable: each character that hides or reorders how a line reads
    /// becomes `?`. A node serves an answer only this way, so no client has to.
    pub fn printable(self) -> Self {
        Self {
            epics: self
                .epics
                .into_iter()
                .map(|epic| Epic {
                    ticket: epic.ticket.printable(),
                    children: epic.children.into_iter().map(Ticket::printable).collect(),
                    ..epic
                })
                .collect(),
            without_epic: self
                .without_epic
                .into_iter()
                .map(Ticket::printable)
                .collect(),
            milestones: self
                .milestones
                .map(|all| all.into_iter().map(Milestone::printable).collect()),
            iterations: self
                .iterations
                .map(|all| all.into_iter().map(Iteration::printable).collect()),
            ..self
        }
    }

    /// The answer without any `prioritize_with`: no ticket of it can have its priority set.
    pub fn without_priority_targets(self) -> Self {
        let clear = |ticket: Ticket| Ticket {
            prioritize_with: None,
            ..ticket
        };
        Self {
            epics: self
                .epics
                .into_iter()
                .map(|epic| Epic {
                    ticket: clear(epic.ticket),
                    children: epic.children.into_iter().map(clear).collect(),
                    ..epic
                })
                .collect(),
            without_epic: self.without_epic.into_iter().map(clear).collect(),
            ..self
        }
    }

    /// The answer without any `status_with`: no ticket of it can have its status set.
    pub fn without_status_targets(self) -> Self {
        self.each_ticket(|ticket| Ticket {
            status_with: None,
            ..ticket
        })
    }

    /// The answer without any `assign_with`: no ticket of it can be given to anyone.
    pub fn without_assign_targets(self) -> Self {
        self.each_ticket(|ticket| Ticket {
            assign_with: None,
            ..ticket
        })
    }

    fn each_ticket(self, change: impl Fn(Ticket) -> Ticket) -> Self {
        Self {
            epics: self
                .epics
                .into_iter()
                .map(|epic| Epic {
                    ticket: change(epic.ticket),
                    children: epic.children.into_iter().map(&change).collect(),
                    ..epic
                })
                .collect(),
            without_epic: self.without_epic.into_iter().map(&change).collect(),
            ..self
        }
    }

    /// The answer without any `create_with`: no ticket can be made on its board.
    pub fn without_create_targets(self) -> Self {
        Self {
            create_with: None,
            epics: self
                .epics
                .into_iter()
                .map(|epic| Epic {
                    create_with: None,
                    ..epic
                })
                .collect(),
            ..self
        }
    }

    /// Every ticket of the answer: each epic, then its children, then the tickets in no epic.
    pub fn all(&self) -> Vec<&Ticket> {
        self.epics
            .iter()
            .flat_map(|epic| std::iter::once(&epic.ticket).chain(&epic.children))
            .chain(&self.without_epic)
            .collect()
    }
}

impl Ticket {
    fn printable(self) -> Self {
        Self {
            title: printable(&self.title),
            team: self.team.as_deref().map(printable),
            assignee: self.assignee.as_deref().map(printable),
            pull_requests: self
                .pull_requests
                .into_iter()
                .map(|pull_request| OpenPullRequest {
                    title: printable(&pull_request.title),
                    ..pull_request
                })
                .collect(),
            ..self
        }
    }

    fn check(&self) -> Result<(), String> {
        let reference = &self.reference;
        if reference.is_empty() || reference.chars().count() > limits::NAME {
            return Err("reported a ticket without a usable ref".into());
        }
        if has_hidden(reference) {
            return Err(format!(
                "reported a ref that hides or reorders text: {}",
                printable(reference)
            ));
        }
        if self.title.chars().count() > limits::TITLE {
            return Err(format!("the title of {reference} is too long"));
        }
        let mut names = [&self.team, &self.assignee].into_iter().flatten();
        if names.any(|name| name.chars().count() > limits::NAME) {
            return Err(format!("a name of {reference} is too long"));
        }
        if self
            .prioritize_with
            .as_deref()
            .is_some_and(|target| !is_target(target))
        {
            return Err(format!(
                "{reference} names a priority target that is malformed"
            ));
        }
        if self
            .move_with
            .as_deref()
            .is_some_and(|target| !is_target(target))
        {
            return Err(format!("{reference} names a move target that is malformed"));
        }
        let changes = [&self.status_with, &self.assign_with];
        if changes
            .into_iter()
            .flatten()
            .any(|target| !is_target(target))
        {
            return Err(format!(
                "{reference} names a change target that is malformed"
            ));
        }
        self.check_pull_requests()
    }

    fn check_pull_requests(&self) -> Result<(), String> {
        let reference = &self.reference;
        if self.pull_requests.len() > MAX_PULL_REQUESTS {
            return Err(format!(
                "{reference} lists more than {MAX_PULL_REQUESTS} pull requests"
            ));
        }
        let mut seen = HashSet::new();
        for OpenPullRequest {
            repo,
            number,
            title,
        } in &self.pull_requests
        {
            if !is_repository(repo) || *number == 0 {
                return Err(format!(
                    "{reference} lists a pull request that is not owner/name and a number"
                ));
            }
            if title.chars().count() > limits::TITLE {
                return Err(format!("the title of {repo}#{number} is too long"));
            }
            if !seen.insert((repo.as_str(), *number)) {
                return Err(format!("{reference} lists {repo}#{number} twice"));
            }
        }
        Ok(())
    }
}
