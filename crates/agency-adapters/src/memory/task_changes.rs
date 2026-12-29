//! What the memory runtime's board does with a `setStatus` or an `assign`: it applies one while the board
//! still says what the signer saw, or already says what is asked, and keeps the board's own rules.
use agency_proto::runtime::RuntimeError;
use agency_proto::ticket_change::TaskChange;
use agency_proto::tickets::{Epic, Ticket, Tickets};
use agency_proto::view::WorkStatus;

fn refused(message: &str) -> RuntimeError {
    RuntimeError {
        status: 400,
        message: message.into(),
    }
}

/// The board after `change`, or why it is refused.
pub(super) fn apply(tickets: &Tickets, change: &TaskChange) -> Result<Tickets, RuntimeError> {
    let ticket = tickets
        .all()
        .into_iter()
        .find(|ticket| target_of(ticket, change) == Some(target(change)))
        .ok_or_else(|| RuntimeError {
            status: 404,
            message: format!("no such task: {}", target(change)),
        })?;
    let changed = changed(ticket, change, &tickets.assignees)?;
    Ok(replaced(tickets, &changed))
}

fn target(change: &TaskChange) -> &str {
    match change {
        TaskChange::Status(change) => &change.target,
        TaskChange::Assignee(change) => &change.target,
    }
}

fn target_of<'a>(ticket: &'a Ticket, change: &TaskChange) -> Option<&'a str> {
    match change {
        TaskChange::Status(_) => ticket.status_with.as_deref(),
        TaskChange::Assignee(_) => ticket.assign_with.as_deref(),
    }
}

fn changed(
    ticket: &Ticket,
    change: &TaskChange,
    assignees: &[String],
) -> Result<Ticket, RuntimeError> {
    let (seen, is_already_so) = match change {
        TaskChange::Status(change) => (&change.seen, ticket.status == change.status),
        TaskChange::Assignee(change) => (&change.seen, ticket.assignee == change.assignee),
    };
    if is_already_so {
        return Ok(ticket.clone());
    }
    if seen.status != ticket.status || seen.assignee != ticket.assignee {
        return Err(refused("the board no longer says what was seen"));
    }
    match change {
        TaskChange::Status(change) => {
            if change.status == WorkStatus::InProgress && ticket.assignee.is_none() {
                return Err(refused("a task in no one's hands cannot be in progress"));
            }
            Ok(Ticket {
                status: change.status,
                ..ticket.clone()
            })
        }
        TaskChange::Assignee(change) => {
            if let Some(name) = &change.assignee {
                if !assignees.contains(name) {
                    return Err(refused("the board does not take that name"));
                }
            }
            // In progress says that its assignee is working on it, which a new one has not begun.
            let status = match ticket.status {
                WorkStatus::InProgress => WorkStatus::Next,
                other => other,
            };
            Ok(Ticket {
                status,
                assignee: change.assignee.clone(),
                ..ticket.clone()
            })
        }
    }
}

fn replaced(tickets: &Tickets, changed: &Ticket) -> Tickets {
    let swap = |ticket: &Ticket| {
        if ticket.reference == changed.reference {
            changed.clone()
        } else {
            ticket.clone()
        }
    };
    Tickets {
        epics: tickets
            .epics
            .iter()
            .map(|epic| Epic {
                ticket: swap(&epic.ticket),
                children: epic.children.iter().map(swap).collect(),
                ..epic.clone()
            })
            .collect(),
        without_epic: tickets.without_epic.iter().map(swap).collect(),
        ..tickets.clone()
    }
}
