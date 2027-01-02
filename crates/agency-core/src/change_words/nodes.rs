//! The org's nodes, in words (agency#4633): a node added, removed or renamed, the runtime it runs, its 7-day threshold,
//! who may read its funding, and the proof its teams ask it for. A reader reads the node's funding, a threshold decides
//! which login new sessions run on and a proof key decides whose calls a team takes as the node's, so the prompt names
//! each change of a node, whatever else the version does, and each key in full, as `agency runtime-proof-key` prints it.
use super::entries::Entry;
use super::says::{person_of, person_of_either, Says};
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
                let bare = OrgNode::new(node.origin.clone(), node.label.clone());
                field_changes([before, after], &bare, node, changes);
            }
            Some(old) => field_changes([before, after], old, node, changes),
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

/// What changed of one node between `before` and `after`, field by field.
fn field_changes(
    [before, after]: [&OrgDefinition; 2],
    old: &OrgNode,
    new: &OrgNode,
    changes: &mut Vec<Change>,
) {
    let origin = &new.origin;
    let fields = changed(ChangeSubject::Node)
        .with_id(origin)
        .with_name(&new.label);
    let entry = Entry::new(NODE, format!("node {origin}"), fields);
    changes.extend(entry.renamed(&old.label, &new.label));
    let mut say = |says: Says, words: String| changes.push(entry.line(says, words));
    if old.runtime != new.runtime {
        let (says, words) = match new.runtime.as_deref() {
            None => (
                Says::step(ChangeStep::NoRuntime),
                format!("clear the runtime of node {origin}"),
            ),
            Some(runtime) => (
                Says::Value(ChangeOutcome::Runtime(runtime.to_owned())),
                format!("run the teams of node {origin} with {runtime}"),
            ),
        };
        say(says, words);
    }
    let threshold = |node: &OrgNode| {
        node.funding
            .as_ref()
            .and_then(|rules| rules.seven_day_threshold)
    };
    if threshold(old) != threshold(new) {
        let (says, words) = match threshold(new) {
            None => (
                Says::step(ChangeStep::NoSevenDayThreshold),
                format!("clear the 7-day threshold of node {origin}"),
            ),
            Some(percent) => (
                Says::Value(ChangeOutcome::SevenDayThreshold(percent)),
                format!("set the 7-day threshold of node {origin} to {percent}%"),
            ),
        };
        say(says, words);
    }
    let (was, now) = (readers(old), readers(new));
    for reader in now {
        let member = &reader.member;
        match was.iter().find(|one| &one.member == member) {
            None => say(
                Says::Value(ChangeOutcome::FundingReader(person_of(after, member))),
                format!("let member {member} read the funding of node {origin}"),
            ),
            Some(one) if one != reader => say(
                Says::Value(ChangeOutcome::FundingReaderKey(person_of(after, member))),
                format!("pin another key of member {member} to read the funding of node {origin}"),
            ),
            Some(_) => {}
        }
    }
    for (says, words) in proof_changes(origin, old.proof.as_ref(), new.proof.as_ref()) {
        say(says, words);
    }
    let stopped = was
        .iter()
        .filter(|one: &&NodeFundingReader| !now.iter().any(|reader| reader.member == one.member));
    for NodeFundingReader { member, .. } in stopped {
        say(
            Says::Value(ChangeOutcome::NoFundingReader(person_of_either(
                [before, after],
                member,
            ))),
            format!("stop member {member} reading the funding of node {origin}"),
        );
    }
}

/// What changed of the proof the teams of node `origin` ask it for: whether they ask, how, and each key taken or
/// dropped.
fn proof_changes(
    origin: &str,
    old: Option<&NodeProof>,
    new: Option<&NodeProof>,
) -> Vec<(Says, String)> {
    let mut said = Vec::new();
    match (old, new) {
        (None, None) => return said,
        (Some(_), None) => {
            let words = format!("stop asking the teams of node {origin} for the node's proof");
            return vec![(Says::step(ChangeStep::NoNodeProof), words)];
        }
        (old, Some(new)) if old.map(|proof| proof.mode) != Some(new.mode) => said.push((
            Says::Value(ChangeOutcome::NodeProof(new.mode)),
            format!(
                "ask the teams of node {origin} for the node's proof ({})",
                new.mode.name()
            ),
        )),
        _ => {}
    }
    let keys = |proof: Option<&NodeProof>| proof.map_or_else(Vec::new, |proof| proof.keys.clone());
    let (was, now) = (keys(old), keys(new));
    for key in now.iter().filter(|key| !was.contains(key)) {
        let key = key.encoded();
        let words = format!("take key {key} for the proof of node {origin}");
        said.push((Says::Value(ChangeOutcome::ProofKey(key)), words));
    }
    for key in was.iter().filter(|key| !now.contains(key)) {
        let key = key.encoded();
        let words = format!("no longer take key {key} for the proof of node {origin}");
        said.push((Says::Value(ChangeOutcome::NoProofKey(key)), words));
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
