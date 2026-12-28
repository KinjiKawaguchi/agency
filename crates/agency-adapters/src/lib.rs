//! Adapters for agency-core's ports.

/// Sent with every request this node makes. Some proxies (such as Cloudflare's Browser Integrity Check)
/// refuse requests without one.
pub const USER_AGENT: &str = concat!("agency-node/", env!("CARGO_PKG_VERSION"));

// `test-routes` serves a test-only route and sends peers' requests where a test's node listens (`PeerRoutes`): only
// the node's tests turn it on (its dev-dependencies), and a release build never has it.
#[cfg(all(feature = "test-routes", not(debug_assertions)))]
compile_error!("test-routes is for the node's tests only: a release build must not have it");
#[cfg(all(feature = "test-origins", not(debug_assertions)))]
compile_error!("test-origins is for the tests only: a release build must not have it");

pub mod access;
mod activity_window;
mod agent_key_files;
pub mod apns;
pub mod app_links;
pub mod attempts;
mod audit_files;
pub mod budget;
pub mod built_in_http;
pub mod built_in_plugins;
pub mod checked_url;
pub mod client_api;
mod conversation_files;
mod data_format;
mod device_request_files;
pub mod diagnostics;
mod durable_write;
pub mod files;
pub mod funding;
pub mod github;
pub mod handoff;
mod hold_files;
pub mod keychain_root_keys;
pub mod keychain_sequencer_keys;
pub mod launch;
pub mod logging;
pub mod loopback;
pub mod memory;
pub mod metrics;
mod org_cache;
mod org_versions;
pub mod page_libraries;
pub mod peer_routes;
pub mod peers;
mod plugin_files;
pub mod plugin_runner;
pub mod public_address;
mod push_facts;
pub mod raw_path;
pub mod refusal_log;
mod refused_prune;
pub mod root_key_seal;
pub mod root_keys;
pub mod runtime;
pub mod runtime_releases;
pub mod sequencer_keys;
pub mod server;
mod strict_read;
mod swr;
pub use swr::ReadCounts;
pub mod system;
pub mod talk_harness;
pub mod talk_paths;
pub mod usage_collector;
pub mod weak_keys;
pub mod web_push;

/// Where an adapter writes lines for the node's log.
pub type Log = Box<dyn Fn(&str) + Send + Sync>;
