//! The plugins built into this release of the node. None yet: each one is a file here and a line in `of_the_release`.
use agency_core::ports::BuiltInPlugin;
use std::sync::Arc;

/// The plugins of this release, which an entry of `plugins` in `config.json` may name.
pub fn of_the_release() -> Vec<Arc<dyn BuiltInPlugin>> {
    vec![]
}
