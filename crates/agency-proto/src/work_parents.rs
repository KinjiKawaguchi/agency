//! A work item's parents: the items it sits under through the tracker's sub-issue links, the nearest first and the
//! top-most last (`WorkItem.parents`, "Work items" in docs/protocol.md). The runtime follows the links; a node only
//! keeps a chain that names each item once and not the item itself, so that a loop in the links ends the chain.
use crate::tickets::Priority;
use crate::view::{limits, WorkStatus};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use ts_rs::TS;

/// How many parents a work item may list.
pub const MAX_PARENTS: usize = limits::LIST;

/// One parent of a work item: its item reference and title, and what the board says of it. A field the board does not
/// have for the parent is left out, so a client never takes a missing one for a value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct ParentItem {
    #[serde(rename = "ref")]
    #[ts(rename = "ref")]
    pub reference: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<WorkStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assignee: Option<String>,
    /// The parent's own priority on the board.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<Priority>,
    /// Its own priority, else that of its nearest parent that has one, as `WorkItem.effectivePriority` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_priority: Option<Priority>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub children: Option<ChildCount>,
}

impl ParentItem {
    /// A parent the board says nothing more of than its reference and title.
    #[must_use]
    pub fn new(reference: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            reference: reference.into(),
            title: title.into(),
            status: None,
            assignee: None,
            priority: None,
            effective_priority: None,
            children: None,
        }
    }
}

/// How many items sit directly under a parent, and how many of those are done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChildCount {
    pub total: u32,
    pub done: u32,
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
