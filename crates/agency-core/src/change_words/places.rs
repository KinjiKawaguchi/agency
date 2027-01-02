//! Where something was put or moved to, by the name the version itself gives it, for the history's fields.
use super::says::Says;
use agency_proto::history::{ChangeOutcome, HistoryChange};
use agency_proto::{Id, OrgDefinition};

/// The name of unit `id` in `definition`, where it lists it.
pub(super) fn unit_name(definition: &OrgDefinition, id: &Id) -> Option<String> {
    definition
        .units()
        .find(|one| &one.id == id)
        .map(|one| one.label)
}

/// `fields` of something `definition` adds, with the unit it is in.
pub(super) fn put_in(
    fields: HistoryChange,
    definition: &OrgDefinition,
    unit: Option<&Id>,
) -> HistoryChange {
    match named(definition, unit) {
        Some((id, name)) => fields.with_place(&name).with_unit(id.clone()),
        None => fields,
    }
}

fn named<'a>(definition: &OrgDefinition, unit: Option<&'a Id>) -> Option<(&'a Id, String)> {
    unit.and_then(|id| Some((id, unit_name(definition, id)?)))
}

/// `fields` of something that differs from what it was by its unit alone (`is_only_move`), with the unit it is in now.
/// One that is in no unit any more, or that changed in something else too, is only said to have changed.
pub(super) fn moved_to(
    fields: HistoryChange,
    definition: &OrgDefinition,
    unit: Option<&Id>,
    is_only_move: bool,
) -> (HistoryChange, Says) {
    match named(definition, unit.filter(|_| is_only_move)) {
        Some((id, name)) => (
            fields.with_unit(id.clone()),
            Says::Value(ChangeOutcome::unit(&name)),
        ),
        None => (fields, Says::InFields),
    }
}

/// The node at `origin` as `after` names it, where that name can mean no other node; its origin otherwise. Nothing keeps
/// the labels of an org's nodes apart, and what a reader is told here is where the org's work runs.
pub(super) fn node_name<'a>(
    before: &OrgDefinition,
    after: &'a OrgDefinition,
    origin: &'a str,
) -> &'a str {
    after
        .node(origin)
        .map(|node| node.label.as_str())
        .filter(|label| is_name_of_one(label, [before, after], origin))
        .unwrap_or(origin)
}

/// Whether `label` is no origin, nor the name or the address of a node of `versions` other than the one at `origin`.
fn is_name_of_one(label: &str, versions: [&OrgDefinition; 2], origin: &str) -> bool {
    let same = |other: &str| other.trim().to_lowercase() == label.trim().to_lowercase();
    let names_address = |origin: &str| {
        let address = origin.split_once("://").map_or("", |(_, rest)| rest);
        same(address)
            || address.rsplit_once(':').is_some_and(|(host, port)| {
                (!host.contains(':') || host.ends_with(']'))
                    && port.parse::<u16>().is_ok()
                    && same(host)
            })
    };
    let is_taken = |version: &OrgDefinition| {
        let named = version.nodes().iter().any(|node| {
            node.origin != origin && (same(&node.label) || names_address(&node.origin))
        });
        named
            || version
                .teams()
                .any(|team| team.node != origin && names_address(&team.node))
    };
    !label.trim().is_empty() && !label.contains("://") && !versions.into_iter().any(is_taken)
}

pub(super) fn node_outcome(before: &OrgDefinition, after: &OrgDefinition, origin: &str) -> Says {
    Says::Value(ChangeOutcome::node(node_name(before, after, origin)))
}
