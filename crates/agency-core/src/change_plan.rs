//! A list of changes to an org in units, in words, for the owner to read before the one signature: one line for each
//! part, the labels quoted and escaped, a warning under a label that may pass for another's, and a line that counts.
use crate::label_look::{self, quoted};
use crate::reorganize::{Reorganization, SeatEntry};
use agency_proto::org::printable;
use agency_proto::OrgDefinition;

/// The lines for `change`. `current` is the org's definition now, which a label is looked at against; without one
/// (an org this node does not hold) the lines carry no warning.
pub fn describe(change: &Reorganization, current: Option<&OrgDefinition>) -> Vec<String> {
    let mut lines = vec![];
    let mut warnings = 0;
    for unit in &change.units {
        let label = unit.label.as_ref().map_or(String::new(), |label| {
            format!(", label {}", quoted(&printable(label)))
        });
        let node = match &unit.node {
            Some(Some(node)) => format!(", a team on {}", printable(node)),
            Some(None) => ", no longer a team".to_owned(),
            None => String::new(),
        };
        lines.push(format!("Unit {}: add or change{label}{node}", unit.id));
    }
    for agent in &change.agents {
        let label = agent.label.as_ref().map_or(String::new(), |label| {
            format!(", label {}", quoted(&printable(label)))
        });
        lines.push(format!("Agent {}: add or change{label}", agent.id));
        let looks = agent
            .label
            .as_ref()
            .zip(current)
            .map(|(label, body)| label_look::warnings(body, label))
            .unwrap_or_default();
        for warning in looks {
            warnings += 1;
            lines.push(format!("  Warning: agent {}: {warning}.", agent.id));
        }
    }
    lines.extend(change.seats.iter().map(seat_line));
    match &change.head {
        Some(Some(head)) => lines.push(format!("The org's head: {head}")),
        Some(None) => lines.push("The org's head: the root's person".to_owned()),
        None => {}
    }
    let units = change
        .remove
        .units
        .iter()
        .map(|id| format!("Unit {id}: remove"));
    let agents = change
        .remove
        .agents
        .iter()
        .map(|id| format!("Agent {id}: remove"));
    lines.extend(units.chain(agents));
    lines.push(summary(change, warnings));
    lines
}

fn seat_line(seat: &SeatEntry) -> String {
    let label = seat.label.as_ref().map_or(String::new(), |label| {
        format!(", label {}", quoted(&printable(label)))
    });
    let unit = match &seat.unit {
        Some(Some(unit)) => format!(", in unit {unit}"),
        Some(None) => ", in no unit".to_owned(),
        None => String::new(),
    };
    format!("Seat {}: add or change{label}{unit}", seat.id)
}

/// The last line: what the list does, counted. Seats are counted only when the list names one.
fn summary(change: &Reorganization, warnings: usize) -> String {
    let (units, agents) = (change.units.len(), change.agents.len());
    let changed = match change.seats.len() {
        0 => format!("{units} unit(s) and {agents} agent(s)"),
        seats => format!("{units} unit(s), {agents} agent(s) and {seats} seat(s)"),
    };
    format!(
        "Summary: {changed} added or changed, the org's head {}, {} removed, {warnings} warning(s).",
        if change.head.is_some() { "set" } else { "left alone" },
        change.remove.units.len() + change.remove.agents.len(),
    )
}
