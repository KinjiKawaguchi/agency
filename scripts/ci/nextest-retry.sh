#!/bin/bash
# Runs the tests of the workspace with cargo-nextest and its `ci` profile (.config/nextest.toml): a test that fails is run once more, and one that then
# passes is recorded in $FLAKY_REPORT (default flaky-tests.txt) as `rust: <name>`, and the run is green; a test that fails twice fails the run.
# A failure with no failing test (the build) fails at once. The doc tests, which nextest does not run, are a step of their own in rust.yml: the
# arguments here may choose test targets (`--test NAME`), which `cargo test --doc` refuses.
#
#   scripts/ci/nextest-retry.sh [cargo nextest run arguments]      (default: --workspace --locked)
set -uo pipefail

report="${FLAKY_REPORT:-flaky-tests.txt}"
args=("$@")
[ ${#args[@]} -gt 0 ] || args=(--workspace --locked)
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# nextest keeps its files under the workspace's own target/, whatever CARGO_TARGET_DIR says.
junit="$here/../../target/nextest/ci/junit.xml"
rm -f "$junit"

status=0
cargo nextest run --profile ci "${args[@]}" || status=$?
python3 "$here/nextest_flaky.py" "$junit" >> "$report"
exit "$status"
