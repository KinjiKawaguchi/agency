//! The plugins built into this node and which of them `config.json` names. A plugin built into the node is code of the
//! release, known by an id that begins `agency-`: the prefix is the node's, so that the id of a command of the owner's
//! never meets it (the switch, the attachments and the settings are kept by id).
use crate::ports::BuiltInPlugin;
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
