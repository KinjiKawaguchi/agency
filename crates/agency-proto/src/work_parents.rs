//! A work item's parents: the items it sits under through the tracker's sub-issue links, the nearest first and the
//! top-most last (`WorkItem.parents`, "Work items" in docs/protocol.md). The runtime follows the links; a node only
//! keeps a chain that names each item once and not the item itself, so that a loop in the links ends the chain.
use crate::view::limits;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use ts_rs::TS;

/// How many parents a work item may list.
pub const MAX_PARENTS: usize = limits::LIST;

/// One parent of a work item: its item reference and its title.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ParentItem {
    #[serde(rename = "ref")]
    #[ts(rename = "ref")]
    pub reference: String,
    pub title: String,
}

/// The chain as a node keeps it: `parents` up to, and without, the first one that names `own` or a parent already
/// in the chain, and at most `MAX_PARENTS` of them. A loop ends the chain where it closes, and nothing says so.
#[must_use]
pub fn settled_parents(own: &str, parents: Vec<ParentItem>) -> Vec<ParentItem> {
    let mut seen = HashSet::from([own.to_owned()]);
    parents
        .into_iter()
        .take_while(|parent| seen.insert(parent.reference.clone()))
        .take(MAX_PARENTS)
        .collect()
}
