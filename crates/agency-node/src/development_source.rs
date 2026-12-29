//! The node's side of the plugin "development numbers": its source of the numbers of a unit's teams, which is the node's
//! own evaluation.
use crate::bound_node::BoundNode;
use agency_core::node::Node;
use agency_core::plugins::development::numbers_of;
use agency_core::ports::{DevelopmentSource, TeamNumbers, UnitUnknown};
use agency_proto::Id;
use async_trait::async_trait;
use std::sync::Arc;

#[derive(Default)]
pub struct NodeDevelopment {
    node: BoundNode,
}

impl NodeDevelopment {
    /// Gives the source its node. A source not bound answers that it knows no unit.
    pub fn bind(&self, node: &Arc<Node>) {
        self.node.bind(node);
    }
}

#[async_trait]
impl DevelopmentSource for NodeDevelopment {
    async fn numbers_of(&self, org: &Id, unit: &Id) -> Result<Vec<TeamNumbers>, UnitUnknown> {
        numbers_of(&*self.node.get()?, org, unit).await
    }
}
