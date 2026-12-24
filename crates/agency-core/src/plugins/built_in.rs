//! The plugins built into this node and which of them `config.json` names. A plugin built into the node is code of the
//! release, known by an id that begins `agency-`: the prefix is the node's, so that the id of a command of the owner's
//! never meets it (the switch, the attachments and the settings are kept by id).
use crate::ports::{BuiltInPlugin, DeliveryDaysSource, DevelopmentSource, NodeNumbersSource};
use agency_proto::Id;
use std::sync::Arc;

/// Every id of a built-in plugin begins with this, and no command's id may.
pub const BUILT_IN_PREFIX: &str = "agency-";

/// Whether `id` is of the form the node keeps for plugins built into it.
pub fn is_reserved(id: &Id) -> bool {
    id.as_str().starts_with(BUILT_IN_PREFIX)
}

/// The plugins built into this node, as the process that starts it lists them.
#[derive(Clone, Default)]
pub struct BuiltIns(Vec<Arc<dyn BuiltInPlugin>>);

impl BuiltIns {
    pub fn new(plugins: Vec<Arc<dyn BuiltInPlugin>>) -> Self {
        Self(plugins)
    }

    /// The plugin built in under `id`.
    pub fn find(&self, id: &Id) -> Option<&Arc<dyn BuiltInPlugin>> {
        self.0.iter().find(|plugin| &plugin.id() == id)
    }
}

impl std::fmt::Debug for BuiltIns {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ids: Vec<Id> = self.0.iter().map(|plugin| plugin.id()).collect();
        formatter.debug_tuple("BuiltIns").field(&ids).finish()
    }
}

/// What the plugins of a release are given of the node. A source is a port narrower than the node (a plugin never holds
/// the node, a store or a file), and it is built through its constructor and its `with_` methods, so that the next
/// source changes neither `of_the_release` nor the node's call of it.
#[derive(Clone, Default)]
pub struct ReleaseContext {
    development: Option<Arc<dyn DevelopmentSource>>,
    delivery_days: Option<Arc<dyn DeliveryDaysSource>>,
    node_numbers: Option<Arc<dyn NodeNumbersSource>>,
}

impl ReleaseContext {
    pub fn new() -> Self {
        Self::default()
    }

    /// The same context, with the source of the plugin "development numbers".
    pub fn with_development(self, source: Arc<dyn DevelopmentSource>) -> Self {
        Self {
            development: Some(source),
            ..self
        }
    }

    pub fn development(&self) -> Option<&Arc<dyn DevelopmentSource>> {
        self.development.as_ref()
    }

    /// The same context, with the source of the plugin "delivery numbers".
    pub fn with_delivery_days(self, source: Arc<dyn DeliveryDaysSource>) -> Self {
        Self {
            delivery_days: Some(source),
            ..self
        }
    }

    pub fn delivery_days(&self) -> Option<&Arc<dyn DeliveryDaysSource>> {
        self.delivery_days.as_ref()
    }

    /// The same context, with the source of the plugin "node numbers".
    pub fn with_node_numbers(self, source: Arc<dyn NodeNumbersSource>) -> Self {
        Self {
            node_numbers: Some(source),
            ..self
        }
    }

    pub fn node_numbers(&self) -> Option<&Arc<dyn NodeNumbersSource>> {
        self.node_numbers.as_ref()
    }
}
