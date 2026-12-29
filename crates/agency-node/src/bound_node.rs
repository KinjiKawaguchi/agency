//! The node a source of a built-in plugin reads. The registry of built-in plugins is made before the node is (the
//! entries of `config.json` are checked against it), so a source is bound to the node afterwards, and holds it weakly:
//! the node holds the plugins, and a plugin that held the node would hold it up.
use agency_core::node::Node;
use agency_core::ports::UnitUnknown;
use std::sync::{Arc, OnceLock, Weak};

#[derive(Default)]
pub(crate) struct BoundNode(OnceLock<Weak<Node>>);

impl BoundNode {
    pub(crate) fn bind(&self, node: &Arc<Node>) {
        let _ = self.0.set(Arc::downgrade(node));
    }

    /// The node; a source not bound, or one whose node is gone, knows no unit.
    pub(crate) fn get(&self) -> Result<Arc<Node>, UnitUnknown> {
        self.0.get().and_then(Weak::upgrade).ok_or(UnitUnknown)
    }
}
