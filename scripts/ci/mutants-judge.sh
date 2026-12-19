#!/usr/bin/env bash
# One shard of mutation-judge.yml: the mutants that the `--file` and `--re` options of OPTIONS select (scripts/ci/mutants_judge.py plan),
# judged by the tests of the whole workspace, in place, one at a time, and stopped at the time limit with an interrupt, which cargo-mutants
# answers by writing what it has judged. Report only: a survivor, a timeout and the time limit end green; an error of cargo-mutants (a build
# that breaks without a mutant, tests that fail unmutated) is red.
#   usage: scripts/ci/mutants-judge.sh OPTIONS SHARD WORK
#   MUTANTS_MINUTES       the shard stops after this long (default 330: a hosted job ends at 360, set-up and the answers included)
#   MUTANTS_TEST_SECONDS  how long the tests of one mutant may take before it counts as a timeout (default 900)
set -euo pipefail

options_file="$1"
shard="$2"
work="$3"
mkdir -p "${work}"
mapfile -t options < "${options_file}"
limit_seconds=$((${MUTANTS_MINUTES:-330} * 60))
set +e
timeout --signal=INT --kill-after=2m "${limit_seconds}s" \
  cargo mutants --test-workspace=true --no-shuffle --in-place --timeout "${MUTANTS_TEST_SECONDS:-900}" \
  --cargo-arg=--locked --shard "${shard}" --output "${work}" "${options[@]}"
status=$?
set -e
# The Rust coreutils answer 137 where GNU's answer 124 for a run stopped at the limit; 137 before the limit is a real kill (scripts/ci/mutants-in-diff.sh).
if [ "${status}" -eq 137 ] && [ "${SECONDS}" -ge "${limit_seconds}" ]; then status=124; fi
# 0 all caught, 2 a survivor, 3 a timeout, 124 the time limit.
case "${status}" in
  0 | 2 | 3 | 124) exit 0 ;;
  *) echo "cargo-mutants stopped on an error (exit ${status})."; exit 1 ;;
esac
