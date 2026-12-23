//! The node's side of the plugin "delivery numbers": its source of the day numbers of a unit's own team.
use crate::bound_node::BoundNode;
use agency_core::node::Node;
use agency_core::plugins::delivery_days::{days_of, KeptFacts};
use agency_core::plugins::delivery_waits::waits_of;
use agency_core::ports::{DayWait, DeliveryDays, DeliveryDaysSource, UnitUnknown};
use agency_proto::Id;
use async_trait::async_trait;
use std::sync::Arc;

#[derive(Default)]
pub struct NodeDeliveryDays {
    node: BoundNode,
    kept: KeptFacts,
}

impl NodeDeliveryDays {
    /// Gives the source its node. A source not bound answers that it knows no unit.
    pub fn bind(&self, node: &Arc<Node>) {
        self.node.bind(node);
    }
}

#[async_trait]
impl DeliveryDaysSource for NodeDeliveryDays {
    async fn days_of(&self, org: &Id, unit: &Id) -> Result<DeliveryDays, UnitUnknown> {
        days_of(&*self.node.get()?, &self.kept, org, unit).await
    }

    async fn waits_of(&self, org: &Id, unit: &Id) -> Result<Vec<DayWait>, UnitUnknown> {
        waits_of(&*self.node.get()?, org, unit)
    }
}
