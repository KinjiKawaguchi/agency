//! agency-node's integration tests build as a few test binaries (`tests/node/part_*.rs`): each file directly in
//! `crates/agency-node/tests/` is a module of the part its name hashes to, so the node and its dependencies are linked
//! once a part, not once a file.
//!
//! The build script reads the directory, so a pull request that adds a test file edits no list. A file that `[[test]]`
//! in agency-node's Cargo.toml names stays a binary of its own: one that changes the process (its environment) for
//! the tests next to it. The list is a crate of its own because a build script that watches the tests would, in
//! agency-node, build the node again whenever a test changes.

include!(concat!(env!("OUT_DIR"), "/node_tests.rs"));
