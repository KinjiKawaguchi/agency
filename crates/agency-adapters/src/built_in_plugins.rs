//! The plugins built into this release of the node. Each one is a file in `built_in_plugins/` and a line in
//! `of_the_release`; what it is given of the node is a field of the `ReleaseContext`, never the node itself.
mod development_numbers;
mod development_words;

use agency_core::plugins::built_in::ReleaseContext;
use agency_core::ports::BuiltInPlugin;
use development_numbers::DevelopmentNumbersPlugin;
use std::sync::Arc;

/// The plugins of this release, which an entry of `plugins` in `config.json` may name. A plugin whose source the
/// context does not hold is not in the release that starts with it.
pub fn of_the_release(context: &ReleaseContext) -> Vec<Arc<dyn BuiltInPlugin>> {
    context
        .development()
        .map(|source| {
            Arc::new(DevelopmentNumbersPlugin::new(Arc::clone(source))) as Arc<dyn BuiltInPlugin>
        })
        .into_iter()
        .collect()
}
