//! agency-node's integration tests, part 2: the test files whose name hashes to it (see the crate agency-node-test-list).
// Each test file declares `mod common;` and gets a copy of its own, as it did in a binary of its own: the statics in
// it (counters, clocks) stay the file's.
#![allow(clippy::duplicate_mod)]

agency_node_test_list::node_tests!(2);
