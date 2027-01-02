//! The org's nodes, in words (agency#4633): a node added, removed or renamed, the runtime it runs, its 7-day threshold,
//! who may read its funding, and the proof its teams ask it for. A reader reads the node's funding, a threshold decides
//! which login new sessions run on and a proof key decides whose calls a team takes as the node's, so the prompt names
//! each change of a node, whatever else the version does, and each key in full, as `agency runtime-proof-key` prints it.
use super::says::Says;
use super::{added, change, changed, removed, Change};
use agency_proto::history::{ChangeOutcome, ChangeStep, ChangeSubject};
use agency_proto::org::printable;
use agency_proto::org_nodes::{NodeFundingReader, NodeProof, OrgNode};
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
                let fields = added(ChangeSubject::Node)
                    .with_id(&node.origin)
                    .with_name(&node.label);
                changes.push(change(NODE, fields, Says::InFields, words));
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
            let fields = removed(ChangeSubject::Node)
                .with_id(&node.origin)
                .with_name(&node.label);
            let words = format!("remove node {}", node.origin);
            changes.push(change(NODE, fields, Says::InFields, words));
        }
    }
    team_proof_changes(before, after, changes);
}

/// What changed of the proof each team of `before` asks its node for: a team moved, or its node's proof set, says so
/// whatever else names it. A team taken away that was asked for one says that too.
fn team_proof_changes(before: &OrgDefinition, after: &OrgDefinition, changes: &mut Vec<Change>) {
    for team in before.teams() {
        let (was, now) = (before.team_proof(&team.id), after.team_proof(&team.id));
        let (says, words) = match (was, now) {
            (was, now) if was == now => continue,
            (_, None) => (
                Says::step(ChangeStep::NoNodeProof),
                format!("stop asking team {} for a node's proof", team.id),
            ),
            (None, Some(proof)) => (
                Says::Value(ChangeOutcome::NodeProof(proof.mode)),
                format!(
                    "ask team {} for its node's proof ({})",
                    team.id,
                    proof.mode.name()
                ),
            ),
            (Some(_), Some(proof)) => (
                Says::Value(ChangeOutcome::NodeProofChanged(proof.mode)),
                format!(
                    "change the node's proof asked of team {} ({})",
                    team.id,
                    proof.mode.name()
                ),
            ),
        };
        let fields = changed(ChangeSubject::Team)
            .with_id(&team.id)
            .with_name(&team.label);
        changes.push(change(NODE, fields, says, words));
    }
}

/// What changed of one node, field by field.
fn field_changes(old: &OrgNode, new: &OrgNode, changes: &mut Vec<Change>) {
    let origin = &new.origin;
    let mut say = |words: String| {
        let fields = changed(ChangeSubject::Node)
            .with_id(origin)
            .with_name(&new.label);
        let says = Says::SentenceOnly("it says which setting of the node changed, and to what");
        changes.push(change(NODE, fields, says, words));
    };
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
    for words in proof_changes(origin, old.proof.as_ref(), new.proof.as_ref()) {
        say(words);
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

/// What changed of the proof the teams of node `origin` ask it for: whether they ask, how, and each key taken or
/// dropped.
fn proof_changes(origin: &str, old: Option<&NodeProof>, new: Option<&NodeProof>) -> Vec<String> {
    let mut said = Vec::new();
    match (old, new) {
        (None, None) => return said,
        (Some(_), None) => {
            return vec![format!(
                "stop asking the teams of node {origin} for the node's proof"
            )]
        }
        (old, Some(new)) if old.map(|proof| proof.mode) != Some(new.mode) => said.push(format!(
            "ask the teams of node {origin} for the node's proof ({})",
            new.mode.name()
        )),
        _ => {}
    }
    let keys = |proof: Option<&NodeProof>| proof.map_or_else(Vec::new, |proof| proof.keys.clone());
    let (was, now) = (keys(old), keys(new));
    for key in now.iter().filter(|key| !was.contains(key)) {
        said.push(format!(
            "take key {} for the proof of node {origin}",
            key.encoded()
        ));
    }
    for key in was.iter().filter(|key| !now.contains(key)) {
        said.push(format!(
            "no longer take key {} for the proof of node {origin}",
            key.encoded()
        ));
    }
    said
}

/// Who may read `node`'s funding: none when it has no funding rules.
fn readers(node: &OrgNode) -> &[NodeFundingReader] {
    node.funding
        .as_ref()
        .map_or(&[][..], |rules| &rules.readers[..])
}

#[cfg(test)]
mod tests;
