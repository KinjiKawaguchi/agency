//! How many times the deprecated form of the app handoff (`state` only, no code exchange) was used, and since when.
//! `agency status` shows it, so that its owner can tell when no app uses the form any more. It is a count and the time
//! the counting began: nothing about who used it, from where, or with what (the request comes from a browser session,
//! which carries no app version). The file lives in the node's data directory, so a restart goes on from it.
use crate::error::Result;
use crate::node::Node;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeprecatedHandoffs {
    /// When the node began to count (RFC 3339, UTC).
    pub since: String,
    pub count: u64,
}

/// Begins to count at the node's time, unless the node has begun already: a count it has is kept.
pub fn start_counting(node: &Node) -> Result<()> {
    if node.store().deprecated_handoffs().is_some() {
        return Ok(());
    }
    node.store().save_deprecated_handoffs(&DeprecatedHandoffs {
        since: node.now_text(),
        count: 0,
    })
}

/// Counts one use. A node that did not begin to count begins with this one.
pub async fn note(node: &Node) -> Result<()> {
    // Two uses at once are both counted: the count is read and written under the write lock.
    let _guard = node.write_lock().lock().await;
    let counted = node
        .store()
        .deprecated_handoffs()
        .unwrap_or_else(|| DeprecatedHandoffs {
            since: node.now_text(),
            count: 0,
        });
    node.store().save_deprecated_handoffs(&DeprecatedHandoffs {
        count: counted.count.saturating_add(1),
        ..counted
    })
}

/// The count and its start, or none for a node that has not begun to count.
pub fn counted(node: &Node) -> Option<DeprecatedHandoffs> {
    node.store().deprecated_handoffs()
}
