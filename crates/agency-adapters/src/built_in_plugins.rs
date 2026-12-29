//! The plugins built into this release of the node. Each one is a file or a directory in `built_in_plugins/` and a
//! line in `of_the_release`; what it is given of the node is a field of the `ReleaseContext`, never the node itself.
mod delivery_numbers;
mod delivery_words;
mod development_numbers;
mod development_words;
mod maintenance;
mod node_numbers;

use agency_core::plugins::built_in::ReleaseContext;
use agency_core::ports::BuiltInPlugin;
use delivery_numbers::DeliveryNumbersPlugin;
use development_numbers::DevelopmentNumbersPlugin;
use node_numbers::NodeNumbersPlugin;
use std::sync::Arc;

pub use maintenance::Maintenance;

/// The plugins of this release, which an entry of `plugins` in `config.json` may name. A plugin whose source the
/// context does not hold is not in the release that starts with it.
pub fn of_the_release(context: &ReleaseContext) -> Vec<Arc<dyn BuiltInPlugin>> {
    let development = context.development().map(|source| {
        Arc::new(DevelopmentNumbersPlugin::new(Arc::clone(source))) as Arc<dyn BuiltInPlugin>
    });
    let delivery = context.delivery_days().map(|source| {
        Arc::new(DeliveryNumbersPlugin::new(Arc::clone(source))) as Arc<dyn BuiltInPlugin>
    });
    let node = context.node_numbers().map(|source| {
        Arc::new(NodeNumbersPlugin::new(Arc::clone(source))) as Arc<dyn BuiltInPlugin>
    });
    development
        .into_iter()
        .chain(delivery)
        .chain(node)
        .chain([Arc::new(Maintenance::of_github()) as Arc<dyn BuiltInPlugin>])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_release_has_the_maintenance_plugin_with_no_source_and_every_id_is_reserved() {
        let plugins = of_the_release(&ReleaseContext::new());
        let ids: Vec<String> = plugins
            .iter()
            .map(|plugin| plugin.id().to_string())
            .collect();
        assert_eq!(ids, ["agency-maintenance"]);
        assert!(plugins
            .iter()
            .all(|plugin| agency_core::plugins::built_in::is_reserved(&plugin.id())));
    }
}
