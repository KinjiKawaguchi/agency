//! The node's side of the plugin "delivery numbers": its source of the day numbers of a unit's own team. Like the source
//! of "development numbers", it is made before the node is, bound to it afterwards, and holds it weakly.
use agency_core::node::Node;
use agency_core::plugins::delivery_days::{days_of, KeptFacts};
use agency_core::ports::{DeliveryDays, DeliveryDaysSource, UnitUnknown};
use agency_proto::Id;
use async_trait::async_trait;
use std::sync::{Arc, OnceLock, Weak};

#[derive(Default)]
pub struct NodeDeliveryDays {
    node: OnceLock<Weak<Node>>,
    kept: KeptFacts,
}

impl NodeDeliveryDays {
    /// Gives the source its node. A source not bound answers that it knows no unit.
    pub fn bind(&self, node: &Arc<Node>) {
        let _ = self.node.set(Arc::downgrade(node));
    }
}

#[async_trait]
impl DeliveryDaysSource for NodeDeliveryDays {
    async fn days_of(&self, org: &Id, unit: &Id) -> Result<DeliveryDays, UnitUnknown> {
        let node = self.node.get().and_then(Weak::upgrade).ok_or(UnitUnknown)?;
        days_of(&node, &self.kept, org, unit).await
    }
}
