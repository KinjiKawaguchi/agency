//! The node's side of the plugin "development numbers": its source of the numbers of a unit's teams, which is the node's
//! own evaluation. The registry of built-in plugins is made before the node is (the entries of `config.json` are checked
//! against it), so the source is bound to the node afterwards, and holds it weakly: the node holds the plugins, and a
//! plugin that held the node would hold it up.
use agency_core::node::Node;
use agency_core::plugins::development::numbers_of;
use agency_core::ports::{DevelopmentSource, TeamNumbers, UnitUnknown};
use agency_proto::Id;
use async_trait::async_trait;
use std::sync::{Arc, OnceLock, Weak};

#[derive(Default)]
pub struct NodeDevelopment {
    node: OnceLock<Weak<Node>>,
}

impl NodeDevelopment {
    /// Gives the source its node. A source not bound answers that it knows no unit.
    pub fn bind(&self, node: &Arc<Node>) {
        let _ = self.node.set(Arc::downgrade(node));
    }
}

#[async_trait]
impl DevelopmentSource for NodeDevelopment {
    async fn numbers_of(&self, org: &Id, unit: &Id) -> Result<Vec<TeamNumbers>, UnitUnknown> {
        let node = self.node.get().and_then(Weak::upgrade).ok_or(UnitUnknown)?;
        numbers_of(&node, org, unit).await
    }
}
