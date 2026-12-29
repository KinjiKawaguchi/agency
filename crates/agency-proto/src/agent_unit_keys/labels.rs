//! The label rule of an agent-held delegation: an agent's label never passes for someone else.
use crate::label_fold::fold;
use crate::org::{label_ok_to_write, OrgDefinition};

/// Whether `label`, written for the agent, seat or external party `id`, may be written by an agent's key, or approved with
/// a browser's (`root_approval`): printable,
/// one line, at most 80 characters, with a letter in it, and not equal after folding to the id or label of a person, a
/// seat, an external party or an agent other than `id` itself, nor to a reserved word.
pub(crate) fn is_label_ok(definition: &OrgDefinition, id: &crate::ids::Id, label: &str) -> bool {
    if !label_ok_to_write(label) {
        return false;
    }
    let folded = fold(label);
    if folded.is_empty() {
        return false;
    }
    let others = definition
        .people
        .iter()
        .filter(|one| &one.id != id)
        .flat_map(|one| [one.id.as_str(), one.label.as_str()])
        .chain(
            definition
                .seats
                .iter()
                .filter(|one| &one.id != id)
                .flat_map(|one| [one.id.as_str(), one.label.as_str()]),
        )
        .chain(
            definition
                .externals
                .iter()
                .filter(|one| &one.id != id)
                .flat_map(|one| [one.id.as_str(), one.label.as_str()]),
        )
        .chain(
            definition
                .agents()
                .iter()
                .filter(|one| &one.id != id)
                .flat_map(|one| [one.id.as_str(), one.label.as_str()]),
        )
        .chain(super::RESERVED_WORDS);
    let mut folds = others.map(fold);
    !folds.any(|other| other == folded)
}
