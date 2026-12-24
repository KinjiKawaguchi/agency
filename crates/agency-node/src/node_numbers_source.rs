//! The node's side of the plugin "node numbers": its source of the numbers of the node as a whole.
use crate::bound_node::BoundNode;
use agency_core::node::Node;
use agency_core::plugins::node_numbers::{release_arrivals, weekly_limit};
use agency_core::ports::{NodeNumbersSource, ReleaseArrivals, UnitUnknown, WeeklyLimit};
use agency_proto::Id;
use async_trait::async_trait;
use std::sync::Arc;

#[derive(Default)]
pub struct NodeNumbers {
    node: BoundNode,
}

impl NodeNumbers {
    /// Gives the source its node. A source not bound answers that it knows no unit.
    pub fn bind(&self, node: &Arc<Node>) {
        self.node.bind(node);
    }
}

#[async_trait]
impl NodeNumbersSource for NodeNumbers {
    async fn release_arrivals(&self, org: &Id, unit: &Id) -> Result<ReleaseArrivals, UnitUnknown> {
        release_arrivals(&*self.node.get()?, org, unit).await
    }

    async fn weekly_limit(&self, org: &Id, unit: &Id) -> Result<WeeklyLimit, UnitUnknown> {
        weekly_limit(&*self.node.get()?, org, unit)
    }
}
