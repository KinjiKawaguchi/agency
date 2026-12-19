//! The org's nodes, in words (agency#4633): a node added, removed or renamed, the runtime it runs, its 7-day threshold,
//! and who may read its funding. A reader reads the node's funding and a threshold decides which login new sessions run
//! on, so the prompt names each change of a node, whatever else the version does.
use super::{change, Change};
use agency_proto::org::printable;
use agency_proto::org_nodes::{NodeFundingReader, OrgNode};
use agency_proto::OrgDefinition;

/// The kind of a change to the org's nodes: never only counted.
pub(super) const NODE: &str = "node";

pub(super) fn node_changes(
    before: &OrgDefinition,
    after: &OrgDefinition,
    changes: &mut Vec<Change>,
) {
    for node in after.nodes() {
        match before.node(&node.origin) {
            None => {
                let words = format!("add node {} ({})", node.origin, printable(&node.label));
                changes.push(change(NODE, words));
                field_changes(
                    &OrgNode::new(node.origin.clone(), node.label.clone()),
                    node,
                    changes,
                );
            }
            Some(old) => field_changes(old, node, changes),
        }
    }
    for node in before.nodes() {
        if after.node(&node.origin).is_none() {
            changes.push(change(NODE, format!("remove node {}", node.origin)));
        }
    }
}

/// What changed of one node, field by field.
fn field_changes(old: &OrgNode, new: &OrgNode, changes: &mut Vec<Change>) {
    let origin = &new.origin;
    let mut say = |words: String| changes.push(change(NODE, words));
    if old.label != new.label {
        say(format!("rename node {origin} to {}", printable(&new.label)));
    }
    if old.runtime != new.runtime {
        say(new.runtime.as_deref().map_or_else(
            || format!("clear the runtime of node {origin}"),
            |runtime| format!("run the teams of node {origin} with {runtime}"),
        ));
    }
    let threshold = |node: &OrgNode| {
        node.funding
            .as_ref()
            .and_then(|rules| rules.seven_day_threshold)
    };
    if threshold(old) != threshold(new) {
        say(threshold(new).map_or_else(
            || format!("clear the 7-day threshold of node {origin}"),
            |percent| format!("set the 7-day threshold of node {origin} to {percent}%"),
        ));
    }
    let (was, now) = (readers(old), readers(new));
    for reader in now {
        match was.iter().find(|one| one.member == reader.member) {
            None => say(format!(
                "let member {} read the funding of node {origin}",
                reader.member
            )),
            Some(one) if one != reader => say(format!(
                "pin another key of member {} to read the funding of node {origin}",
                reader.member
            )),
            Some(_) => {}
        }
    }
    let stopped = was
        .iter()
        .filter(|one: &&NodeFundingReader| !now.iter().any(|reader| reader.member == one.member));
    for reader in stopped {
        say(format!(
            "stop member {} reading the funding of node {origin}",
            reader.member
        ));
    }
}

/// Who may read `node`'s funding: none when it has no funding rules.
fn readers(node: &OrgNode) -> &[NodeFundingReader] {
    node.funding
        .as_ref()
        .map_or(&[][..], |rules| &rules.readers[..])
}

#[cfg(test)]
mod tests;
